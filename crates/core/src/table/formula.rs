//! Formeln in Tabellenzellen wie in Word: `=SUM(ABOVE)`, `=A2*1,2`, `=AVERAGE(B2:B5)`.
//!
//! Zellen heißen wie in einer Tabellenkalkulation (A1 = links oben). Argumente trennt ein
//! Semikolon oder ein Komma; ein Komma zwischen zwei Ziffern ist ein Dezimalkomma.

use super::*;

/// Funktionen: Kennung, deutscher Name. Die ersten fünf versteht auch Excel über einen Bereich.
pub const FUNCTIONS: [(&str, &str); 15] = [
    ("SUM", "SUMME"),
    ("AVERAGE", "MITTELWERT"),
    ("COUNT", "ANZAHL"),
    ("MAX", "MAX"),
    ("MIN", "MIN"),
    ("PRODUCT", "PRODUKT"),
    ("ROUND", "RUNDEN"),
    ("ABS", "ABS"),
    ("INT", "GANZZAHL"),
    ("IF", "WENN"),
    ("AND", "UND"),
    ("OR", "ODER"),
    ("NOT", "NICHT"),
    ("MOD", "REST"),
    ("SIGN", "VORZEICHEN"),
];

/// Was das Formelfenster für eine Funktion einsetzt: ein Beispiel, das zeigt, was in die Klammer gehört.
pub fn sample(f: &str) -> String {
    let inside = match f {
        "IF" => "A1>0;1;0",
        "AND" | "OR" => "A1>0;B1>0",
        "NOT" => "A1>0",
        "MOD" => "A1;2",
        "SIGN" => "A1",
        _ => "ABOVE",
    };
    format!("{f}({inside})")
}

/// Name einer Zelle (A1).
pub fn cell_name(r: usize, c: usize) -> String {
    let (mut n, mut s) = (c + 1, String::new());
    while n > 0 {
        s.insert(0, (b'A' + ((n - 1) % 26) as u8) as char);
        n = (n - 1) / 26;
    }
    format!("{s}{}", r + 1)
}

pub(super) fn parse_cell(s: &str) -> Option<(usize, usize)> {
    let split = s.find(|c: char| c.is_ascii_digit())?;
    let (l, d) = s.split_at(split);
    if l.is_empty() || l.len() > 2 || !l.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    let col = l.bytes().fold(0usize, |a, b| a * 26 + (b - b'A') as usize + 1) - 1;
    Some((d.parse::<usize>().ok()?.checked_sub(1)?, col))
}

/// Zeile und Spalte
pub(super) type At = (usize, usize);

struct Parser<'a> {
    src: Vec<char>,
    i: usize,
    t: &'a Table,
    at: (usize, usize),
    depth: usize,
    /// deutsche Schreibweise in den gelesenen Zellen
    de: bool,
    /// Kommas trennen nur Angaben, auch zwischen zwei Ziffern
    commas: bool,
}

/// Formel in der Zelle `at` ausrechnen. Zweiter Wert: deutsche Schreibweise der Zahlen.
/// Geht sie mit Dezimalkomma nicht auf, trennen die Kommas Angaben wie im englischen Word: `=IF(A1>5,10,0)`.
pub fn eval(t: &Table, at: (usize, usize), formula: &str) -> Result<(f64, bool)> {
    let first = read(t, at, formula, false);
    if first.is_ok() || !formula.contains(',') || formula.contains(';') {
        return first;
    }
    read(t, at, formula, true).or(first)
}

