use super::*;

#[test]
fn parses_common_formulas() {
    for f in ["E = mc^2", "\\frac{a+b}{2}", "x_{i}^{2}", "\\sqrt{x^2+y^2}", "\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}", "\\int_0^\\infty e^{-x} dx", "\\alpha \\le \\beta", "\\left( a \\right)", "\\text{Umsatz} \\cdot 1,19"] {
        let m = parse(f).unwrap_or_else(|e| panic!("{f}: {e}"));
        let b = layout(&m, 16.0, &|s, z, _| s.chars().count() as f32 * z * 0.5);
        assert!(b.w > 0.0 && b.asc > 0.0, "{f}");
    }
    assert!(parse("\\frac{a}{b").is_err());
    assert!(parse("a}").is_err());
    assert!(parse("\\nichtda").is_err());
    assert_eq!(to_text("\\frac{1}{2} \\pi r^2"), "(1)/(2)πr^2");
    for (tex, text) in [
        ("\\text{Umsatz pro Jahr} \\cdot 2", "Umsatz pro Jahr·2"),
        ("\\text{Kosten-Plan}", "Kosten-Plan"),
        ("\\sqrt[3]{x}", "³√(x)"),
        ("\\sqrt[n]{a+b}", "ⁿ√(a+b)"),
        ("x^{a+b}", "x^(a+b)"),
        ("x_{10}", "x_10"),
        ("\\sum_{i=1}^{n} i", "∑_(i=1)^n i"),
        ("50\\,\\% \\& \\text{H}_2\\text{O}", "50 %&H_2O"),
    ] {
        assert_eq!(to_text(tex), text, "{tex}");
    }
    for bad in ["\\sqrt[3", "\\sqrt[3]", "\\text{a", "\\text"] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn fraction_stacks_vertically() {
    let m = parse("\\frac{a}{b}").unwrap();
    let b = layout(&m, 20.0, &|s, z, _| s.len() as f32 * z * 0.5);
    let ys: Vec<f32> = b.pieces.iter().filter_map(|p| if let Piece::Text { y, .. } = p { Some(*y) } else { None }).collect();
    assert_eq!(ys.len(), 2);
    assert!(ys[0] < ys[1], "Zähler über dem Nenner");
}
