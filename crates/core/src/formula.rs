//! Formeln in TeX-Schreibweise (Teilmenge): Brüche, Hoch- und Tiefstellung, Wurzeln,
//! Summen/Integrale mit Grenzen, griechische Buchstaben und gängige Zeichen.
//! Ergebnis ist eine Liste aus Textstücken und Linien, die jede Oberfläche zeichnen kann.

#[derive(Clone, Debug, PartialEq)]
pub enum Math {
    Row(Vec<Math>),
    /// Text; `true` = kursiv (Variablen)
    Text(String, bool),
    Frac(Box<Math>, Box<Math>),
    Scripts { base: Box<Math>, sub: Option<Box<Math>>, sup: Option<Box<Math>> },
    Sqrt(Box<Math>),
    /// großer Operator (∑, ∫, ∏) mit Grenzen
    Big { op: String, sub: Option<Box<Math>>, sup: Option<Box<Math>> },
}

/// Ein gezeichnetes Stück, Koordinaten relativ zur Grundlinie links (y nach unten).
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text { x: f32, y: f32, size: f32, text: String, italic: bool },
    Line { pts: Vec<(f32, f32)>, width: f32 },
}

#[derive(Clone, Debug, Default)]
pub struct Boxed {
    pub w: f32,
    pub asc: f32,
    pub desc: f32,
    pub pieces: Vec<Piece>,
}

const SYMBOLS: &[(&str, &str)] = &[
    ("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ε"), ("varepsilon", "ε"), ("zeta", "ζ"), ("eta", "η"),
    ("theta", "θ"), ("iota", "ι"), ("kappa", "κ"), ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"), ("pi", "π"), ("rho", "ρ"),
    ("sigma", "σ"), ("tau", "τ"), ("upsilon", "υ"), ("phi", "φ"), ("varphi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"),
    ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"), ("Xi", "Ξ"), ("Pi", "Π"), ("Sigma", "Σ"), ("Phi", "Φ"), ("Psi", "Ψ"), ("Omega", "Ω"),
    ("infty", "∞"), ("pm", "±"), ("mp", "∓"), ("cdot", "·"), ("times", "×"), ("div", "÷"), ("le", "≤"), ("leq", "≤"), ("ge", "≥"), ("geq", "≥"),
    ("ne", "≠"), ("neq", "≠"), ("approx", "≈"), ("equiv", "≡"), ("sim", "∼"), ("propto", "∝"), ("to", "→"), ("rightarrow", "→"), ("leftarrow", "←"),
    ("Rightarrow", "⇒"), ("Leftarrow", "⇐"), ("Leftrightarrow", "⇔"), ("leftrightarrow", "↔"), ("mapsto", "↦"), ("partial", "∂"), ("nabla", "∇"),
    ("in", "∈"), ("notin", "∉"), ("subset", "⊂"), ("subseteq", "⊆"), ("supset", "⊃"), ("cup", "∪"), ("cap", "∩"), ("emptyset", "∅"),
    ("forall", "∀"), ("exists", "∃"), ("neg", "¬"), ("land", "∧"), ("lor", "∨"), ("ldots", "…"), ("cdots", "⋯"), ("dots", "…"),
    ("degree", "°"), ("circ", "∘"), ("prime", "′"), ("angle", "∠"), ("perp", "⊥"), ("parallel", "∥"), ("hbar", "ħ"), ("ell", "ℓ"),
    ("mathbb{R}", "ℝ"), ("quad", "  "), ("qquad", "    "), (",", " "), (";", " "), ("!", ""), (" ", " "), ("{", "{"), ("}", "}"), ("%", "%"),
    ("langle", "⟨"), ("rangle", "⟩"), ("lfloor", "⌊"), ("rfloor", "⌋"), ("lceil", "⌈"), ("rceil", "⌉"), ("|", "‖"),
    ("_", "_"), ("&", "&"), ("#", "#"), ("$", "$"), (":", " "), ("ast", "∗"), ("colon", ":"), ("gg", "≫"), ("ll", "≪"), ("mid", "|"), ("implies", "⇒"), ("iff", "⇔"),
    ("sin", "sin"), ("cos", "cos"), ("tan", "tan"), ("log", "log"), ("ln", "ln"), ("exp", "exp"), ("lim", "lim"), ("max", "max"), ("min", "min"),
    ("cot", "cot"), ("arcsin", "arcsin"), ("arccos", "arccos"), ("arctan", "arctan"), ("sinh", "sinh"), ("cosh", "cosh"), ("tanh", "tanh"), ("lg", "lg"), ("det", "det"), ("dim", "dim"), ("gcd", "gcd"),
];
const BIG: &[(&str, &str)] = &[("sum", "∑"), ("prod", "∏"), ("int", "∫"), ("iint", "∬"), ("oint", "∮"), ("bigcup", "⋃"), ("bigcap", "⋂")];

