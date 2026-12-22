use super::*;

#[test]
fn knopf_anordnung_lesen() {
    let l = ControlLayout::parse("'appmenu:minimize,maximize,close'\n").unwrap();
    assert!(l.left.is_empty());
    assert_eq!(l.right, vec![Control::Minimize, Control::Maximize, Control::Close]);
    let l = ControlLayout::parse("'close,minimize,maximize:'").unwrap();
    assert_eq!(l.left, vec![Control::Close, Control::Minimize, Control::Maximize]);
    assert!(l.right.is_empty());
    let l = ControlLayout::parse("close:maximize").unwrap();
    assert_eq!((l.left.len(), l.right.len()), (1, 1));
    assert!(ControlLayout::parse("ohne doppelpunkt").is_none());
    assert!(ControlLayout::parse("appmenu:").is_none());
}

#[test]
fn knoepfe_ueberlagern_nie_die_eigenen() {
    let right = ControlLayout::right_default();
    let left = ControlLayout::parse("close,minimize,maximize:").unwrap();
    // Windows/Linux rechts: rechts Platz für drei Knöpfe
    let i = insets_for(false, true, &right, false);
    assert!(i.right >= 3.0 * CONTROL_W && i.left < CONTROL_W);
    // Linux mit Knöpfen links (wie macOS): links Platz, rechts nur Rand
    let i = insets_for(false, true, &left, false);
    assert!(i.left >= 3.0 * CONTROL_W && i.right < CONTROL_W);
    // macOS: Ampel links
    let i = insets_for(true, false, &right, false);
    assert!(i.left >= MAC_LIGHTS_END && i.right < CONTROL_W);
    // Vollbild: keine Knöpfe, kein Platz nötig
    let i = insets_for(true, false, &right, true);
    assert_eq!(i.left, EDGE_PAD);
}

#[test]
fn schmale_fenster_verdichten_statt_zu_ueberlappen() {
    let ins = Insets { left: MAC_CONTENT_LEFT, right: 3.0 * CONTROL_W + EDGE_PAD };
    let (full, short, sw) = (360.0, 270.0, 100.0);
    assert_eq!(density_for(1400.0, ins, full, short, sw), Density::Full);
    let mut last = Density::Full;
    for w in (200..1400).rev().step_by(10) {
        let d = density_for(w as f32, ins, full, short, sw);
        assert!(d >= last, "Stufe darf beim Schmälerwerden nur dichter werden");
        last = d;
        // die Symbolleiste passt neben die rechte Seite, der Rest liegt hinter »
        let left = left_space(w as f32, ins, d, sw);
        assert!(left == 0.0 || ins.left + left + right_width(d, sw) + ins.right <= w as f32);
    }
    assert_eq!(last, Density::Minimal);
}
