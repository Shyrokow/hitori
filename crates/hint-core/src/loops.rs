//! Loops & Paths analysis for Heat Exchanger Network (HEN) evolution / relaxation:
//! - Node Adjacency Matrix (`NAM`) with `.dat` export (mirrors HINT `Loops & Paths -> NAM & Maximum Tree`)
//! - Maximum Spanning Tree / Forest (highest-duty edges first)
//! - Automatic Heat Load Loop search (including 2-exchanger parallel loops on multigraphs)
//! - Automatic Heat Load Path search (`Hot Utility -> ... -> Cold Utility`)
//! - Heat-load shifting (`±ΔQ`), loop breaking (unit elimination), and Cost Analysis sweep

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::hen::{ExchangerSide, HeatExchangerNetwork, UtilityKind};
use crate::targeting::CostModel;

const EPS: f64 = 1e-6;
const MAX_ENUMERATED_LOOPS: usize = 200;
const MAX_ENUMERATED_PATHS: usize = 200;

/// A node in the HEN bipartite multigraph (either a process stream or a utility).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GraphNode {
    ProcessStream(usize),
    Utility(usize),
}

impl GraphNode {
    fn from_side(side: ExchangerSide) -> Self {
        match side {
            ExchangerSide::ProcessStream { stream_id, .. } => Self::ProcessStream(stream_id),
            ExchangerSide::Utility { utility_id } => Self::Utility(utility_id),
        }
    }
}

/// Node Adjacency Matrix (`NAM`) and topological invariants of a HEN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeAdjacencyMatrix {
    pub nodes: Vec<GraphNode>,
    pub labels: Vec<String>,
    /// Symmetric `N x N` matrix where `matrix[i][j]` is the number of heat exchangers
    /// connecting `nodes[i]` and `nodes[j]`.
    pub matrix: Vec<Vec<usize>>,
    pub num_exchangers: usize,
    pub connected_components: usize,
    /// Number of independent heat-load loops (`E - V + C`, Euler's formula).
    pub independent_loops_count: usize,
}

impl NodeAdjacencyMatrix {
    /// Exports the NAM in a tab-separated `.dat` text format (compatible with HINT `Export as .dat`).
    pub fn to_dat_string(&self) -> String {
        let mut out = String::new();
        out.push_str("# Node Adjacency Matrix (NAM)\n# Nodes: ");
        out.push_str(&self.labels.join(", "));
        out.push('\n');
        for row in &self.matrix {
            let line: Vec<String> = row.iter().map(|v| v.to_string()).collect();
            out.push_str(&line.join("\t"));
            out.push('\n');
        }
        out
    }
}

/// Maximum Spanning Forest (prioritizing highest-duty exchangers, as in HINT `Maximum Tree`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaximumTree {
    /// Exchanger IDs belonging to the maximum spanning forest.
    pub tree_exchanger_ids: Vec<usize>,
    /// Non-tree chord exchanger IDs (each chord creates one fundamental loop).
    pub chord_exchanger_ids: Vec<usize>,
}

/// A single heat exchanger step in a Loop or Path with its alternating shift sign (`+1` or `-1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShiftStep {
    pub exchanger_id: usize,
    /// Alternating direction of heat shift: `+1` adds `+ΔQ`, `-1` adds `-ΔQ`.
    pub sign: i8,
}

/// A closed Heat Load Loop (`+ΔQ, -ΔQ, +ΔQ, -ΔQ, ...`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeatLoadLoop {
    pub steps: Vec<ShiftStep>,
    /// Maximum positive `ΔQ` before a `-1` exchanger reaches `0 kW` (breaking the loop).
    pub max_shift_positive: f64,
    /// Exchanger ID eliminated at `+max_shift_positive`.
    pub breaks_exchanger_positive: usize,
    /// Maximum magnitude of negative `ΔQ` before a `+1` exchanger reaches `0 kW`.
    pub max_shift_negative: f64,
    /// Exchanger ID eliminated at `-max_shift_negative`.
    pub breaks_exchanger_negative: usize,
}

/// An open Heat Load Path connecting a Hot Utility (`+1`) through recuperative exchangers to a Cold Utility (`+1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeatLoadPath {
    pub hot_utility_id: usize,
    pub cold_utility_id: usize,
    pub steps: Vec<ShiftStep>,
    /// Maximum positive `ΔQ` (increasing utilities, decreasing `-1` recuperative exchangers).
    pub max_shift_positive: f64,
    /// Maximum magnitude of negative `ΔQ` (decreasing utilities / `+1` exchangers toward 0).
    pub max_shift_negative: f64,
}

/// Single point on HINT's `Loops & Paths -> Cost Analysis` curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShiftCostPoint {
    pub delta_q: f64,
    /// Minimum endpoint approach temperature across all remaining exchangers (`K`).
    pub min_approach_dt: f64,
    /// True if no exchanger has a temperature crossover (`min_approach_dt > 0`).
    pub thermodynamically_valid: bool,
    /// True if all remaining exchangers satisfy `min_approach_dt >= ΔT_min`.
    pub satisfies_dt_min: bool,
    pub num_exchangers: usize,
    pub total_hot_utility: f64,
    pub total_cold_utility: f64,
    pub total_area: f64,
    pub operating_cost: f64,
    pub capital_cost_annual: f64,
    pub total_annual_cost: f64,
}

