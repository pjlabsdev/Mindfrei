use super::*;
use super::gantt::civil;

#[test]
fn outline_colors_readable_on_dark_ui() {
    // Dunkle Schrift und dunkle Astfarben auf dunkler Oberfläche müssen lesbar werden.
    let bg = super::Tok::palette(true).card;
    for c in [Color32::from_rgb(0x24, 0x24, 0x24), Color32::from_rgb(0x1f, 0x3a, 0x93), Color32::from_rgb(0x00, 0x83, 0x8a)] {
        assert!(contrast(legible(c, bg), bg) >= 4.5);
    }
    let light = super::Tok::palette(false).card;
    assert!(contrast(legible(Color32::from_rgb(0xff, 0xe0, 0x66), light), light) >= 4.5);
    // Gut lesbare Farben bleiben unverändert.
    assert_eq!(legible(Color32::WHITE, bg), Color32::WHITE);
}

#[test]
fn dates_roundtrip() {
    let n = draw::day_number(2026, 12, 15);
    assert_eq!(civil(n), (2026, 12, 15));
    assert_eq!(draw::day_number(1970, 1, 1), 0);
    assert_eq!(draw::parse_date("15.12.2026"), Some((2026, 12, 15)));
}
