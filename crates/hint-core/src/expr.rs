//! Zero-dependency mathematical expression parser and non-linear stream `H = f(T)` / `T = f(H)` sampler
//! matching HINT 2.2's `Introduce equation` dialog for non-linear streams.

use serde::{Deserialize, Serialize};

use crate::model::{StreamKind, TempEnthalpyPoint};

/// Whether the user formula expresses enthalpy as a function of temperature `H(T)`
/// or temperature as a function of enthalpy `T(H)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormulaMode {
    /// `H = f(T)` sampled uniformly across `[t_supply, t_target]` and shifted so `H(t_supply) = 0`.
    EnthalpyOfTemp,
    /// `T = f(H)` sampled uniformly across `[0, ΔH]` (where `ΔH < 0` for Hot, `ΔH > 0` for Cold).
    TempOfEnthalpy,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Comma,
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        match ch {
            '+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            '*' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    tokens.push(Token::Caret);
                    i += 2;
                } else {
                    tokens.push(Token::Star);
                    i += 1;
                }
            }
            '/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            '^' => {
                tokens.push(Token::Caret);
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                i += 1;
            }
            '0'..='9' | '.' => {
                let start = i;
                let mut seen_dot = ch == '.';
                i += 1;
                while i < bytes.len() {
                    let c = bytes[i] as char;
                    if c.is_ascii_digit() {
                        i += 1;
                    } else if c == '.' && !seen_dot {
                        seen_dot = true;
                        i += 1;
                    } else {
                        break;
                    }
                }
                // Optional scientific exponent e.g. 1.2e-4 or 3E+2
                if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
                    let exp_pos = i;
                    i += 1;
                    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
                        i += 1;
                    }
                    let digit_start = i;
                    while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
                        i += 1;
                    }
                    if i == digit_start {
                        // Roll back: 'e' was not a numeric exponent
                        i = exp_pos;
                    }
                }
                let slice = &input[start..i];
                let num: f64 = slice
                    .parse()
                    .map_err(|_| format!("Некорректное число '{slice}'"))?;
                tokens.push(Token::Number(num));
            }
            'a'..='z' | 'A'..='Z' | '_' => {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    let c = bytes[i] as char;
                    if c.is_ascii_alphanumeric() || c == '_' {
                        i += 1;
                    } else {
                        break;
                    }
                }
                tokens.push(Token::Ident(input[start..i].to_string()));
            }
            other => {
                return Err(format!("Недопустимый символ '{other}' в формуле"));
            }
        }
    }
    Ok(tokens)
}

#[derive(Debug, Clone)]
enum ExprNode {
    Num(f64),
    Var(String),
    UnaryNeg(Box<ExprNode>),
    BinOp {
        op: BinOp,
        lhs: Box<ExprNode>,
        rhs: Box<ExprNode>,
    },
    Call {
        name: String,
        args: Vec<ExprNode>,
    },
}