#[derive(Debug, Clone, Copy)]
struct Edge {
    exchanger_id: usize,
    u: usize,
    v: usize,
    duty: f64,
}

struct HenGraph {
    nodes: Vec<GraphNode>,
    labels: Vec<String>,
    edges: Vec<Edge>,
    /// Adjacency list: `adj[node_idx]` = list of `(edge_idx, neighbor_node_idx)`.
    adj: Vec<Vec<(usize, usize)>>,
}

impl HenGraph {
    fn from_hen(hen: &HeatExchangerNetwork) -> Self {
        let mut node_set: BTreeSet<GraphNode> = BTreeSet::new();
        for hx in &hen.exchangers {
            node_set.insert(GraphNode::from_side(hx.hot));
            node_set.insert(GraphNode::from_side(hx.cold));
        }

        let nodes: Vec<GraphNode> = node_set.into_iter().collect();
        let node_to_idx: HashMap<GraphNode, usize> = nodes
            .iter()
            .enumerate()
            .map(|(i, &n)| (n, i))
            .collect();

        let labels: Vec<String> = nodes
            .iter()
            .map(|&n| match n {
                GraphNode::ProcessStream(id) => {
                    if let Some(s) = hen.find_stream(id) {
                        if s.name.is_empty() {
                            format!("S{id}")
                        } else {
                            format!("S{id} ({})", s.name)
                        }
                    } else {
                        format!("S{id}")
                    }
                }
                GraphNode::Utility(id) => {
                    if let Some(u) = hen.find_utility(id) {
                        format!("U{id} ({})", u.name)
                    } else {
                        format!("U{id}")
                    }
                }
            })
            .collect();

        let mut edges = Vec::with_capacity(hen.exchangers.len());
        let mut adj = vec![Vec::new(); nodes.len()];

        for hx in &hen.exchangers {
            let u = node_to_idx[&GraphNode::from_side(hx.hot)];
            let v = node_to_idx[&GraphNode::from_side(hx.cold)];
            let e_idx = edges.len();
            edges.push(Edge {
                exchanger_id: hx.id,
                u,
                v,
                duty: hx.duty,
            });
            adj[u].push((e_idx, v));
            adj[v].push((e_idx, u));
        }

        Self {
            nodes,
            labels,
            edges,
            adj,
        }
    }

    fn connected_components(&self) -> usize {
        let n = self.nodes.len();
        let mut visited = vec![false; n];
        let mut comps = 0usize;
        for start in 0..n {
            if visited[start] {
                continue;
            }
            comps += 1;
            let mut stack = vec![start];
            visited[start] = true;
            while let Some(curr) = stack.pop() {
                for &(_, nxt) in &self.adj[curr] {
                    if !visited[nxt] {
                        visited[nxt] = true;
                        stack.push(nxt);
                    }
                }
            }
        }
        comps
    }
}

struct DisjointSet {
    parent: Vec<usize>,
}

impl DisjointSet {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, x: usize) -> usize {
        if self.parent[x] != x {
            self.parent[x] = self.find(self.parent[x]);
        }
        self.parent[x]
    }

    fn union(&mut self, a: usize, b: usize) -> bool {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            false
        } else {
            self.parent[ra] = rb;
            true
        }
    }
}

/// Builds the Node Adjacency Matrix (`NAM`) and computes independent loop count (`E - V + C`).
pub fn build_nam(hen: &HeatExchangerNetwork) -> NodeAdjacencyMatrix {
    let g = HenGraph::from_hen(hen);
    let n = g.nodes.len();
    let mut matrix = vec![vec![0usize; n]; n];
    for e in &g.edges {
        matrix[e.u][e.v] += 1;
        matrix[e.v][e.u] += 1;
    }
    let connected_components = g.connected_components();
    let independent_loops_count = (g.edges.len() + connected_components).saturating_sub(n);

    NodeAdjacencyMatrix {
        nodes: g.nodes,
        labels: g.labels,
        matrix,
        num_exchangers: g.edges.len(),
        connected_components,
        independent_loops_count,
    }
}

/// Builds the Maximum Spanning Tree / Forest (Kruskal's algorithm prioritizing highest-duty exchangers).
pub fn build_maximum_tree(hen: &HeatExchangerNetwork) -> MaximumTree {
    let g = HenGraph::from_hen(hen);
    let mut sorted_edges: Vec<&Edge> = g.edges.iter().collect();
    sorted_edges.sort_by(|a, b| {
        b.duty
            .total_cmp(&a.duty)
            .then_with(|| a.exchanger_id.cmp(&b.exchanger_id))
    });

    let mut dsu = DisjointSet::new(g.nodes.len());
    let mut tree_exchanger_ids = Vec::new();
    let mut chord_exchanger_ids = Vec::new();

    for e in sorted_edges {
        if dsu.union(e.u, e.v) {
            tree_exchanger_ids.push(e.exchanger_id);
        } else {
            chord_exchanger_ids.push(e.exchanger_id);
        }
    }

    MaximumTree {
        tree_exchanger_ids,
        chord_exchanger_ids,
    }
}