struct P<'a> {
    s: &'a [char],
    i: usize,
}

impl P<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn cmd(&mut self) -> String {
        let mut name = String::new();
        if let Some(c) = self.peek() {
            if !c.is_ascii_alphabetic() {
                self.i += 1;
                return c.to_string();
            }
        }
        while let Some(c) = self.peek().filter(char::is_ascii_alphabetic) {
            name.push(c);
            self.i += 1;
        }
        name
    }
    /// ein Argument: {…} oder ein einzelnes Zeichen/Kommando
    fn arg(&mut self, depth: usize) -> Result<Math, String> {
        // jede Ebene zählt, auch \sqrt\sqrt… und x^{^{…}}
        if depth > 40 {
            return Err("Formel zu tief verschachtelt".into());
        }
        while self.peek() == Some(' ') {
            self.i += 1;
        }
        match self.peek() {
            Some('{') => {
                self.i += 1;
                let r = self.row(depth + 1, true)?;
                Ok(r)
            }
            Some(_) => self.atom(depth + 1),
            None => Err("Argument fehlt".into()),
        }
    }
    /// Text in Klammern Zeichen für Zeichen, mit seinen Leerzeichen: `\text{pro Jahr}`.
    fn words(&mut self, depth: usize) -> Result<Math, String> {
        while self.peek() == Some(' ') {
            self.i += 1;
        }
        let Some(rest) = self.s.get(self.i + 1..).filter(|_| self.peek() == Some('{')) else { return self.arg(depth).map(upright) };
        let end = rest.iter().position(|c| *c == '}').ok_or("„{“ ohne „}“")?;
        let inner = &rest[..end];
        // Befehle darin versteht nur die Formel
        if inner.iter().any(|c| matches!(c, '\\' | '{' | '^' | '_' | '$')) {
            return self.arg(depth).map(upright);
        }
        self.i += end + 2;
        Ok(Math::Text(inner.iter().collect(), false))
    }
    /// Wurzel, auch mit Exponent davor: `\sqrt[3]{x}`.
    fn root(&mut self, depth: usize) -> Result<Math, String> {
        while self.peek() == Some(' ') {
            self.i += 1;
        }
        let mut degree = None;
        if self.peek() == Some('[') {
            let end = self.s[self.i..].iter().position(|c| *c == ']').ok_or("„[“ ohne „]“")?;
            let mut inner = P { s: &self.s[self.i + 1..self.i + end], i: 0 };
            degree = Some(inner.row(depth + 1, false)?);
            self.i += end + 1;
        }
        let root = Math::Sqrt(Box::new(self.arg(depth)?));
        Ok(match degree {
            Some(d) => Math::Row(vec![Math::Scripts { base: Box::new(Math::Text(String::new(), false)), sub: None, sup: Some(Box::new(d)) }, root]),
            None => root,
        })
    }
    fn atom(&mut self, depth: usize) -> Result<Math, String> {
        if depth > 40 {
            return Err("Formel zu tief verschachtelt".into());
        }
        let c = self.peek().ok_or("unerwartetes Ende")?;
        self.i += 1;
        Ok(match c {
            '\\' => {
                let name = self.cmd();
                match name.as_str() {
                    "frac" | "dfrac" | "tfrac" => {
                        let a = self.arg(depth)?;
                        let b = self.arg(depth)?;
                        Math::Frac(Box::new(a), Box::new(b))
                    }
                    "sqrt" => self.root(depth)?,
                    "text" | "mathrm" | "textrm" | "operatorname" => self.words(depth)?,
                    "mathbf" | "mathit" | "boldsymbol" => self.arg(depth)?,
                    "mathbb" => {
                        let a = self.arg(depth)?;
                        let t = plain(&a);
                        Math::Text(t.chars().map(|c| match c { 'R' => 'ℝ', 'N' => 'ℕ', 'Z' => 'ℤ', 'Q' => 'ℚ', 'C' => 'ℂ', o => o }).collect(), false)
                    }
                    "left" | "right" | "big" | "Big" | "bigl" | "bigr" => {
                        // Klammergröße wird nicht nachgebildet
                        match self.peek() {
                            Some('.') => {
                                self.i += 1;
                                Math::Text(String::new(), false)
                            }
                            Some(_) => self.atom(depth)?,
                            None => Math::Text(String::new(), false),
                        }
                    }
                    n => {
                        if let Some((_, op)) = BIG.iter().find(|(k, _)| *k == n) {
                            Math::Big { op: op.to_string(), sub: None, sup: None }
                        } else if let Some((_, t)) = SYMBOLS.iter().find(|(k, _)| *k == n) {
                            let italic = t.chars().count() == 1 && t.chars().all(|c| c.is_alphabetic() && c.is_lowercase());
                            Math::Text(t.to_string(), italic)
                        } else if n.is_empty() {
                            Math::Text("\\".into(), false)
                        } else {
                            return Err(format!("unbekannter Befehl \\{n}"));
                        }
                    }
                }
            }
            '{' => self.row(depth + 1, true)?,
            '}' => return Err("„}“ ohne „{“".into()),
            c if c.is_alphabetic() => Math::Text(c.to_string(), true),
            '*' => Math::Text("∗".into(), false),
            '-' => Math::Text("−".into(), false),
            c => Math::Text(c.to_string(), false),
        })
    }
    fn row(&mut self, depth: usize, braced: bool) -> Result<Math, String> {
        let mut items: Vec<Math> = Vec::new();
        loop {
            match self.peek() {
                None if braced => return Err("„{“ ohne „}“".into()),
                None => break,
                Some('}') if braced => {
                    self.i += 1;
                    break;
                }
                Some(' ') => {
                    self.i += 1;
                }
                Some(c @ ('^' | '_')) => {
                    self.i += 1;
                    let a = self.arg(depth)?;
                    let last = items.pop().unwrap_or(Math::Text(String::new(), false));
                    let merged = match last {
                        Math::Big { op, sub, sup } => {
                            if c == '^' {
                                Math::Big { op, sub, sup: Some(Box::new(a)) }
                            } else {
                                Math::Big { op, sub: Some(Box::new(a)), sup }
                            }
                        }
                        Math::Scripts { base, sub, sup } if (c == '^' && sup.is_none()) || (c == '_' && sub.is_none()) => {
                            if c == '^' {
                                Math::Scripts { base, sub, sup: Some(Box::new(a)) }
                            } else {
                                Math::Scripts { base, sub: Some(Box::new(a)), sup }
                            }
                        }
                        other => {
                            let (sub, sup) = if c == '^' { (None, Some(Box::new(a))) } else { (Some(Box::new(a)), None) };
                            Math::Scripts { base: Box::new(other), sub, sup }
                        }
                    };
                    items.push(merged);
                }
                Some(_) => {
                    let a = self.atom(depth)?;
                    // Buchstaben und Ziffern zu Wörtern zusammenfassen
                    if let (Some(Math::Text(prev, pi)), Math::Text(t, ti)) = (items.last_mut(), &a) {
                        let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',');
                        if *pi == *ti && *ti && t.chars().count() == 1 && prev.chars().all(char::is_alphabetic) || digits(prev) && digits(t) {
                            prev.push_str(t);
                            continue;
                        }
                    }
                    items.push(a);
                }
            }
        }
        Ok(if items.len() == 1 { items.pop().unwrap_or(Math::Row(Vec::new())) } else { Math::Row(items) })
    }
}