#[derive(Debug, Clone, Copy)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn parse_expr(&mut self) -> Result<ExprNode, String> {
        self.parse_add_sub()
    }

    fn parse_add_sub(&mut self) -> Result<ExprNode, String> {
        let mut lhs = self.parse_mul_div()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Plus => {
                    self.next();
                    let rhs = self.parse_mul_div()?;
                    lhs = ExprNode::BinOp {
                        op: BinOp::Add,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    };
                }
                Token::Minus => {
                    self.next();
                    let rhs = self.parse_mul_div()?;
                    lhs = ExprNode::BinOp {
                        op: BinOp::Sub,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    };
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_mul_div(&mut self) -> Result<ExprNode, String> {
        let mut lhs = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Star => {
                    self.next();
                    let rhs = self.parse_unary()?;
                    lhs = ExprNode::BinOp {
                        op: BinOp::Mul,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    };
                }
                Token::Slash => {
                    self.next();
                    let rhs = self.parse_unary()?;
                    lhs = ExprNode::BinOp {
                        op: BinOp::Div,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    };
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<ExprNode, String> {
        match self.peek() {
            Some(Token::Plus) => {
                self.next();
                self.parse_unary()
            }
            Some(Token::Minus) => {
                self.next();
                let operand = self.parse_unary()?;
                Ok(ExprNode::UnaryNeg(Box::new(operand)))
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<ExprNode, String> {
        let base = self.parse_primary()?;
        if matches!(self.peek(), Some(Token::Caret)) {
            self.next();
            // Right-associative exponentiation, allowing unary minus in exponent (e.g. x^-2)
            let exp = self.parse_unary()?;
            Ok(ExprNode::BinOp {
                op: BinOp::Pow,
                lhs: Box::new(base),
                rhs: Box::new(exp),
            })
        } else {
            Ok(base)
        }
    }

    fn parse_primary(&mut self) -> Result<ExprNode, String> {
        match self.next() {
            Some(Token::Number(n)) => Ok(ExprNode::Num(n)),
            Some(Token::Ident(name)) => {
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.next(); // consume '('
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Token::RParen)) {
                        loop {
                            args.push(self.parse_expr()?);
                            if matches!(self.peek(), Some(Token::Comma)) {
                                self.next();
                            } else {
                                break;
                            }
                        }
                    }
                    match self.next() {
                        Some(Token::RParen) => Ok(ExprNode::Call {
                            name: name.to_ascii_lowercase(),
                            args,
                        }),
                        _ => Err(format!("Ожидалась закрывающая ')' после аргументов функции '{name}'")),
                    }
                } else {
                    Ok(ExprNode::Var(name))
                }
            }
            Some(Token::LParen) => {
                let inner = self.parse_expr()?;
                match self.next() {
                    Some(Token::RParen) => Ok(inner),
                    _ => Err("Незакрытая скобка '(' в формуле".into()),
                }
            }
            Some(other) => Err(format!("Неожиданный токен {other:?} в формуле")),
            None => Err("Неожиданный конец формулы".into()),
        }
    }
}

/// Compiled mathematical expression ready for fast evaluation across many points.
#[derive(Debug, Clone)]
pub struct CompiledExpr {
    root: ExprNode,
}

impl CompiledExpr {
    /// Parses a formula string (e.g. `"2.5 * T + 0.004 * T^2"` or `"100 + 0.4 * H"`).
    /// Leading `"H="` or `"T="` assignment prefixes are stripped automatically.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        let rhs = if let Some((_, after)) = trimmed.split_once('=') {
            after.trim()
        } else {
            trimmed
        };
        if rhs.is_empty() {
            return Err("Формула пуста".into());
        }
        let tokens = tokenize(rhs)?;
        let mut parser = Parser { tokens, pos: 0 };
        let root = parser.parse_expr()?;
        if parser.pos < parser.tokens.len() {
            return Err(format!(
                "Лишние символы в конце формулы (начиная с {:?})",
                parser.tokens[parser.pos]
            ));
        }
        Ok(Self { root })
    }

    /// Evaluates the compiled expression with optional `T`, `H`, and generic `x` bindings.
    pub fn eval(&self, t_var: Option<f64>, h_var: Option<f64>, x_var: f64) -> Result<f64, String> {
        eval_node(&self.root, t_var, h_var, x_var)
    }
}

fn eval_node(node: &ExprNode, t_var: Option<f64>, h_var: Option<f64>, x_var: f64) -> Result<f64, String> {
    let val = match node {
        ExprNode::Num(n) => *n,
        ExprNode::Var(name) => match name.to_ascii_lowercase().as_str() {
            "pi" => std::f64::consts::PI,
            "e" => std::f64::consts::E,
            "t" => t_var.ok_or_else(|| "Переменная 'T' не определена в режиме T(H)".to_string())?,
            "h" => h_var.ok_or_else(|| "Переменная 'H' не определена в режиме H(T)".to_string())?,
            "x" => x_var,
            _ => return Err(format!("Неизвестная переменная '{name}' (доступны T, H, x, pi, e)")),
        },
        ExprNode::UnaryNeg(inner) => -eval_node(inner, t_var, h_var, x_var)?,
        ExprNode::BinOp { op, lhs, rhs } => {
            let a = eval_node(lhs, t_var, h_var, x_var)?;
            let b = eval_node(rhs, t_var, h_var, x_var)?;
            match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => {
                    if b.abs() < 1e-15 {
                        return Err("Деление на ноль в формуле".into());
                    }
                    a / b
                }
                BinOp::Pow => a.powf(b),
            }
        }
        ExprNode::Call { name, args } => {
            let mut vals = Vec::with_capacity(args.len());
            for arg in args {
                vals.push(eval_node(arg, t_var, h_var, x_var)?);
            }
            match (name.as_str(), vals.as_slice()) {
                ("ln" | "log", [v]) => {
                    if *v <= 0.0 {
                        return Err(format!("{name}(x) требует x > 0 (получено {v:.4})"));
                    }
                    v.ln()
                }
                ("log10", [v]) => {
                    if *v <= 0.0 {
                        return Err(format!("log10(x) требует x > 0 (получено {v:.4})"));
                    }
                    v.log10()
                }
                ("log2", [v]) => {
                    if *v <= 0.0 {
                        return Err(format!("log2(x) требует x > 0 (получено {v:.4})"));
                    }
                    v.log2()
                }
                ("exp", [v]) => v.exp(),
                ("sqrt", [v]) => {
                    if *v < 0.0 {
                        return Err(format!("sqrt(x) требует x >= 0 (получено {v:.4})"));
                    }
                    v.sqrt()
                }
                ("abs", [v]) => v.abs(),
                ("sin", [v]) => v.sin(),
                ("cos", [v]) => v.cos(),
                ("tan", [v]) => v.tan(),
                ("asin", [v]) => v.asin(),
                ("acos", [v]) => v.acos(),
                ("atan", [v]) => v.atan(),
                ("pow", [a, b]) => a.powf(*b),
                ("min", [a, b]) => a.min(*b),
                ("max", [a, b]) => a.max(*b),
                _ => {
                    return Err(format!(
                        "Неизвестная функция '{name}' или неверное число аргументов ({})",
                        vals.len()
                    ))
                }
            }
        }
    };
    if !val.is_finite() {
        return Err("Результат вычисления формулы не конечен (NaN / Inf)".into());
    }
    Ok(val)
}