fn build_loop_from_edges(edge_ids: &[usize], duty_map: &HashMap<usize, f64>) -> HeatLoadLoop {
    let mut steps = Vec::with_capacity(edge_ids.len());
    let mut max_pos = f64::INFINITY;
    let mut break_pos = edge_ids[0];
    let mut max_neg = f64::INFINITY;
    let mut break_neg = edge_ids[0];

    for (i, &ex_id) in edge_ids.iter().enumerate() {
        let sign: i8 = if i % 2 == 0 { 1 } else { -1 };
        let q = duty_map[&ex_id];
        if sign < 0 && q < max_pos {
            max_pos = q;
            break_pos = ex_id;
        }
        if sign > 0 && q < max_neg {
            max_neg = q;
            break_neg = ex_id;
        }
        steps.push(ShiftStep {
            exchanger_id: ex_id,
            sign,
        });
    }

    HeatLoadLoop {
        steps,
        max_shift_positive: if max_pos.is_finite() { max_pos } else { 0.0 },
        breaks_exchanger_positive: break_pos,
        max_shift_negative: if max_neg.is_finite() { max_neg } else { 0.0 },
        breaks_exchanger_negative: break_neg,
    }
}

/// Finds all simple Heat Load Loops in the HEN multigraph (including 2-exchanger parallel loops),
/// deduplicated by their canonical edge set and sorted shortest-first.
pub fn find_loops(hen: &HeatExchangerNetwork) -> Vec<HeatLoadLoop> {
    let g = HenGraph::from_hen(hen);
    let duty_map: HashMap<usize, f64> = hen.exchangers.iter().map(|e| (e.id, e.duty)).collect();
    let mut seen_edge_sets: HashSet<Vec<usize>> = HashSet::new();
    let mut loops = Vec::new();

    // 1. Parallel 2-exchanger loops (multiple exchangers connecting the same stream pair).
    for i in 0..g.edges.len() {
        for j in (i + 1)..g.edges.len() {
            let a = g.edges[i];
            let b = g.edges[j];
            let same_pair = (a.u == b.u && a.v == b.v) || (a.u == b.v && a.v == b.u);
            if same_pair {
                let mut key = vec![a.exchanger_id, b.exchanger_id];
                key.sort_unstable();
                if seen_edge_sets.insert(key) {
                    loops.push(build_loop_from_edges(
                        &[a.exchanger_id, b.exchanger_id],
                        &duty_map,
                    ));
                }
            }
        }
    }

    // 2. Simple cycles of length >= 4 via bounded DFS starting from each node `start`.
    // Only traverse nodes with index >= `start` to avoid duplicate cycle rotations.
    #[allow(clippy::too_many_arguments)]
    fn dfs_cycles(
        g: &HenGraph,
        start: usize,
        curr: usize,
        visited_nodes: &mut Vec<bool>,
        used_edges: &mut Vec<bool>,
        edge_stack: &mut Vec<usize>,
        seen: &mut HashSet<Vec<usize>>,
        out: &mut Vec<HeatLoadLoop>,
        duty_map: &HashMap<usize, f64>,
    ) {
        if out.len() >= MAX_ENUMERATED_LOOPS {
            return;
        }
        for &(e_idx, nxt) in &g.adj[curr] {
            if used_edges[e_idx] {
                continue;
            }
            if nxt == start {
                if edge_stack.len() >= 3 {
                    let mut edge_ids: Vec<usize> = edge_stack
                        .iter()
                        .map(|&idx| g.edges[idx].exchanger_id)
                        .collect();
                    edge_ids.push(g.edges[e_idx].exchanger_id);

                    let mut key = edge_ids.clone();
                    key.sort_unstable();
                    if seen.insert(key) {
                        out.push(build_loop_from_edges(&edge_ids, duty_map));
                    }
                }
                continue;
            }
            if nxt < start || visited_nodes[nxt] {
                continue;
            }
            visited_nodes[nxt] = true;
            used_edges[e_idx] = true;
            edge_stack.push(e_idx);

            dfs_cycles(
                g,
                start,
                nxt,
                visited_nodes,
                used_edges,
                edge_stack,
                seen,
                out,
                duty_map,
            );

            edge_stack.pop();
            used_edges[e_idx] = false;
            visited_nodes[nxt] = false;
        }
    }

    let n = g.nodes.len();
    let mut visited_nodes = vec![false; n];
    let mut used_edges = vec![false; g.edges.len()];
    let mut edge_stack = Vec::new();

    for start in 0..n {
        visited_nodes[start] = true;
        dfs_cycles(
            &g,
            start,
            start,
            &mut visited_nodes,
            &mut used_edges,
            &mut edge_stack,
            &mut seen_edge_sets,
            &mut loops,
            &duty_map,
        );
        visited_nodes[start] = false;
    }

    loops.sort_by_key(|l| l.steps.len());
    loops
}

