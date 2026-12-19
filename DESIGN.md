# Hitori — Design System (`DESIGN.md`)

> **Product:** **Hitori** — Engineering CAD Desktop Workstation for Pinch Analysis & Heat Exchanger Network (HEN) Synthesis (`Tauri v2` + `React 19` + `TypeScript` + `Tailwind CSS v4`).
> **Design Philosophy:** *Precision Engineering Paper* — high-density, crisp, low-fatigue scientific CAD workstation inspired by classic process engineering software (HINT 2.2, Aspen Energy Analyzer) elevated to modern desktop clarity (Linear, VS Code, Figma). **Never** a generic consumer SaaS dashboard.

---

## 1. Visual Direction & Layout Principles

* **Full-Viewport Desktop Shell (`100vw × 100vh`, `overflow: hidden`):** Zero outer page scrolling. All data views live inside independently scrollable docks and zoomable SVG canvases.
* **Spatial Hierarchy:**
  1. **Menu Bar + Compact Toolbar** (top): file actions, `Undo/Redo`, global $\Delta T_{\min}$, quick synthesis modes, chart view toggles, `Split View`, `Hitori AI` (`Ctrl+I`), report export.
  2. **Left Dock (`ProjectExplorer`)**: collapsible tree of streams, utilities, heat exchangers, splits, loops/paths, integrity areas + compact KPI target summary.
  3. **Center Multi-Tab Canvas (with Split View)**: `GridDiagramCanvas` (primary) + 8 engineering charts (`ScientificChart` / `EngineeringCharts`). Must always claim the largest visual area.
  4. **Right Dock (`280–620 px`, draggable resizer)**: segmented switch between **Инспектор** (selected object properties + live $T$-$Q$ profile) and **Hitori AI** (chat, screenshot paste, Before/After KPI diff cards, API/MCP settings).
  5. **Bottom Dock (collapsible, 7 tabs)**: high-density data tables (`Потоки`, `ТО`, `Утилиты`, `Диагностика`, `RPA`, `Петли/NAM`, `База vs Текущая`).
  6. **Status Bar** (bottom): live synthesis progress (`Pinch`, `Q_H`, `Q_C`, `ТО / N_min`, `ΔTAC`, active mode/toast).
* **Surface Elevation Model:** Flat, crisp `1px` borders (`--border`, `--border-subtle`) and subtle tonal stepping (`--bg-chrome` → `--bg-panel` → `--bg-paper`) rather than heavy drop shadows or blur glassmorphism. Shadows are reserved strictly for modals, popovers, and context menus.

---

## 2. Color Tokens (Exact Source: `ui/src/index.css`)

Both themes are mandatory. **Light (`Engineering Paper`)** is the default because white technical backgrounds maximize readability for thin lines, temperature labels, and exported vector figures.

### 2.1. Surfaces, Chrome & Typography

| Role | CSS Variable | Light (`Engineering Paper`) | Dark (`Graphite Dark`) | Usage |
| :--- | :--- | :--- | :--- | :--- |
| App Chrome | `--bg-chrome` | `#f1f5f9` | `#0f172a` | Outer shell, toolbar strip, split dividers |
| Dock Panel | `--bg-panel` | `#f8fafc` | `#131c2e` | Left/Right/Bottom dock backgrounds |
| Section / Table Header | `--bg-header` | `#e2e8f0` | `#1e293b` | Sticky table headers, panel headers |
| Engineering Canvas / Paper | `--bg-paper` | `#ffffff` | `#0b1120` | Grid Diagram, plots, active tabs, cards |
| Hover Surface | `--bg-hover` | `#e2e8f0` | `#1e293b` | Interactive row/button hover |
| Selected Surface | `--bg-selected` | `#dbeafe` | `rgba(37, 99, 235, 0.25)` | Selected row, active toggle button |
| Input Field | `--bg-input` | `#ffffff` | `#0f172a` | Text/number fields & selects |
| Primary Border | `--border` | `#cbd5e1` | `#334155` | Panel edges, buttons, inputs |
| Subtle Grid / Divider | `--border-subtle` | `#e2e8f0` | `#1e293b` | Table cell dividers, hairline separators |
| Primary Text | `--text-main` | `#0f172a` | `#f1f5f9` | Titles, data values, stream labels |
| Secondary Text | `--text-secondary` | `#334155` | `#cbd5e1` | Table headers, labels, metadata |
| Muted Text | `--text-muted` | `#64748b` | `#94a3b8` | Units, hints, secondary annotations |
| Primary Interactive Accent | `--accent` / `--accent-hover` | `#1d4ed8` / `#1e40af` | `#3b82f6` / `#60a5fa` | Primary CTA, focus ring, active tab top bar |

### 2.2. Thermodynamic Semantic Colors (STRICT — Do Not Repurpose)

In chemical engineering & pinch analysis, colors carry **physical meaning**. Never use red/blue/green/amber arbitrarily for decoration:

| Meaning | CSS Variable | Light | Dark | Where Used |
| :--- | :--- | :--- | :--- | :--- |
| **Hot Stream / Hot Utility / Hot CC** | `--hot` / `--hot-soft` | `#dc2626` / `#fef2f2` | `#f87171` / `rgba(239,68,68,0.14)` | Hot arrows (L→R), heaters, Hot Composite Curve |
| **Cold Stream / Cold Utility / Cold CC** | `--cold` / `--cold-soft` | `#2563eb` / `#eff6ff` | `#60a5fa` / `rgba(59,130,246,0.14)` | Cold arrows (R→L), coolers, Cold Composite Curve |
| **Heat Recovery / GCC Pockets / Feasible** | `--recovery` / `--recovery-soft` | `#059669` / `#ecfdf5` | `#34d399` / `rgba(16,185,129,0.14)` | Recovery overlap, GCC pockets, valid PDM pairs, positive `ΔTAC` savings |
| **Process Pinch / Warnings** | `--pinch` / `--pinch-soft` | `#d97706` / `rgba(245,158,11,0.14)` | `#fbbf24` / `rgba(251,191,36,0.14)` | Vertical pinch dashed line (`6 4`), pinch band, cross-pinch warnings |
| **Utility Pinch** | `--util-pinch` | `#7c3aed` | `#a78bfa` | Utility pinch dash-dot line (`8 3 2 3`) |
| **Blocking Error (2nd Law / Overlap)** | `--danger` | `#b91c1c` | `#ef4444` | Temperature crossover, range errors, destructive buttons |
| **Chart Grid & Axes** | `--grid-major` / `--grid-minor` / `--axis` | `#e2e8f0` / `#f1f5f9` / `#334155` | `#1e293b` / `#141e33` / `#94a3b8` | Scientific plots and SVG exports |

---

## 3. Typography & Numeric Formatting

* **UI Sans:** `Inter, "Segoe UI", -apple-system, BlinkMacSystemFont, Roboto, sans-serif`, base size `12px`, line-height `1.35`.
* **Engineering Monospace (`.num`):** `"JetBrains Mono", "Cascadia Mono", Consolas, ui-monospace, monospace` with `font-variant-numeric: tabular-nums`.
* **Rules:**
  * Every temperature, duty (`кВт`), heat capacity flowrate (`CP`), area (`м²`), cost (`$`, `$/год`), ΔT, and coordinate **must** use `.num` (tabular numerals) and right-alignment in tables.
  * Keep labels concise in Russian (`ru-RU`); avoid wrapping table headers or button captions (`white-space: nowrap`).
  * `user-select: none` on window chrome, buttons, and SVG canvas; `user-select: text` on inputs, tables/selectable inspection text, and AI responses.

---

## 4. Component & Density Standards

* **Radii:** Compact CAD radii — `3px`–`4px` for inputs/buttons/tabs, `6px`–`8px` for modals and AI cards. Avoid pill-heavy consumer rounding except for tiny status badges.
* **Controls:**
  * `.cad-input`: `1px` border, `2px 6px` padding, `12px`, crisp `1px` `--accent` focus ring.
  * `.cad-btn`: `3px 8px` padding, `11.5px`, `font-weight: 500`, `4px` icon-text gap (`lucide-react` `13–15px` icons with `strokeWidth={1.75}`).
  * `.cad-table`: sticky header (`--bg-header`), compact cell padding (`3px 7px`), subtle gridlines, hover and `.selected` row highlight.
* **Modals & Popovers:**
  * High-clarity modal header with title + close `×`, scrollable form body, right-aligned action footer (`Отмена` + primary CTA).
  * **Mandatory Backdrop Rule:** Close on backdrop only when both `onMouseDown` and `onClick` target the backdrop element itself (prevents closing while dragging text selection inside an input).
* **Grid Diagram & Scientific Charts (SVG):**
  * Must look publication-ready on `#ffffff` background and survive standalone SVG + PNG 3× export (`ui/src/utils/svgExport.ts`) and `@media print`.
  * Maintain visual clarity for tilted HX connectors, branch split labels (`% | CP`), pinch dashed lines, and loop `±ΔQ` highlights.

---

## 5. Explicit Anti-Patterns (Avoid in All Redesigns)

* **No generic AI SaaS aesthetics:** No purple/cyan glowing gradients, glassmorphic dark cards, giant hero banners, or oversized `p-6` padding that steals space from the Grid Diagram.
* **No decorative color collisions:** Never style ordinary buttons/charts in red or amber where engineers expect "Hot stream" or "Pinch warning".
* **No heavy component libraries:** Do not install MUI, Ant Design, Chakra, etc. Keep the frontend lean on Tailwind CSS v4 + `lucide-react` + custom SVG (`index.js` initial chunk stays `< 220 kB` via `React.lazy` and Vite `manualChunks`).
* **No logic duplication:** Never compute LMTD, PTA, cost, or feasibility inside React components — always call Rust (`ui/src/api/tauriBridge.ts`).
