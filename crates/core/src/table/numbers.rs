//! Zahlen in Zellen lesen und schreiben.

/// Zahl aus einer Zelle: erlaubt „12.400“, „1.234,5“, „1,5“, „3.25“, „-7“, „12 %“, „€ 30“.
/// Zweiter Wert: deutsche Schreibweise (Komma oder Tausenderpunkt) erkannt.
pub fn parse_number(s: &str) -> Option<(f64, bool)> {
    // „100.-“ und „30,- €“ sind ganze Beträge, „−7“ trägt das Minuszeichen aus der Typografie
    let s = s.trim().trim_end_matches(['€', '$', '£', '\u{a0}', ' ']);
    let s = [",-", ",–", ",—", ".-", ".–", ".—"].iter().find_map(|e| s.strip_suffix(e)).unwrap_or(s);
    let t: String = s.chars().map(|c| if c == '−' { '-' } else { c }).filter(|c| !c.is_whitespace() && !matches!(c, '€' | '$' | '%' | '£' | '\u{a0}' | '\'')).collect();
    if t.is_empty() || !t.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let (comma, dot) = (t.contains(','), t.contains('.'));
    let thousands_dots = |x: &str| {
        let parts: Vec<&str> = x.trim_start_matches(['-', '+']).split('.').collect();
        // „0.125“ ist ein Achtel
        parts.len() > 1 && !parts[0].is_empty() && !parts[0].starts_with('0') && parts[0].len() <= 3 && parts[1..].iter().all(|p| p.len() == 3)
    };
    let (norm, de) = match (comma, dot) {
        (true, true) => {
            if t.rfind(',') > t.rfind('.') {
                (t.replace('.', "").replace(',', "."), true)
            } else {
                (t.replace(',', ""), false)
            }
        }
        // „1,234,567“: mehrere Kommas trennen nur Tausender
        (true, false) if t.matches(',').count() > 1 && thousands_dots(&t.replace(',', ".")) => (t.replace(',', ""), false),
        (true, false) => (t.replace(',', "."), true),
        (false, true) if thousands_dots(&t) => (t.replace('.', ""), true),
        _ => (t.clone(), false),
    };
    norm.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| (v, de))
}

/// Kaufmännisch auf `places` Stellen gerundet, wie Word und Excel es zeigen: 1,5 · 1,19 = 1,785 wird 1,79.
/// Der Rechner hält 1,785 als 1,78499…; auf 15 Stellen gesehen ist die Fünf wieder da.
pub fn round_to(v: f64, places: i32) -> f64 {
    let k = 10f64.powi(places.abs());
    let x = if places < 0 { v / k } else { v * k };
    let near = format!("{x:.14e}").parse::<f64>().unwrap_or(x).round();
    let r = if places < 0 { near * k } else { near / k };
    // zu groß zum Verschieben: dann gibt es auch keine Nachkommastellen
    if r.is_finite() { r } else { v }
}

/// Ergebnis lesbar: ganze Zahlen ohne Nachkommastellen, sonst höchstens zwei; deutsch mit
/// Komma und Tausenderpunkt, wenn die Zellen so geschrieben waren.
pub fn format_number(v: f64, de: bool) -> String {
    let neg = v < 0.0;
    let r = round_to(v.abs(), 2);
    let int = r.trunc();
    let frac = ((r - r.trunc()) * 100.0).round() as u64;
    let digits = format!("{int:.0}");
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if de && i > 0 && (digits.len() - i).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    let mut s = if neg && (int > 0.0 || frac > 0) { format!("-{grouped}") } else { grouped };
    if frac > 0 {
        let f = format!("{frac:02}");
        let f = f.trim_end_matches('0');
        s.push(if de { ',' } else { '.' });
        s.push_str(f);
    }
    s
}

/// Zahl nach einem Zahlenformat wie in Word: `0`, `0,00`, `#.##0`, `#.##0,00`, `0 %`, `#.##0,00 €`.
/// Leeres Format = [`format_number`].
pub fn format_as(v: f64, pattern: &str, de: bool) -> String {
    let p = pattern.trim();
    let Some(end) = p.rfind(['0', '#']) else { return format_number(v, de) };
    let start = p.find(['0', '#']).unwrap_or(0);
    let (body, prefix, suffix) = (&p[start..=end], &p[..start], &p[end + 1..]);
    let decimals = body.rfind(',').map_or(0, |i| body.len() - i - 1).min(9);
    let grouped = body.contains('.');
    let text = format!("{:.*}", decimals, round_to(v.abs(), decimals as i32));
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    let mut out = String::new();
    for (i, ch) in int.chars().enumerate() {
        if grouped && i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    if !frac.is_empty() {
        out.push(',');
        out.push_str(frac);
    }
    let zero = !text.chars().any(|c| c.is_ascii_digit() && c != '0');
    format!("{prefix}{}{out}{suffix}", if v < 0.0 && !zero { "-" } else { "" })
}