/// Finds all simple Heat Load Paths connecting a Hot Utility node (`Heater`) through
/// recuperative exchangers to a Cold Utility node (`Cooler`), sorted shortest-first.
pub fn find_paths(hen: &HeatExchangerNetwork) -> Vec<HeatLoadPath> {
    let g = HenGraph::from_hen(hen);
    let duty_map: HashMap<usize, f64> = hen.exchangers.iter().map(|e| (e.id, e.duty)).collect();

    let hot_util_nodes: Vec<(usize, usize)> = g
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(idx, &n)| match n {
            GraphNode::Utility(uid)
                if hen
                    .find_utility(uid)
                    .is_some_and(|u| u.kind == UtilityKind::Hot) =>
            {
                Some((idx, uid))
            }
            _ => None,
        })
        .collect();

    let cold_util_map: HashMap<usize, usize> = g
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(idx, &n)| match n {
            GraphNode::Utility(uid)
                if hen
                    .find_utility(uid)
                    .is_some_and(|u| u.kind == UtilityKind::Cold) =>
            {
                Some((idx, uid))
            }
            _ => None,
        })
        .collect();

    let mut paths = Vec::new();

    #[allow(clippy::too_many_arguments)]
    fn dfs_paths(
        g: &HenGraph,
        hot_uid: usize,
        curr: usize,
        cold_util_map: &HashMap<usize, usize>,
        visited_nodes: &mut Vec<bool>,
        used_edges: &mut Vec<bool>,
        edge_stack: &mut Vec<usize>,
        out: &mut Vec<HeatLoadPath>,
        duty_map: &HashMap<usize, f64>,
    ) {
        if out.len() >= MAX_ENUMERATED_PATHS {
            return;
        }
        for &(e_idx, nxt) in &g.adj[curr] {
            if used_edges[e_idx] || visited_nodes[nxt] {
                continue;
            }
            if let Some(&cold_uid) = cold_util_map.get(&nxt) {
                let mut edge_ids: Vec<usize> = edge_stack
                    .iter()
                    .map(|&idx| g.edges[idx].exchanger_id)
                    .collect();
                edge_ids.push(g.edges[e_idx].exchanger_id);

                // Valid Heat Load Path from HU to CU must have odd length (Heater + ... + Cooler).
                if edge_ids.len() % 2 == 1 {
                    let mut steps = Vec::with_capacity(edge_ids.len());
                    let mut max_pos = f64::INFINITY;
                    let mut max_neg = f64::INFINITY;
                    for (i, &ex_id) in edge_ids.iter().enumerate() {
                        let sign: i8 = if i % 2 == 0 { 1 } else { -1 };
                        let q = duty_map[&ex_id];
                        if sign < 0 && q < max_pos {
                            max_pos = q;
                        }
                        if sign > 0 && q < max_neg {
                            max_neg = q;
                        }
                        steps.push(ShiftStep {
                            exchanger_id: ex_id,
                            sign,
                        });
                    }
                    out.push(HeatLoadPath {
                        hot_utility_id: hot_uid,
                        cold_utility_id: cold_uid,
                        steps,
                        max_shift_positive: if max_pos.is_finite() { max_pos } else { 0.0 },
                        max_shift_negative: if max_neg.is_finite() { max_neg } else { 0.0 },
                    });
                }
                continue;
            }

            // Do not pass through another utility node in the middle of a path.
            if matches!(g.nodes[nxt], GraphNode::Utility(_)) {
                continue;
            }

            visited_nodes[nxt] = true;
            used_edges[e_idx] = true;
            edge_stack.push(e_idx);

            dfs_paths(
                g,
                hot_uid,
                nxt,
                cold_util_map,
                visited_nodes,
                used_edges,
                edge_stack,
                out,
                duty_map,
            );

            edge_stack.pop();
            used_edges[e_idx] = false;
            visited_nodes[nxt] = false;
        }
    }

    let n = g.nodes.len();
    let mut visited_nodes = vec![false; n];
    let mut used_edges = vec![false; g.edges.len()];
    let mut edge_stack = Vec::new();

    for (start_idx, hot_uid) in hot_util_nodes {
        visited_nodes[start_idx] = true;
        dfs_paths(
            &g,
            hot_uid,
            start_idx,
            &cold_util_map,
            &mut visited_nodes,
            &mut used_edges,
            &mut edge_stack,
            &mut paths,
            &duty_map,
        );
        visited_nodes[start_idx] = false;
    }

    paths.sort_by_key(|p| p.steps.len());
    paths
}

/// Applies a heat-load shift `delta_q` along the given Loop or Path steps (`new_Q = Q + sign * delta_q`),
/// removes any exchanger whose duty drops to `<= 1e-4` kW (breaking a loop), and propagates updated
/// stream temperatures along affected series streams.
pub fn apply_shift(
    hen: &HeatExchangerNetwork,
    steps: &[ShiftStep],
    delta_q: f64,
) -> Result<HeatExchangerNetwork, String> {
    let mut next = hen.clone();
    let mut affected_streams: HashSet<usize> = HashSet::new();

    for step in steps {
        let hx = next
            .exchangers
            .iter_mut()
            .find(|e| e.id == step.exchanger_id)
            .ok_or_else(|| format!("Теплообменник #{} не найден", step.exchanger_id))?;

        let new_q = hx.duty + (step.sign as f64) * delta_q;
        if new_q < -1e-4 {
            return Err(format!(
                "Сдвиг ΔQ = {delta_q:.2} кВт делает нагрузку ТО «{}» отрицательной ({new_q:.2} кВт)",
                hx.name
            ));
        }
        hx.duty = if new_q <= 1e-4 { 0.0 } else { new_q };

        if let ExchangerSide::ProcessStream { stream_id, .. } = hx.hot {
            affected_streams.insert(stream_id);
        }
        if let ExchangerSide::ProcessStream { stream_id, .. } = hx.cold {
            affected_streams.insert(stream_id);
        }
    }

    // Remove broken exchangers (duty == 0).
    next.exchangers.retain(|e| e.duty > 1e-4);

    // Re-propagate temperatures along each affected sensible stream / branch.
    for stream_id in affected_streams {
        propagate_stream_temperatures(&mut next, stream_id);
    }

    Ok(next)
}