fn read(t: &Table, at: (usize, usize), formula: &str, commas: bool) -> Result<(f64, bool)> {
    let src = formula.trim().trim_start_matches('=').to_uppercase();
    if src.trim().is_empty() {
        return Err("die Formel ist leer".into());
    }
    let mut p = Parser { src: src.chars().collect(), i: 0, t, at, depth: 0, de: false, commas };
    let v = p.compared()?;
    p.space();
    if p.i < p.src.len() {
        return Err(format!("die Formel ist ab „{}“ nicht verständlich", p.src[p.i..].iter().collect::<String>()));
    }
    if !v.is_finite() {
        return Err("die Formel teilt durch null oder wird zu groß".into());
    }
    let de = p.de || !commas && formula.chars().zip(formula.chars().skip(1)).any(|(a, b)| a == ',' && b.is_ascii_digit());
    Ok((v, de))
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.src.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.space();
        let hit = self.src.get(self.i) == Some(&c);
        self.i += usize::from(hit);
        hit
    }

    /// Vergleich wie in Word: 1, wenn er stimmt, sonst 0. Ohne Vergleichszeichen der Wert selbst.
    fn compared(&mut self) -> Result<f64> {
        let a = self.sum()?;
        let op = ["<=", ">=", "<>", "=", "<", ">"].into_iter().find(|op| {
            self.space();
            op.chars().enumerate().all(|(k, c)| self.src.get(self.i + k) == Some(&c))
        });
        let Some(op) = op else { return Ok(a) };
        self.i += op.len();
        let b = self.sum()?;
        // 0,1 + 0,2 ist 0,3, auch wenn der Rechner es knapp verfehlt
        let same = a == b || (a - b).abs() <= 1e-14 * a.abs().max(b.abs());
        Ok(f64::from(match op {
            "=" => same,
            "<>" => !same,
            "<=" => a < b || same,
            ">=" => a > b || same,
            "<" => a < b && !same,
            _ => a > b && !same,
        }))
    }

    fn sum(&mut self) -> Result<f64> {
        self.depth += 1;
        if self.depth > 40 {
            return Err("die Formel ist zu tief verschachtelt".into());
        }
        let mut v = self.product()?;
        loop {
            if self.eat('+') {
                v += self.product()?;
            } else if self.eat('-') {
                v -= self.product()?;
            } else {
                self.depth -= 1;
                return Ok(v);
            }
        }
    }

    fn product(&mut self) -> Result<f64> {
        let mut v = self.power()?;
        loop {
            if self.eat('*') {
                v *= self.power()?;
            } else if self.eat('/') {
                v /= self.power()?;
            } else {
                return Ok(v);
            }
        }
    }

    fn power(&mut self) -> Result<f64> {
        let mut neg = false;
        loop {
            if self.eat('-') {
                neg = !neg;
            } else if !self.eat('+') {
                break;
            }
        }
        let mut v = self.atom()?;
        while self.eat('%') {
            v /= 100.0;
        }
        if self.eat('^') {
            self.depth += 1;
            if self.depth > 40 {
                return Err("die Formel ist zu tief verschachtelt".into());
            }
            v = v.powf(self.power()?);
            self.depth -= 1;
        }
        Ok(if neg { -v } else { v })
    }

    fn word(&mut self) -> String {
        self.space();
        let start = self.i;
        while self.src.get(self.i).is_some_and(|c| c.is_alphanumeric()) {
            self.i += 1;
        }
        self.src[start..self.i].iter().collect()
    }

    fn atom(&mut self) -> Result<f64> {
        if self.eat('(') {
            let v = self.compared()?;
            return if self.eat(')') { Ok(v) } else { Err("in der Formel fehlt eine schließende Klammer".into()) };
        }
        self.space();
        if self.src.get(self.i).is_some_and(|c| c.is_ascii_digit()) {
            return self.number();
        }
        let w = self.word();
        if w.is_empty() {
            return Err("in der Formel fehlt ein Wert".into());
        }
        if let Some((f, _)) = FUNCTIONS.iter().find(|(a, b)| *a == w || *b == w) {
            return if matches!(*f, "IF" | "AND" | "OR" | "NOT" | "MOD" | "SIGN") { self.decide(f) } else { self.call(f) };
        }
        if let "TRUE" | "WAHR" | "FALSE" | "FALSCH" = w.as_str() {
            return Ok(f64::from(matches!(w.as_str(), "TRUE" | "WAHR")));
        }
        match parse_cell(&w) {
            Some((r, c)) => {
                self.t.check_cell(r, c).map_err(|_| format!("die Zelle {w} gibt es nicht"))?;
                Ok(self.value(r, c).unwrap_or(0.0))
            }
            None => Err(format!("„{w}“ ist in einer Formel nicht bekannt")),
        }
    }

    fn number(&mut self) -> Result<f64> {
        let mut s = String::new();
        while let Some(&c) = self.src.get(self.i) {
            let digit_next = self.src.get(self.i + 1).is_some_and(|c| c.is_ascii_digit());
            if c.is_ascii_digit() {
                s.push(c);
            } else if (c == '.' || c == ',' && !self.commas) && digit_next && !s.contains('.') {
                s.push('.');
            } else {
                break;
            }
            self.i += 1;
        }
        s.parse().map_err(|_| format!("„{s}“ ist keine Zahl"))
    }

    /// Zahl einer Zelle; leere Zellen und Text haben keine.
    fn value(&mut self, r: usize, c: usize) -> Option<f64> {
        let (v, de) = parse_number(self.t.cells.get(r)?.get(c)?)?;
        self.de |= de;
        Some(v)
    }

    fn call(&mut self, f: &str) -> Result<f64> {
        if !self.eat('(') {
            return Err(format!("nach {f} fehlt die Klammer"));
        }
        let mut v: Vec<f64> = Vec::new();
        loop {
            self.argument(&mut v)?;
            if self.eat(')') {
                break;
            }
            if !(self.eat(';') || self.eat(',')) {
                return Err("in der Formel fehlt eine schließende Klammer".into());
            }
        }
        let first = || v.first().copied().ok_or_else(|| "in diesem Bereich steht keine Zahl".to_string());
        Ok(match f {
            "SUM" => v.iter().sum(),
            "COUNT" => v.len() as f64,
            "PRODUCT" => first().map(|_| v.iter().product())?,
            "AVERAGE" => first().map(|_| v.iter().sum::<f64>() / v.len() as f64)?,
            "MAX" => first().map(|_| v.iter().copied().fold(f64::MIN, f64::max))?,
            "MIN" => first().map(|_| v.iter().copied().fold(f64::MAX, f64::min))?,
            "ABS" => first()?.abs(),
            "INT" => first()?.floor(),
            _ => round_to(first()?, v.get(1).copied().unwrap_or(0.0).clamp(-9.0, 9.0) as i32),
        })
    }

    /// Funktionen mit fester Zahl von Angaben; jede ist ein eigener Ausdruck, leere Zellen zählen als 0.
    fn decide(&mut self, f: &str) -> Result<f64> {
        if !self.eat('(') {
            return Err(format!("nach {f} fehlt die Klammer"));
        }
        let mut v = vec![self.compared()?];
        while !self.eat(')') {
            if !(self.eat(';') || self.eat(',')) {
                return Err("in der Formel fehlt eine schließende Klammer".into());
            }
            v.push(self.compared()?);
        }
        let need = match f {
            "IF" => 3,
            "MOD" => 2,
            "NOT" | "SIGN" => 1,
            _ => v.len(),
        };
        if v.len() != need {
            return Err(format!("{f} braucht andere Angaben, zum Beispiel {}", sample(f)));
        }
        let yes = |x: &f64| *x != 0.0;
        Ok(match f {
            "IF" => v[if yes(&v[0]) { 1 } else { 2 }],
            "AND" => f64::from(v.iter().all(yes)),
            "OR" => f64::from(v.iter().any(yes)),
            "NOT" => f64::from(!yes(&v[0])),
            "SIGN" => if yes(&v[0]) { v[0].signum() } else { 0.0 },
            // wie in Excel hat der Rest das Vorzeichen des Teilers
            _ => v[0] - v[1] * (v[0] / v[1]).floor(),
        })
    }

    /// Ein Argument: Richtung (ABOVE, LEFT …), Bereich (A1:B3), einzelne Zelle oder Ausdruck.
    fn argument(&mut self, out: &mut Vec<f64>) -> Result<()> {
        let start = self.i;
        let w = self.word();
        let (r, c) = self.at;
        let (rows, cols) = (self.t.rows(), self.t.cols());
        // bis zur ersten leeren Zelle, wie in Word
        let run: Option<Vec<(usize, usize)>> = match w.as_str() {
            "ABOVE" | "ÜBER" => Some((0..r).rev().map(|x| (x, c)).collect()),
            "BELOW" | "UNTER" => Some((r + 1..rows).map(|x| (x, c)).collect()),
            "LEFT" | "LINKS" => Some((0..c).rev().map(|x| (r, x)).collect()),
            "RIGHT" | "RECHTS" => Some((c + 1..cols).map(|x| (r, x)).collect()),
            _ => None,
        };
        if let Some(run) = run {
            for (x, y) in run {
                if self.t.fmt.span(x, y).is_none() {
                    continue;
                }
                if self.t.cells[x][y].trim().is_empty() {
                    break;
                }
                out.extend(self.value(x, y));
            }
            return Ok(());
        }
        if let Some(a) = parse_cell(&w) {
            if self.eat(':') {
                let w2 = self.word();
                let b = parse_cell(&w2).ok_or_else(|| format!("„{w2}“ ist keine Zelle"))?;
                self.t.check_cell(a.0.max(b.0), a.1.max(b.1)).map_err(|_| format!("den Bereich {w}:{w2} gibt es nicht"))?;
                for x in a.0.min(b.0)..=a.0.max(b.0) {
                    for y in a.1.min(b.1)..=a.1.max(b.1) {
                        out.extend(self.value(x, y));
                    }
                }
                return Ok(());
            }
            self.space();
            // einzelne Zelle: leere zählen nicht mit
            if matches!(self.src.get(self.i), Some(')' | ';' | ',')) {
                self.t.check_cell(a.0, a.1).map_err(|_| format!("die Zelle {w} gibt es nicht"))?;
                out.extend(self.value(a.0, a.1));
                return Ok(());
            }
        }
        self.i = start;
        out.push(self.compared()?);
        Ok(())
    }
}

