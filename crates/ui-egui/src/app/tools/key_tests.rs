use super::*;

#[test]
fn combos_roundtrip() {
    let (m, k) = parse_combo("Cmd+Shift+K").unwrap();
    assert_eq!(k, Key::K);
    assert!(m.command && m.shift && !m.alt);
    assert_eq!(combo_text(m, k), "Cmd+Shift+K");
    assert_eq!(parse_combo("Alt+F5").map(|c| c.1), Some(Key::F5));
    assert!(parse_combo("Cmd+Quatsch").is_none());
    assert!(parse_combo("Cmd+").is_none());
}