/// Propagates temperatures sequentially along a sensible process stream (and any of its split branches).
fn propagate_stream_temperatures(hen: &mut HeatExchangerNetwork, stream_id: usize) {
    let Some(stream) = hen.find_stream(stream_id).cloned() else {
        return;
    };
    if stream.is_phase_change {
        return;
    }
    let Some(base_cp) = stream.mcp() else {
        return;
    };

    let is_hot = stream.kind() == crate::model::StreamKind::Hot;

    // Collect distinct branches present on this stream (None = main unsplit trunk).
    let mut branches: BTreeSet<Option<usize>> = BTreeSet::new();
    for hx in &hen.exchangers {
        if let ExchangerSide::ProcessStream {
            stream_id: sid,
            branch,
        } = hx.hot
            && sid == stream_id
        {
            branches.insert(branch);
        }
        if let ExchangerSide::ProcessStream {
            stream_id: sid,
            branch,
        } = hx.cold
            && sid == stream_id
        {
            branches.insert(branch);
        }
    }

    // If the stream is unsplit (only `None` branch), propagate from `t_supply` in flow order.
    if branches.len() == 1 && branches.contains(&None) {
        let mut indices: Vec<usize> = hen
            .exchangers
            .iter()
            .enumerate()
            .filter_map(|(i, hx)| {
                let side = if is_hot { hx.hot } else { hx.cold };
                if side
                    == (ExchangerSide::ProcessStream {
                        stream_id,
                        branch: None,
                    })
                {
                    Some(i)
                } else {
                    None
                }
            })
            .collect();

        if is_hot {
            indices.sort_by(|&a, &b| hen.exchangers[b].t_hot_in.total_cmp(&hen.exchangers[a].t_hot_in));
            let mut t_curr = stream.t_supply();
            for idx in indices {
                let q = hen.exchangers[idx].duty;
                hen.exchangers[idx].t_hot_in = t_curr;
                let t_out = t_curr - q / base_cp;
                hen.exchangers[idx].t_hot_out = t_out;
                hen.exchangers[idx].spec = None;
                t_curr = t_out;
            }
        } else {
            indices.sort_by(|&a, &b| hen.exchangers[a].t_cold_in.total_cmp(&hen.exchangers[b].t_cold_in));
            let mut t_curr = stream.t_supply();
            for idx in indices {
                let q = hen.exchangers[idx].duty;
                hen.exchangers[idx].t_cold_in = t_curr;
                let t_out = t_curr + q / base_cp;
                hen.exchangers[idx].t_cold_out = t_out;
                hen.exchangers[idx].spec = None;
                t_curr = t_out;
            }
        }
    } else {
        // Stream has split branches: update each branch locally keeping its inlet temperature anchored.
        for hx in &mut hen.exchangers {
            if is_hot
                && let ExchangerSide::ProcessStream {
                    stream_id: sid,
                    branch,
                } = hx.hot
                && sid == stream_id
            {
                let frac = match branch {
                    None => 1.0,
                    Some(b) => hen
                        .splits
                        .iter()
                        .find(|s| s.stream_id == stream_id)
                        .and_then(|s| s.fractions.get(b).copied())
                        .unwrap_or(1.0),
                };
                hx.t_hot_out = hx.t_hot_in - hx.duty / (base_cp * frac);
                hx.spec = None;
            } else if !is_hot
                && let ExchangerSide::ProcessStream {
                    stream_id: sid,
                    branch,
                } = hx.cold
                && sid == stream_id
            {
                let frac = match branch {
                    None => 1.0,
                    Some(b) => hen
                        .splits
                        .iter()
                        .find(|s| s.stream_id == stream_id)
                        .and_then(|s| s.fractions.get(b).copied())
                        .unwrap_or(1.0),
                };
                hx.t_cold_out = hx.t_cold_in + hx.duty / (base_cp * frac);
                hx.spec = None;
            }
        }
    }
}

