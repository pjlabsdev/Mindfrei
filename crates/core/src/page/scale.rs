//! Maßstab als Verhältnis wie auf technischen Zeichnungen (ISO 5455): 1:1, 1:2, 2:1.

/// Übliche Maßstäbe für die Auswahl (Faktor, Anzeige)
pub const SCALES: [(f32, &str); 10] = [(4.0, "4:1"), (2.0, "2:1"), (1.5, "1,5:1"), (1.0, "1:1"), (0.75, "1:1,33"), (0.5, "1:2"), (0.4, "1:2,5"), (0.25, "1:4"), (0.2, "1:5"), (0.1, "1:10")];

fn number(x: f32) -> String {
    let r = (x * 100.0).round() / 100.0;
    if (r - r.round()).abs() < 0.005 {
        format!("{:.0}", r)
    } else {
        format!("{r:.2}").trim_end_matches('0').replace('.', ",")
    }
}

/// Faktor (1 = Originalgröße) als Verhältnis: 0,5 → „1:2“, 2 → „2:1“, 0,4 → „1:2,5“.
pub fn scale_ratio(factor: f32) -> String {
    if !factor.is_finite() || factor <= 0.0 {
        return "1:1".into();
    }
    if factor >= 1.0 {
        format!("{}:1", number(factor))
    } else {
        format!("1:{}", number(1.0 / factor))
    }
}

/// Verhältnis lesen: „1:2“ → 0,5, „2:1“ → 2, „1:2,5“ → 0,4; auch „50 %“ → 0,5.
pub fn parse_scale(s: &str) -> Option<f32> {
    let s = s.trim();
    let num = |t: &str| t.trim().replace(',', ".").parse::<f32>().ok().filter(|x| x.is_finite() && *x > 0.0);
    let f = if let Some((a, b)) = s.split_once(':') {
        num(a)? / num(b)?
    } else {
        num(s.strip_suffix('%')?)? / 100.0
    };
    (f.is_finite() && f > 0.0).then_some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratios() {
        assert_eq!(scale_ratio(1.0), "1:1");
        assert_eq!(scale_ratio(0.5), "1:2");
        assert_eq!(scale_ratio(2.0), "2:1");
        assert_eq!(scale_ratio(0.4), "1:2,5");
        assert_eq!(scale_ratio(0.1), "1:10");
        assert_eq!(scale_ratio(0.37), "1:2,7");
        assert_eq!(parse_scale("1:2"), Some(0.5));
        assert_eq!(parse_scale(" 2 : 1 "), Some(2.0));
        assert_eq!(parse_scale("1:2,5"), Some(0.4));
        assert_eq!(parse_scale("50 %"), Some(0.5));
        assert_eq!(parse_scale("1:0"), None);
        assert_eq!(parse_scale("abc"), None);
        for (f, label) in SCALES {
            assert_eq!(scale_ratio(f), label);
            assert!((parse_scale(label).unwrap() - f).abs() < 0.01);
        }
    }
}