impl Table {
    /// Rechnet die Formel der Zelle mit einer einzigen Funktion über einen Bereich? Dann Funktion und
    /// Ecken des Bereichs, für Programme, die „ABOVE“ und Ähnliches nicht kennen.
    pub fn range_formula(&self, r: usize, c: usize) -> Option<(&'static str, At, At)> {
        let f = self.fmt.cells.get(&(r, c))?.formula.as_deref()?.trim().trim_start_matches('=').to_uppercase();
        let (name, arg) = f.strip_suffix(')')?.split_once('(')?;
        let f = FUNCTIONS[..5].iter().find(|(a, b)| [*a, *b].contains(&name.trim()))?.0;
        let free = |x: usize, y: usize| self.cells[x][y].trim().is_empty() && self.fmt.span(x, y).is_some();
        let (from, to) = match arg.trim() {
            "ABOVE" | "ÜBER" => (((0..r).rev().take_while(|&x| !free(x, c)).last()?, c), (r - 1, c)),
            "LEFT" | "LINKS" => ((r, (0..c).rev().take_while(|&y| !free(r, y)).last()?), (r, c - 1)),
            a => {
                let (a, b) = a.split_once(':')?;
                let (a, b) = (parse_cell(a.trim())?, parse_cell(b.trim())?);
                ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
            }
        };
        let hit = (from.0..=to.0).contains(&r) && (from.1..=to.1).contains(&c);
        (self.check_cell(to.0, to.1).is_ok() && !hit).then_some((f, from, to))
    }