fn plain(m: &Math) -> String {
    match m {
        Math::Row(v) => v.iter().map(plain).collect(),
        Math::Text(t, _) => t.clone(),
        _ => String::new(),
    }
}

fn upright(m: Math) -> Math {
    match m {
        Math::Row(v) => Math::Row(v.into_iter().map(upright).collect()),
        Math::Text(t, _) => Math::Text(t, false),
        o => o,
    }
}

/// Liest eine Formel; Fehler nennen die Stelle in Worten.
pub fn parse(tex: &str) -> Result<Math, String> {
    let chars: Vec<char> = tex.chars().collect();
    if chars.len() > 2000 {
        return Err("Formel zu lang (höchstens 2000 Zeichen)".into());
    }
    let mut p = P { s: &chars, i: 0 };
    p.row(0, false).map_err(|e| format!("Formel: {e}"))
}

/// Setzt eine Formel. `tw(text, size, italic)` liefert Textbreiten.
pub fn layout(m: &Math, size: f32, tw: &dyn Fn(&str, f32, bool) -> f32) -> Boxed {
    let small = (size * 0.72).max(7.0);
    match m {
        Math::Text(t, it) => Boxed { w: tw(t, size, *it), asc: size * 0.78, desc: size * 0.24, pieces: vec![Piece::Text { x: 0.0, y: 0.0, size, text: t.clone(), italic: *it }] },
        Math::Row(v) => {
            let mut b = Boxed::default();
            for c in v {
                let cb = layout(c, size, tw);
                let gap = if matches!(c, Math::Text(t, false) if t.chars().all(|c| "=<>+−±×÷≤≥≠≈→⇒∈".contains(c))) { size * 0.18 } else { 0.0 };
                append(&mut b, cb, gap);
            }
            b
        }
        Math::Frac(a, d) => {
            let na = layout(a, small, tw);
            let nd = layout(d, small, tw);
            let w = na.w.max(nd.w) + size * 0.3;
            let axis = -size * 0.3;
            let gap = size * 0.12;
            let mut b = Boxed { w, asc: -axis + gap + na.desc + na.asc, desc: nd.asc + nd.desc + gap + axis, pieces: Vec::new() };
            b.pieces.push(Piece::Line { pts: vec![(0.0, axis), (w, axis)], width: (size / 16.0).max(0.8) });
            place(&mut b.pieces, na.pieces, (w - na.w) / 2.0, axis - gap - na.desc);
            place(&mut b.pieces, nd.pieces, (w - nd.w) / 2.0, axis + gap + nd.asc);
            b.desc = b.desc.max(size * 0.24);
            b
        }
        Math::Sqrt(inner) => {
            let ib = layout(inner, size, tw);
            let sign = size * 0.55;
            let top = -(ib.asc + size * 0.12);
            let lw = (size / 16.0).max(0.8);
            let mut b = Boxed { w: sign + ib.w + size * 0.1, asc: -top + lw, desc: ib.desc.max(size * 0.24), pieces: Vec::new() };
            b.pieces.push(Piece::Line { pts: vec![(0.0, -size * 0.25), (sign * 0.3, -size * 0.32), (sign * 0.55, ib.desc * 0.9), (sign * 0.9, top), (b.w, top)], width: lw });
            place(&mut b.pieces, ib.pieces, sign, 0.0);
            b
        }
        Math::Scripts { base, sub, sup } => {
            let mut b = layout(base, size, tw);
            let x = b.w;
            let mut w = 0.0f32;
            if let Some(sp) = sup {
                let sb = layout(sp, small, tw);
                let dy = -size * 0.42;
                b.asc = b.asc.max(sb.asc - dy);
                w = w.max(sb.w);
                place(&mut b.pieces, sb.pieces, x + size * 0.04, dy);
            }
            if let Some(sb) = sub {
                let sb = layout(sb, small, tw);
                let dy = size * 0.22;
                b.desc = b.desc.max(sb.desc + dy);
                w = w.max(sb.w);
                place(&mut b.pieces, sb.pieces, x + size * 0.04, dy);
            }
            b.w = x + w + size * 0.08;
            b
        }
        Math::Big { op, sub, sup } => {
            let big = size * 1.45;
            let ob = layout(&Math::Text(op.clone(), false), big, tw);
            let lo = sub.as_ref().map(|s| layout(s, small * 0.9, tw));
            let hi = sup.as_ref().map(|s| layout(s, small * 0.9, tw));
            let w = ob.w.max(lo.as_ref().map(|b| b.w).unwrap_or(0.0)).max(hi.as_ref().map(|b| b.w).unwrap_or(0.0)) + size * 0.2;
            let oy = size * 0.25;
            let mut b = Boxed { w, asc: ob.asc - oy, desc: ob.desc + oy, pieces: Vec::new() };
            place(&mut b.pieces, ob.pieces, (w - ob.w) / 2.0, oy);
            if let Some(h) = hi {
                let y = oy - ob.asc - h.desc - size * 0.05;
                b.asc = b.asc.max(-(y - h.asc));
                place(&mut b.pieces, h.pieces, (w - h.w) / 2.0, y);
            }
            if let Some(l) = lo {
                let y = oy + ob.desc + l.asc;
                b.desc = b.desc.max(y + l.desc);
                place(&mut b.pieces, l.pieces, (w - l.w) / 2.0, y);
            }
            b
        }
    }
}