/// Samples a user-provided `H = f(T)` or `T = f(H)` equation into a validated, monotonic piecewise
/// `Vec<TempEnthalpyPoint>` ready to be stored on `Stream.points`.
///
/// - `num_segments` is clamped to `1..=200` (producing `num_segments + 1` points).
/// - In `EnthalpyOfTemp` mode, `H` is automatically shifted so `H(t_supply) = 0.0`.
/// - Enforces physical monotonicity (`Hot`: `T` non-increasing & `ΔH < 0`; `Cold`: `T` non-decreasing & `ΔH > 0`).
pub fn sample_stream_formula(
    formula: &str,
    mode: FormulaMode,
    t_supply: f64,
    t_target: f64,
    h_total: f64,
    num_segments: usize,
    kind: StreamKind,
) -> Result<Vec<TempEnthalpyPoint>, String> {
    let expr = CompiledExpr::parse(formula)?;
    let n = num_segments.clamp(1, 200);
    let mut points = Vec::with_capacity(n + 1);

    match mode {
        FormulaMode::EnthalpyOfTemp => {
            if (t_supply - t_target).abs() < 1e-9 {
                return Err("Для формулы H(T) начальная и конечная температуры должны различаться".into());
            }
            match kind {
                StreamKind::Hot if t_supply < t_target => {
                    return Err("Для горячего потока T_нач должна быть больше T_кон".into());
                }
                StreamKind::Cold if t_supply > t_target => {
                    return Err("Для холодного потока T_нач должна быть меньше T_кон".into());
                }
                _ => {}
            }
            let h0 = expr.eval(Some(t_supply), None, t_supply)?;
            for k in 0..=n {
                let frac = k as f64 / n as f64;
                let t = t_supply + (t_target - t_supply) * frac;
                let h = expr.eval(Some(t), None, t)? - h0;
                points.push(TempEnthalpyPoint {
                    temperature: t,
                    enthalpy: h,
                });
            }
            // Validate monotonic enthalpy direction matching stream kind
            for w in points.windows(2) {
                let dh = w[1].enthalpy - w[0].enthalpy;
                match kind {
                    StreamKind::Hot if dh > 1e-7 => {
                        return Err(format!(
                            "Немонотонная кривая H(T) для горячего потока на участке T={:.1}→{:.1}: dH = +{dh:.3} > 0",
                            w[0].temperature, w[1].temperature
                        ));
                    }
                    StreamKind::Cold if dh < -1e-7 => {
                        return Err(format!(
                            "Немонотонная кривая H(T) для холодного потока на участке T={:.1}→{:.1}: dH = {dh:.3} < 0",
                            w[0].temperature, w[1].temperature
                        ));
                    }
                    _ => {}
                }
            }
            let total_dh = points.last().map(|p| p.enthalpy).unwrap_or(0.0);
            if total_dh.abs() < 1e-9 {
                return Err("Формула H(T) даёт нулевую тепловую нагрузку (ΔH = 0)".into());
            }
        }
        FormulaMode::TempOfEnthalpy => {
            if h_total.abs() < 1e-9 {
                return Err("Для формулы T(H) укажите ненулевую полную нагрузку ΔH".into());
            }
            let signed_dh = match kind {
                StreamKind::Hot => -h_total.abs(),
                StreamKind::Cold => h_total.abs(),
            };
            for k in 0..=n {
                let frac = k as f64 / n as f64;
                let h = signed_dh * frac;
                let t = expr.eval(None, Some(h), h)?;
                points.push(TempEnthalpyPoint {
                    temperature: t,
                    enthalpy: h,
                });
            }
            for w in points.windows(2) {
                let dt = w[1].temperature - w[0].temperature;
                match kind {
                    StreamKind::Hot if dt > 1e-7 => {
                        return Err(format!(
                            "Немонотонная кривая T(H) для горячего потока: температура растёт ({:.2} → {:.2})",
                            w[0].temperature, w[1].temperature
                        ));
                    }
                    StreamKind::Cold if dt < -1e-7 => {
                        return Err(format!(
                            "Немонотонная кривая T(H) для холодного потока: температура падает ({:.2} → {:.2})",
                            w[0].temperature, w[1].temperature
                        ));
                    }
                    _ => {}
                }
            }
        }
    }

    Ok(points)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_precedence_functions_and_sci_notation() {
        let expr = CompiledExpr::parse("2.5e1 + 3 * (2^3 - 1) - sqrt(16) + ln(e^2)").unwrap();
        let val = expr.eval(None, None, 0.0).unwrap();
        // 25 + 3*7 - 4 + 2 = 44
        assert!((val - 44.0).abs() < 1e-12);
    }

    #[test]
    fn samples_nonlinear_enthalpy_of_temp_hot_and_cold() {
        // Cold stream: H(T) = 2*T + 0.01*T^2 from 40°C to 140°C
        let pts = sample_stream_formula(
            "H = 2*T + 0.01*T^2",
            FormulaMode::EnthalpyOfTemp,
            40.0,
            140.0,
            0.0,
            10,
            StreamKind::Cold,
        )
        .unwrap();
        assert_eq!(pts.len(), 11);
        assert!((pts[0].enthalpy - 0.0).abs() < 1e-12);
        // H(140) - H(40) = (280 + 196) - (80 + 16) = 476 - 96 = 380 kW
        assert!((pts[10].enthalpy - 380.0).abs() < 1e-9);

        // Hot stream: same polynomial from 200°C down to 60°C yields negative ΔH
        let hot_pts = sample_stream_formula(
            "2*T + 0.005*T^2",
            FormulaMode::EnthalpyOfTemp,
            200.0,
            60.0,
            0.0,
            7,
            StreamKind::Hot,
        )
        .unwrap();
        assert_eq!(hot_pts.len(), 8);
        // (120 + 18) - (400 + 200) = 138 - 600 = -462 kW
        assert!((hot_pts[7].enthalpy - (-462.0)).abs() < 1e-9);
    }

    #[test]
    fn samples_temp_of_enthalpy_and_rejects_non_monotonic() {
        // Hot stream: T(H) = 200 + 0.25 * H (where H goes 0 -> -400, so T goes 200 -> 100)
        let pts = sample_stream_formula(
            "200 + 0.25 * H",
            FormulaMode::TempOfEnthalpy,
            0.0,
            0.0,
            400.0,
            8,
            StreamKind::Hot,
        )
        .unwrap();
        assert_eq!(pts.len(), 9);
        assert!((pts[0].temperature - 200.0).abs() < 1e-9);
        assert!((pts[8].temperature - 100.0).abs() < 1e-9);
        assert!((pts[8].enthalpy - (-400.0)).abs() < 1e-9);

        // Non-monotonic formula (parabola peaking inside interval) must return Err
        let err = sample_stream_formula(
            "-(T - 100)^2",
            FormulaMode::EnthalpyOfTemp,
            50.0,
            150.0,
            0.0,
            10,
            StreamKind::Cold,
        );
        assert!(err.is_err());
    }
}