    /// Formel in eine Zelle setzen und ausrechnen; `None` entfernt sie (der Text bleibt).
    pub fn set_formula(&mut self, r: usize, c: usize, formula: Option<&str>, number: Option<&str>) -> Result<String> {
        self.check_cell(r, c)?;
        let (r, c) = self.fmt.anchor(r, c);
        let Some(f) = formula.map(str::trim).filter(|f| !f.trim_start_matches('=').trim().is_empty()) else {
            if let Some(x) = self.fmt.cells.get_mut(&(r, c)) {
                *x = x.without_formula();
            }
            return Ok(self.cells[r][c].clone());
        };
        let f = format!("={}", f.trim_start_matches('='));
        let (v, de) = eval(self, (r, c), &f)?;
        let text = format_as(v, number.unwrap_or(""), de);
        self.cells[r][c] = text.clone();
        let x = self.fmt.cells.entry((r, c)).or_default();
        x.formula = Some(f);
        x.number = number.map(str::trim).filter(|n| !n.is_empty()).map(String::from);
        Ok(text)
    }

    /// Alle Formeln neu ausrechnen (F9 in Word). Gibt zurück, wie viele sich nicht rechnen ließen.
    pub fn recalc(&mut self) -> usize {
        let all: Vec<((usize, usize), String, Option<String>)> = self.fmt.cells.iter().filter_map(|(k, f)| f.formula.clone().map(|x| (*k, x, f.number.clone()))).collect();
        let mut failed = 0;
        let before = self.cells.clone();
        // so oft, bis sich nichts mehr ändert: Formeln können Ergebnisse weiter unten verwenden
        for turn in 0.. {
            let old = self.cells.clone();
            failed = 0;
            for ((r, c), f, n) in &all {
                match eval(self, (*r, *c), f) {
                    Ok((v, de)) => self.cells[*r][*c] = format_as(v, n.as_deref().unwrap_or(""), de),
                    Err(_) => failed += 1,
                }
            }
            if self.cells == old {
                break;
            }
            if turn > all.len() {
                // sie rechnen im Kreis: dann bleibt alles, wie es war
                self.cells = before;
                return all.len();
            }
        }
        failed
    }
}