fn append(b: &mut Boxed, c: Boxed, gap: f32) {
    let x = b.w + gap;
    b.asc = b.asc.max(c.asc);
    b.desc = b.desc.max(c.desc);
    place(&mut b.pieces, c.pieces, x, 0.0);
    b.w = x + c.w + gap;
}

fn place(out: &mut Vec<Piece>, pieces: Vec<Piece>, dx: f32, dy: f32) {
    for p in pieces {
        out.push(match p {
            Piece::Text { x, y, size, text, italic } => Piece::Text { x: x + dx, y: y + dy, size, text, italic },
            Piece::Line { pts, width } => Piece::Line { pts: pts.into_iter().map(|(x, y)| (x + dx, y + dy)).collect(), width },
        });
    }
}

/// Kleine Ziffern oben, wo es sie als Zeichen gibt: „³“ vor einer Wurzel, „¹⁴“ vor einem Element.
fn raised(m: &Math) -> Option<String> {
    const UP: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let t = plain(m);
    t.chars().map(|c| if c == 'n' { Some('ⁿ') } else { c.to_digit(10).map(|d| UP[d as usize]) }).collect::<Option<String>>().filter(|t| !t.is_empty())
}

/// Formel als lesbarer Text (für Export in Textformate).
pub fn to_text(tex: &str) -> String {
    /// Hoch- oder Tiefgestelltes; mehrere Teile brauchen Klammern: „x^(a+b)“ ist nicht „x^a+b“.
    fn script(sign: char, m: &Math, out: &mut String) {
        out.push(sign);
        let one = !matches!(m, Math::Row(v) if v.len() > 1);
        if !one {
            out.push('(');
        }
        walk(m, out);
        if !one {
            out.push(')');
        }
    }
    fn walk(m: &Math, out: &mut String) {
        match m {
            Math::Row(v) => v.iter().for_each(|c| walk(c, out)),
            Math::Text(t, _) => out.push_str(t),
            Math::Frac(a, b) => {
                out.push('(');
                walk(a, out);
                out.push_str(")/(");
                walk(b, out);
                out.push(')');
            }
            Math::Sqrt(a) => {
                out.push_str("√(");
                walk(a, out);
                out.push(')');
            }
            Math::Scripts { base, sub, sup } => {
                if let (true, None, Some(t)) = (plain(base).is_empty() && matches!(**base, Math::Text(..)), sub, sup.as_deref().and_then(raised)) {
                    return out.push_str(&t);
                }
                walk(base, out);
                if let Some(s) = sub {
                    script('_', s, out);
                }
                if let Some(s) = sup {
                    script('^', s, out);
                }
            }
            Math::Big { op, sub, sup } => {
                out.push_str(op);
                if let Some(s) = sub {
                    script('_', s, out);
                }
                if let Some(s) = sup {
                    script('^', s, out);
                }
                out.push(' ');
            }
        }
    }
    match parse(tex) {
        Ok(m) => {
            let mut s = String::new();
            walk(&m, &mut s);
            s
        }
        Err(_) => tex.to_string(),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod depth_tests;

