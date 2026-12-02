//! Rainmeter formula language (Calc measures and "(...)" option values).

#[derive(Debug, Clone)]
pub enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Tern(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, Copy)]
pub enum Op { Add, Sub, Mul, Div, Mod, Pow, Eq, Ne, Lt, Gt, Le, Ge, And, Or }

#[derive(Debug, Clone, PartialEq)]
enum Tok { Num(f64), Id(String), Sym(&'static str), LP, RP, Comma }

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    const SYMS: [&str; 20] = ["**", "<=", ">=", "<>", "!=", "==", "&&", "||",
        "+", "-", "*", "/", "%", "^", "?", ":", "=", "!", "<", ">"];
    'outer: while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() { i += 1; continue; }
        if ch == '(' { out.push(Tok::LP); i += 1; continue; }
        if ch == ')' { out.push(Tok::RP); i += 1; continue; }
        if ch == ',' { out.push(Tok::Comma); i += 1; continue; }
        if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            if ch == '0' && matches!(c.get(i + 1), Some('x') | Some('X')) {
                let st = i + 2;
                i = st;
                while i < c.len() && c[i].is_ascii_hexdigit() { i += 1; }
                let h: String = c[st..i].iter().collect();
                out.push(Tok::Num(i64::from_str_radix(&h, 16).map_err(|e| e.to_string())? as f64));
                continue;
            }
            let st = i;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') { i += 1; }
            if i < c.len() && (c[i] == 'e' || c[i] == 'E') && c.get(i + 1).is_some_and(|d| d.is_ascii_digit() || *d == '-' || *d == '+') {
                i += 2;
                while i < c.len() && c[i].is_ascii_digit() { i += 1; }
            }
            let n: String = c[st..i].iter().collect();
            out.push(Tok::Num(n.parse().map_err(|_| format!("bad number {n}"))?));
            continue;
        }
        if ch.is_alphabetic() || ch == '_' || ch == '$' {
            let st = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '$' || c[i] == '.') { i += 1; }
            out.push(Tok::Id(c[st..i].iter().collect::<String>().to_ascii_lowercase()));
            continue;
        }
        for sym in SYMS {
            let sc: Vec<char> = sym.chars().collect();
            if c[i..].starts_with(&sc) {
                // Single & and | are logical in Rainmeter formulas too.
                out.push(Tok::Sym(sym));
                i += sc.len();
                continue 'outer;
            }
        }
        if ch == '&' { out.push(Tok::Sym("&&")); i += 1; continue; }
        if ch == '|' { out.push(Tok::Sym("||")); i += 1; continue; }
        return Err(format!("unexpected '{ch}'"));
    }
    Ok(out)
}

struct P { t: Vec<Tok>, i: usize }

impl P {
    fn peek(&self) -> Option<&Tok> { self.t.get(self.i) }
    fn sym(&mut self, s: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Sym(x)) if *x == s) { self.i += 1; true } else { false }
    }
    fn tern(&mut self) -> Result<Expr, String> {
        let c = self.or()?;
        if self.sym("?") {
            let a = self.tern()?;
            if !self.sym(":") { return Err("expected ':'".into()); }
            let b = self.tern()?;
            return Ok(Expr::Tern(Box::new(c), Box::new(a), Box::new(b)));
        }
        Ok(c)
    }
    fn or(&mut self) -> Result<Expr, String> {
        let mut l = self.and()?;
        while self.sym("||") { l = Expr::Bin(Op::Or, Box::new(l), Box::new(self.and()?)); }
        Ok(l)
    }
    fn and(&mut self) -> Result<Expr, String> {
        let mut l = self.eq()?;
        while self.sym("&&") { l = Expr::Bin(Op::And, Box::new(l), Box::new(self.eq()?)); }
        Ok(l)
    }
    fn eq(&mut self) -> Result<Expr, String> {
        let mut l = self.cmp()?;
        loop {
            let op = if self.sym("=") || self.sym("==") { Op::Eq } else if self.sym("<>") || self.sym("!=") { Op::Ne } else { break };
            l = Expr::Bin(op, Box::new(l), Box::new(self.cmp()?));
        }
        Ok(l)
    }
    fn cmp(&mut self) -> Result<Expr, String> {
        let mut l = self.add()?;
        loop {
            let op = if self.sym("<=") { Op::Le } else if self.sym(">=") { Op::Ge } else if self.sym("<") { Op::Lt } else if self.sym(">") { Op::Gt } else { break };
            l = Expr::Bin(op, Box::new(l), Box::new(self.add()?));
        }
        Ok(l)
    }
    fn add(&mut self) -> Result<Expr, String> {
        let mut l = self.mul()?;
        loop {
            let op = if self.sym("+") { Op::Add } else if self.sym("-") { Op::Sub } else { break };
            l = Expr::Bin(op, Box::new(l), Box::new(self.mul()?));
        }
        Ok(l)
    }
    fn mul(&mut self) -> Result<Expr, String> {
        let mut l = self.pow()?;
        loop {
            let op = if self.sym("*") { Op::Mul } else if self.sym("/") { Op::Div } else if self.sym("%") { Op::Mod } else { break };
            l = Expr::Bin(op, Box::new(l), Box::new(self.pow()?));
        }
        Ok(l)
    }
    fn pow(&mut self) -> Result<Expr, String> {
        let b = self.unary()?;
        if self.sym("^") || self.sym("**") {
            return Ok(Expr::Bin(Op::Pow, Box::new(b), Box::new(self.pow()?)));
        }
        Ok(b)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        if self.sym("-") { return Ok(Expr::Neg(Box::new(self.unary()?))); }
        if self.sym("+") { return self.unary(); }
        if self.sym("!") { return Ok(Expr::Not(Box::new(self.unary()?))); }
        self.primary()
    }
    fn primary(&mut self) -> Result<Expr, String> {
        match self.t.get(self.i).cloned() {
            Some(Tok::Num(n)) => { self.i += 1; Ok(Expr::Num(n)) }
            Some(Tok::LP) => {
                self.i += 1;
                let e = self.tern()?;
                if self.peek() != Some(&Tok::RP) { return Err("missing ')'".into()); }
                self.i += 1;
                Ok(e)
            }
            Some(Tok::Id(id)) => {
                self.i += 1;
                if self.peek() == Some(&Tok::LP) {
                    self.i += 1;
                    let mut args = Vec::new();
                    if self.peek() != Some(&Tok::RP) {
                        loop {
                            args.push(self.tern()?);
                            if self.peek() == Some(&Tok::Comma) { self.i += 1; } else { break; }
                        }
                    }
                    if self.peek() != Some(&Tok::RP) { return Err(format!("missing ')' after {id}(")); }
                    self.i += 1;
                    return Ok(Expr::Call(id, args));
                }
                Ok(match id.as_str() { "pi" => Expr::Num(std::f64::consts::PI), "e" => Expr::Num(std::f64::consts::E), _ => Expr::Var(id) })
            }
            t => Err(format!("unexpected {t:?}")),
        }
    }
}