/// Sweeps `ΔQ` from `dq_start` to `dq_end` along a Loop or Path to evaluate Area, OPEX, CAPEX,
/// Total Annualized Cost, and minimum approach temperature (HINT `Loops & Paths -> Cost Analysis`).
pub fn analyze_shift_cost(
    hen: &HeatExchangerNetwork,
    steps: &[ShiftStep],
    dq_start: f64,
    dq_end: f64,
    num_points: usize,
    cost_model: &CostModel,
) -> Vec<ShiftCostPoint> {
    let n = num_points.max(2);
    let mut out = Vec::with_capacity(n);

    for i in 0..n {
        let frac = i as f64 / (n - 1) as f64;
        let dq = dq_start + frac * (dq_end - dq_start);
        let Ok(shifted) = apply_shift(hen, steps, dq) else {
            continue;
        };
        let eval = shifted.evaluate(cost_model);
        let min_approach = eval
            .exchangers
            .iter()
            .map(|e| e.dt_hot_end.min(e.dt_cold_end))
            .fold(f64::INFINITY, f64::min);
        let min_dt = if min_approach.is_finite() {
            min_approach
        } else {
            0.0
        };
        let capex_annual = eval.total_capital_cost * cost_model.annualization_factor();

        out.push(ShiftCostPoint {
            delta_q: dq,
            min_approach_dt: min_dt,
            thermodynamically_valid: min_dt > EPS,
            satisfies_dt_min: min_dt + 1e-4 >= hen.dt_min,
            num_exchangers: shifted.exchangers.len(),
            total_hot_utility: eval.total_hot_utility,
            total_cold_utility: eval.total_cold_utility,
            total_area: eval.total_area,
            operating_cost: eval.total_operating_cost,
            capital_cost_annual: capex_annual,
            total_annual_cost: eval.total_annual_cost,
        });
    }

    out
}

/// One directed disturbance transmission path from a source stream to an affected downstream stream
/// through recuperative heat exchangers (HINT Dialog 195 `Disturbances transmission paths`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisturbancePath {
    pub from_stream_id: usize,
    pub to_stream_id: usize,
    /// Sequence of heat exchanger IDs propagating the temperature/flow disturbance.
    pub exchanger_ids: Vec<usize>,
}

/// Complete Disturbances Transmission Matrix across all process streams in the HEN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisturbancesMatrix {
    pub stream_ids: Vec<usize>,
    pub stream_labels: Vec<String>,
    /// `matrix[i][j] == true` means a disturbance on `stream_ids[i]` can propagate to `stream_ids[j]`.
    pub matrix: Vec<Vec<bool>>,
    /// Shortest propagation paths for every reachable distinct pair `(i, j)`.
    pub paths: Vec<DisturbancePath>,
    pub reachable_pairs_count: usize,
}

