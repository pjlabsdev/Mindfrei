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

#[test]
fn iso_calendar_weeks() {
    use super::gantt::iso_week;
    let w = |y, m, d| iso_week(draw::day_number(y, m, d));
    // Stichtage nach ISO 8601
    assert_eq!(w(2026, 12, 18), 51);
    assert_eq!(w(2026, 1, 1), 1); // Donnerstag
    assert_eq!(w(2027, 1, 1), 53); // Freitag gehört noch zur KW 53 von 2026
    assert_eq!(w(2027, 1, 4), 1);
    assert_eq!(w(2021, 1, 3), 53);
    assert_eq!(w(2024, 12, 30), 1); // Montag der KW 1 von 2025
    assert_eq!(w(2020, 12, 31), 53);
}

/// Die Gliederung zeigt nur Text. Trägt ein Punkt mehr, steht es dahinter.
#[test]
fn the_outline_names_what_a_topic_carries() {
    crate::i18n::set(Some("de"));
    let mut m = Map::new("M");
    let a = m.add_child(m.root, "A");
    assert!(crate::app::objects::carried(&m.nodes[a]).is_empty());
    let n = &mut m.nodes[a];
    (n.table, n.formula, n.callout) = (Some(vec![vec!["x".into()]]), Some("a^2".into()), Some("Hinweis".into()));
    assert_eq!(crate::app::objects::carried(n), ["Formel", "Tabelle", "Callout"]);
}