pub fn parse(s: &str) -> Result<Expr, String> {
    let t = lex(s)?;
    let mut p = P { t, i: 0 };
    let e = p.tern()?;
    if p.i != p.t.len() { return Err(format!("unexpected {:?}", p.t[p.i])); }
    Ok(e)
}

pub fn eval(e: &Expr, look: &dyn Fn(&str) -> f64) -> f64 {
    let b = |v: bool| if v { 1.0 } else { 0.0 };
    match e {
        Expr::Num(n) => *n,
        Expr::Var(v) => look(v),
        Expr::Neg(a) => -eval(a, look),
        Expr::Not(a) => b(eval(a, look) == 0.0),
        Expr::Tern(c, x, y) => if eval(c, look) != 0.0 { eval(x, look) } else { eval(y, look) },
        Expr::Bin(op, l, r) => {
            let (x, y) = (eval(l, look), eval(r, look));
            match op {
                Op::Add => x + y, Op::Sub => x - y, Op::Mul => x * y,
                Op::Div => if y == 0.0 { 0.0 } else { x / y },
                Op::Mod => if y == 0.0 { 0.0 } else { x % y },
                Op::Pow => x.powf(y),
                Op::Eq => b(x == y), Op::Ne => b(x != y), Op::Lt => b(x < y), Op::Gt => b(x > y),
                Op::Le => b(x <= y), Op::Ge => b(x >= y),
                Op::And => b(x != 0.0 && y != 0.0), Op::Or => b(x != 0.0 || y != 0.0),
            }
        }
        Expr::Call(f, a) => {
            let v: Vec<f64> = a.iter().map(|x| eval(x, look)).collect();
            let a0 = v.first().copied().unwrap_or(0.0);
            let a1 = v.get(1).copied().unwrap_or(0.0);
            match f.as_str() {
                "abs" => a0.abs(), "ceil" => a0.ceil(), "floor" => a0.floor(), "trunc" => a0.trunc(),
                "round" => { let p = 10f64.powi(a1 as i32); (a0 * p).round() / p }
                "sqrt" => a0.sqrt(), "exp" => a0.exp(), "ln" => a0.ln(), "log" => a0.log10(),
                "sin" => a0.sin(), "cos" => a0.cos(), "tan" => a0.tan(),
                "asin" => a0.asin(), "acos" => a0.acos(), "atan" => a0.atan(), "atan2" => a0.atan2(a1),
                "min" => a0.min(a1), "max" => a0.max(a1),
                "clamp" => a0.clamp(a1.min(v.get(2).copied().unwrap_or(a1)), v.get(2).copied().unwrap_or(a1).max(a1)),
                "frac" => a0.fract(), "sgn" => a0.signum() * b(a0 != 0.0),
                "rad" => a0.to_radians(), "deg" => a0.to_degrees(),
                _ => 0.0,
            }
        }
    }
}

/// Evaluate a whole option value like "(#W#/2)" or "12". Returns None if it isn't numeric.
pub fn eval_str(s: &str, look: &dyn Fn(&str) -> f64) -> Option<f64> {
    let s = s.trim();
    if let Ok(n) = s.parse::<f64>() { return Some(n); }
    parse(s).ok().map(|e| eval(&e, look))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ev(s: &str) -> f64 { eval(&parse(s).unwrap(), &|n| if n == "measurecpu" { 40.0 } else { 0.0 }) }
    #[test]
    fn formulas() {
        assert_eq!(ev("1 + 2 * 3"), 7.0);
        assert_eq!(ev("(1 + 2) * 3"), 9.0);
        assert_eq!(ev("2 ^ 3 ^ 2"), 512.0);
        assert_eq!(ev("-3 + 5"), 2.0);
        assert_eq!(ev("10 % 4"), 2.0);
        assert_eq!(ev("MeasureCPU / 100"), 0.4);
        assert_eq!(ev("MeasureCPU > 50 ? 1 : 2"), 2.0);
        assert_eq!(ev("MeasureCPU = 40 && 1"), 1.0);
        assert_eq!(ev("round(3.14159, 2)"), 3.14);
        assert_eq!(ev("clamp(150, 0, 100)"), 100.0);
        assert_eq!(ev("0x10"), 16.0);
        assert!((ev("PI") - std::f64::consts::PI).abs() < 1e-12);
        assert_eq!(ev("1 / 0"), 0.0);
        assert!(parse("(1 + ").is_err());
    }
}