/// Builds the Disturbances Transmission Matrix (`Loops & Paths -> Disturbances`, HINT Dialog 195).
///
/// A disturbance on stream A propagates to stream B across a recuperative heat exchanger `E`
/// connecting A and B (and onward along the flow direction of B to downstream exchangers on B).
pub fn build_disturbances_matrix(hen: &HeatExchangerNetwork) -> DisturbancesMatrix {
    let stream_ids: Vec<usize> = hen.streams.iter().map(|s| s.id).collect();
    let stream_labels: Vec<String> = hen
        .streams
        .iter()
        .map(|s| {
            if s.name.is_empty() {
                format!("S{}", s.id)
            } else {
                format!("S{}: {}", s.id, s.name)
            }
        })
        .collect();
    let n = stream_ids.len();
    let id_to_idx: HashMap<usize, usize> = stream_ids
        .iter()
        .enumerate()
        .map(|(i, &sid)| (sid, i))
        .collect();

    // Build adjacency list of recuperative connections between process streams
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for hx in &hen.exchangers {
        if let (
            ExchangerSide::ProcessStream { stream_id: h_id, .. },
            ExchangerSide::ProcessStream { stream_id: c_id, .. },
        ) = (hx.hot, hx.cold)
            && let (Some(&hi), Some(&ci)) = (id_to_idx.get(&h_id), id_to_idx.get(&c_id))
        {
            adj[hi].push((ci, hx.id));
            adj[ci].push((hi, hx.id));
        }
    }

    let mut matrix = vec![vec![false; n]; n];
    let mut paths = Vec::new();
    let mut reachable_pairs_count = 0usize;

    for src in 0..n {
        // BFS from `src` to find shortest disturbance propagation paths to all reachable streams
        let mut visited = vec![false; n];
        let mut parent: Vec<Option<(usize, usize)>> = vec![None; n];
        let mut queue = std::collections::VecDeque::new();
        visited[src] = true;
        queue.push_back(src);

        while let Some(u) = queue.pop_front() {
            for &(v, hx_id) in &adj[u] {
                if !visited[v] {
                    visited[v] = true;
                    parent[v] = Some((u, hx_id));
                    queue.push_back(v);
                }
            }
        }

        for dst in 0..n {
            if src != dst && visited[dst] {
                matrix[src][dst] = true;
                reachable_pairs_count += 1;
                let mut rev_hxs = Vec::new();
                let mut cur = dst;
                while let Some((p, hx_id)) = parent[cur] {
                    rev_hxs.push(hx_id);
                    cur = p;
                }
                rev_hxs.reverse();
                paths.push(DisturbancePath {
                    from_stream_id: stream_ids[src],
                    to_stream_id: stream_ids[dst],
                    exchanger_ids: rev_hxs,
                });
            }
        }
    }

    DisturbancesMatrix {
        stream_ids,
        stream_labels,
        matrix,
        paths,
        reachable_pairs_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hen::{ExchangerSpec, StreamSplit, Utility};
    use crate::model::Stream;
    use crate::targeting::UtilitySpec;

    /// Builds a clean 4-stream MER network (with a 2-exchanger loop between H1 & C1
    /// and a 3-edge Heat Load Path Steam -> C1 -> H1/H2 -> CW).
    fn build_linnhoff_mer_network() -> (HeatExchangerNetwork, CostModel) {
        let streams = vec![
            Stream::linear(1, "H1", 180.0, 80.0, -200.0),
            Stream::linear(2, "H2", 150.0, 40.0, -440.0),
            Stream::linear(3, "C1", 60.0, 180.0, 360.0),
            Stream::linear(4, "C2", 30.0, 130.0, 260.0),
        ];

        let mut hen = HeatExchangerNetwork::new(streams, 10.0);
        hen.add_utility(Utility::hot(1, "Steam", 220.0, 220.0, 2.0, 120.0));
        hen.add_utility(Utility::cold(2, "CW", 15.0, 25.0, 2.0, 20.0));

        let h2_split = StreamSplit::new(2, vec![0.35, 0.65]).unwrap();
        let c1_split = StreamSplit::new(3, vec![140.0 / 240.0, 100.0 / 240.0]).unwrap();
        hen.set_split(h2_split.clone()).unwrap();
        hen.set_split(c1_split).unwrap();

        // E1 (id=1): H1 x C1 above pinch (60 kW)
        hen.place_above_pinch(
            "E1",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 3, branch: None },
            None,
            None,
            ExchangerSpec::TickOff,
        )
        .unwrap();
        // Heater-1 (id=2): Steam x C1 (60 kW)
        hen.place_above_pinch(
            "Heater-1",
            ExchangerSide::Utility { utility_id: 1 },
            ExchangerSide::ProcessStream { stream_id: 3, branch: None },
            None,
            Some(160.0),
            ExchangerSpec::ColdOutletTemp(180.0),
        )
        .unwrap();
        // E2 (id=3): H2[1] x C2 (260 kW)
        hen.place_below_pinch(
            "E2",
            ExchangerSide::ProcessStream { stream_id: 2, branch: Some(1) },
            ExchangerSide::ProcessStream { stream_id: 4, branch: None },
            Some(150.0),
            Some(130.0),
            ExchangerSpec::Duty(260.0),
        )
        .unwrap();
        // E3 (id=4): H1 x C1[0] below pinch (140 kW) -> forms 2-edge loop with E1 (H1 <-> C1)!
        hen.place_below_pinch(
            "E3",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 3, branch: Some(0) },
            Some(150.0),
            Some(140.0),
            ExchangerSpec::Duty(140.0),
        )
        .unwrap();
        // E4 (id=5): H2[0] x C1[1] (100 kW) -> connects C1 to H2, creating Heat Load Path Steam -> C1 -> H2 -> CW!
        hen.place_below_pinch(
            "E4",
            ExchangerSide::ProcessStream { stream_id: 2, branch: Some(0) },
            ExchangerSide::ProcessStream { stream_id: 3, branch: Some(1) },
            Some(150.0),
            Some(140.0),
            ExchangerSpec::Duty(100.0),
        )
        .unwrap();
        // Cooler-1 (id=6): H2 x CW (80 kW)
        hen.place_from_inlets(
            "Cooler-1",
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            ExchangerSide::Utility { utility_id: 2 },
            Some(60.0),
            None,
            ExchangerSpec::HotOutletTemp(40.0),
        )
        .unwrap();

        let cost = CostModel {
            hot_utility: Some(UtilitySpec {
                t_supply: 220.0,
                t_target: 220.0,
                h: 2.0,
                unit_cost: 120.0,
            }),
            cold_utility: Some(UtilitySpec {
                t_supply: 15.0,
                t_target: 25.0,
                h: 2.0,
                unit_cost: 20.0,
            }),
            ..CostModel::default()
        };

        (hen, cost)
    }

    #[test]
    fn nam_maximum_tree_and_loop_breaking_work_on_mer_network() {
        let (hen, cost) = build_linnhoff_mer_network();

        // 6 nodes (4 streams + 2 utilities), 6 edges, 1 component -> Euler: 6 - 6 + 1 = 1 loop!
        let nam = build_nam(&hen);
        assert_eq!(nam.nodes.len(), 6);
        assert_eq!(nam.num_exchangers, 6);
        assert_eq!(nam.connected_components, 1);
        assert_eq!(nam.independent_loops_count, 1);
        assert!(nam.to_dat_string().contains("# Node Adjacency Matrix"));

        let tree = build_maximum_tree(&hen);
        assert_eq!(tree.tree_exchanger_ids.len(), 5);
        assert_eq!(tree.chord_exchanger_ids.len(), 1);
        // E1 (60 kW) is the smallest edge in the (H1, C1) loop, so Maximum Tree keeps E3 (140 kW) and makes E1 the chord!
        assert_eq!(tree.chord_exchanger_ids[0], 1);

        let loops = find_loops(&hen);
        assert_eq!(loops.len(), 1);
        let lp = &loops[0];
        assert_eq!(lp.steps.len(), 2); // E1 and E3 between H1 and C1!

        // Break the loop by shifting E1 (60 kW) to 0 kW -> network drops from 6 to 5 units!
        let break_dq = if lp.breaks_exchanger_positive == 1 {
            lp.max_shift_positive
        } else {
            -lp.max_shift_negative
        };
        assert!((break_dq.abs() - 60.0).abs() < 1e-6);

        let evolved = apply_shift(&hen, &lp.steps, break_dq).unwrap();
        assert_eq!(evolved.exchangers.len(), 5);
        // E1 eliminated, E3 absorbed its 60 kW (140 + 60 = 200 kW)
        let e3 = evolved.exchangers.iter().find(|e| e.id == 4).unwrap();
        assert!((e3.duty - 200.0).abs() < 1e-6);

        // Find Heat Load Path: Steam (Heater-1, id=2) -> C1 -> E4 (id=5) -> H2 -> Cooler-1 (id=6)
        let paths = find_paths(&hen);
        assert!(!paths.is_empty());
        let p = &paths[0];
        assert_eq!(p.hot_utility_id, 1);
        assert_eq!(p.cold_utility_id, 2);
        assert_eq!(p.steps.len(), 3); // Heater-1 (+1), E4 (-1), Cooler-1 (+1)
        assert_eq!(p.steps[0].sign, 1);
        assert_eq!(p.steps[1].sign, -1);
        assert_eq!(p.steps[2].sign, 1);

        // Shift +20 kW along the path: Steam 60->80 kW, E4 100->80 kW, CW 80->100 kW
        let relaxed = apply_shift(&hen, &p.steps, 20.0).unwrap();
        let eval_rel = relaxed.evaluate(&cost);
        assert!((eval_rel.total_hot_utility - 80.0).abs() < 1e-6);
        assert!((eval_rel.total_cold_utility - 100.0).abs() < 1e-6);

        // Cost Analysis sweep along the path from 0 to +40 kW
        let curve = analyze_shift_cost(&hen, &p.steps, 0.0, 40.0, 5, &cost);
        assert_eq!(curve.len(), 5);
        assert!(curve.last().unwrap().operating_cost > curve.first().unwrap().operating_cost);
    }

    #[test]
    fn finds_4_exchanger_cycle_and_conserves_stream_balances_under_shift() {
        // Simple unsplit 2-hot x 2-cold complete bipartite 4-cycle:
        // H1: 200->100 (CP=2, 200 kW), H2: 180->80 (CP=2, 200 kW)
        // C1:  50->150 (CP=2, 200 kW), C2:  40->140 (CP=2, 200 kW)
        // E1: H1(200->150, 100) x C1(100->150, 100)
        // E2: H1(150->100, 100) x C2( 40-> 90, 100)
        // E3: H2(180->130, 100) x C2( 90->140, 100)
        // E4: H2(130-> 80, 100) x C1( 50->100, 100)
        let streams = vec![
            Stream::linear(1, "H1", 200.0, 100.0, -200.0),
            Stream::linear(2, "H2", 180.0, 80.0, -200.0),
            Stream::linear(3, "C1", 50.0, 150.0, 200.0),
            Stream::linear(4, "C2", 40.0, 140.0, 200.0),
        ];
        let mut hen = HeatExchangerNetwork::new(streams, 10.0);
        hen.add_exchanger_explicit(
            "E1",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 3, branch: None },
            100.0, 200.0, 150.0, 100.0, 150.0, 0,
        ).unwrap();
        hen.add_exchanger_explicit(
            "E2",
            ExchangerSide::ProcessStream { stream_id: 1, branch: None },
            ExchangerSide::ProcessStream { stream_id: 4, branch: None },
            100.0, 150.0, 100.0, 40.0, 90.0, 0,
        ).unwrap();
        hen.add_exchanger_explicit(
            "E3",
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            ExchangerSide::ProcessStream { stream_id: 4, branch: None },
            100.0, 180.0, 130.0, 90.0, 140.0, 0,
        ).unwrap();
        hen.add_exchanger_explicit(
            "E4",
            ExchangerSide::ProcessStream { stream_id: 2, branch: None },
            ExchangerSide::ProcessStream { stream_id: 3, branch: None },
            100.0, 130.0, 80.0, 50.0, 100.0, 0,
        ).unwrap();

        let nam = build_nam(&hen);
        assert_eq!(nam.independent_loops_count, 1);

        let loops = find_loops(&hen);
        assert_eq!(loops.len(), 1);
        assert_eq!(loops[0].steps.len(), 4);

        // Shift +25 kW around the 4-cycle: duties become 125, 75, 125, 75 and all streams remain 100% balanced!
        let shifted = apply_shift(&hen, &loops[0].steps, 25.0).unwrap();
        let eval = shifted.evaluate(&CostModel::default());
        assert!(eval.is_complete);
        assert!(!eval.has_errors);

        // Break the 4-cycle completely (shift +100 kW -> eliminates 2 units? Wait: both -1 edges had 100 kW -> drops to 2 units!)
        let broken = apply_shift(&hen, &loops[0].steps, 100.0).unwrap();
        assert_eq!(broken.exchangers.len(), 2);
        let eval_b = broken.evaluate(&CostModel::default());
        assert!(eval_b.is_complete);
        assert!(!eval_b.has_errors);
    }
}
