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

/// Im Bereich „Datei“ reicht die Farbe der Seitenspalte vom oberen bis zum unteren Rand, daneben
/// liegt nur die Seite. In der Titelleiste liegt nichts Unsichtbares zum Anklicken, und die Hilfe ist zu sehen.
#[test]
fn file_area_column_runs_from_top_to_bottom() {
    for dark in [false, true] {
        let mut p = buttons::Probe::new(0);
        p.app.ui_mode = if dark { UiMode::Dark } else { UiMode::Light };
        p.size = vec2(1000.0, 700.0);
        p.app.backstage = Some(backstage::Page::Home);
        p.still();
        p.frames(vec![], 20);
        let k = Tok::palette(dark);
        let img = shots::paint(&p.ctx, std::mem::take(&mut p.shapes), &p.textures, p.size);
        let rgb = |c: Color32| [c.r(), c.g(), c.b()];
        for y in [0, TITLE_BAR_H as u32 - 1, TITLE_BAR_H as u32, 350, 699] {
            for x in [2, backstage::NAV_W as u32 - 2] {
                assert_eq!(img.get_pixel(x, y).0, rgb(k.window), "Spalte bei {x}, {y}, dunkel: {dark}");
            }
            assert_eq!(img.get_pixel(backstage::NAV_W as u32 + 2, y).0, rgb(k.card), "Seite bei {y}, dunkel: {dark}");
        }
        // übrig sind nur die Ziehfläche des Fensters und die Fensterknöpfe (eigene Ebene)
        let hidden: Vec<Rect> = p.targets().iter().filter(|t| t.rect.bottom() <= TITLE_BAR_H && t.rect.width() < p.size.x && t.layer.order == egui::Order::Background).map(|t| t.rect).collect();
        assert!(hidden.is_empty(), "unsichtbar in der Titelleiste: {hidden:?}");
    }
    // die Hilfe (F1) liegt neben der Seite und wird nicht übermalt
    let mut p = buttons::Probe::new(0);
    p.size = vec2(1400.0, 700.0);
    p.app.backstage = Some(backstage::Page::Home);
    p.app.manual.open = true;
    p.still();
    p.frames(vec![], 20);
    let img = shots::paint(&p.ctx, std::mem::take(&mut p.shapes), &p.textures, p.size);
    let card = Tok::palette(p.app.ui_dark()).card;
    let ink = (1010..1390).flat_map(|x| (50..690).map(move |y| (x, y))).filter(|&(x, y)| img.get_pixel(x, y).0 != [card.r(), card.g(), card.b()]).count();
    assert!(ink > 2000, "Hilfe im Bereich „Datei“ nicht zu sehen: {ink}");
}
