//! Rahmen und Schriftkopf wie mit der Maus einfügen und nachsehen, ob sie zu sehen sind.

use super::super::buttons::Probe;
use super::*;

fn probe(size: Vec2, map: Option<Map>) -> Probe {
    let mut p = Probe::new(1);
    p.size = size;
    if let Some(m) = map {
        p.app.s = Session::new(m);
    }
    p.app.fit_next = true;
    p.frames(vec![], 3);
    p
}

/// Klickt auf die Beschriftung `text`.
fn press(p: &mut Probe, text: &str) {
    let (_, texts) = p.frames(vec![], 2);
    let at = texts.iter().find(|(_, t)| t == text).unwrap_or_else(|| panic!("„{text}“ fehlt")).0.center();
    p.click(at);
    p.frames(vec![], 3);
}

/// Alle Felder des Schriftkopfs liegen im Bild.
fn title_visible(p: &Probe) -> bool {
    let area = p.app.canvas_rect.unwrap();
    !p.app.tb_cells.is_empty() && p.app.tb_cells.iter().all(|(r, _)| area.contains_rect(*r))
}

/// Breite des Standardfensters: das Register Einfügen passt gerade ganz hinein
const SMALL: Vec2 = vec2(1360.0, 720.0);

#[test]
fn title_block_comes_back_after_unlimited_paper() {
    let mut p = probe(SMALL, None);
    press(&mut p, "kopf");
    assert!(title_visible(&p));
    p.app.run("paper.none");
    p.app.close_title_block();
    p.app.ribbon_tab = 1;
    p.frames(vec![], 3);
    assert!(p.app.tb_cells.is_empty());
    press(&mut p, "kopf");
    assert!(p.app.page_setup().canvas && title_visible(&p), "Schriftkopf wieder da");
}

#[test]
fn big_map_gets_one_sheet_in_view() {
    let mut p = probe(SMALL, Some(welcome::welcome_map()));
    let steps = p.app.s.undo.len();
    press(&mut p, "kopf");
    assert!(p.app.page_setup().fit_one && title_visible(&p), "Zoom {}", p.app.zoom);
    assert_eq!(p.app.tb_cells.len(), p.app.page_setup().title_block.fields.len(), "ein Schriftkopf, nicht einer je Kachel");
    assert_eq!(p.app.s.undo.len(), steps + 1);
    p.app.run("edit.undo");
    assert!(!p.app.page_setup().canvas);
}

#[test]
fn frame_on_a_big_map_with_the_paper_tab_open() {
    let mut p = probe(vec2(1440.0, 900.0), Some(welcome::welcome_map()));
    p.app.run("view.pageTools");
    p.app.ribbon_tab = 1;
    press(&mut p, "Rahmen");
    press(&mut p, "Normrahmen (ISO 5457)");
    let ps = p.app.page_setup();
    assert!(ps.canvas && ps.fit_one && ps.frame.kind == crate::page::FrameKind::Norm);
}

/// Neue Map ohne Papierformat: Rahmen und Schriftkopf direkt aus dem Register Einfügen, in beiden
/// Reihenfolgen und auch im schmalen Fenster, wo die Gruppe nur noch eine Schaltfläche ist.
#[test]
fn frame_and_title_block_without_choosing_paper() {
    let narrow = vec2(760.0, 720.0);
    for (size, frame_first) in [(SMALL, true), (SMALL, false), (narrow, true), (narrow, false)] {
        let mut p = probe(size, None);
        assert!(!p.app.page_setup().canvas && !p.app.page_tools);
        for frame in [frame_first, !frame_first] {
            p.app.ribbon_tab = 1;
            if size == narrow {
                p.frames(vec![], 3);
                p.press("Kopf- und");
            }
            if frame {
                press(&mut p, "Rahmen");
                press(&mut p, "Normrahmen (ISO 5457)");
            } else {
                press(&mut p, "kopf");
                // das Register Schriftkopf öffnet sich, die Gruppe ist zu
                p.frames(vec![], 2);
            }
            assert!(p.app.page_setup().canvas, "Blatt kommt von selbst dazu");
            assert!(!egui::Popup::is_any_open(&p.ctx), "kein Menü bleibt offen");
        }
        let ps = p.app.page_setup();
        assert!(ps.frame.kind == crate::page::FrameKind::Norm && title_visible(&p), "{size:?}");
    }
}

#[test]
fn chosen_paper_keeps_its_scale() {
    let mut p = probe(SMALL, Some(welcome::welcome_map()));
    p.app.run("paper.A4");
    p.frames(vec![], 3);
    p.app.zoom = 2.0;
    press(&mut p, "kopf");
    assert!(!p.app.page_setup().fit_one && title_visible(&p), "Zoom {}", p.app.zoom);
}

#[test]
fn button_brings_a_title_block_back_into_view() {
    let mut p = probe(SMALL, None);
    press(&mut p, "kopf");
    p.app.close_title_block();
    p.app.ribbon_tab = 1;
    p.app.pan = vec2(5000.0, 5000.0);
    p.frames(vec![], 2);
    assert!(!title_visible(&p));
    press(&mut p, "kopf");
    assert!(title_visible(&p));
}

#[test]
fn focus_ends_and_other_views_explain() {
    let mut p = probe(SMALL, None);
    p.app.s.sel = 1;
    p.app.view_root = Some(1);
    press(&mut p, "kopf");
    assert!(p.app.view_root.is_none() && title_visible(&p));
    let mut p = probe(SMALL, None);
    p.app.view = View::Gantt;
    // die Ansicht holt ihr eigenes Register nach vorn, zurück zu Einfügen
    p.frames(vec![], 2);
    p.app.ribbon_tab = 1;
    press(&mut p, "kopf");
    assert!(p.app.page_setup().title_block.visible() && p.app.view == View::Gantt);
    assert!(p.app.status.starts_with("Eingefügt"), "{}", p.app.status);
}

#[test]
fn templates_fit_one_sheet_too() {
    let mut p = probe(SMALL, Some(welcome::welcome_map()));
    p.app.exec_sheet("sheet.apply", json!({"id": "iso7200"})).unwrap();
    p.frames(vec![], 3);
    assert!(p.app.page_setup().fit_one && title_visible(&p));
}

/// Schmales Fenster: Menüs mit Eingabefeldern bleiben in einer aufgeklappten Gruppe offen, Esc schließt alles.
#[test]
fn menus_in_a_folded_group_stay_open_while_typing() {
    let mut p = probe(vec2(760.0, 720.0), None);
    p.frames(vec![], 3);
    p.press("Kopf- und");
    press(&mut p, "Kopfzeile");
    press(&mut p, "Links");
    let shows = |p: &mut Probe, t: &str| p.frames(vec![], 2).1.iter().any(|(_, x)| x == t);
    assert!(shows(&mut p, "Keine Kopfzeile") && shows(&mut p, "Seitenzahl"));
    p.frames(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }], 3);
    assert_eq!((shows(&mut p, "Keine Kopfzeile"), shows(&mut p, "Seitenzahl")), (false, false));
}

/// Ein Platzhalter landet im zuletzt gewählten Feld, ohne Auswahl in der ersten Zeile: Dort steht die Schreibmarke.
#[test]
fn placeholder_goes_to_the_last_field() {
    let mut p = probe(SMALL, None);
    press(&mut p, "Kopfzeile");
    press(&mut p, "{seite}");
    assert_eq!(p.app.page_setup().header, ["{seite}", "", ""]);
    // das leere Feld „Mitte“ zeigt {datum} als Beispiel
    press(&mut p, "{datum}");
    press(&mut p, "{titel}");
    press(&mut p, "{datei}");
    assert_eq!(p.app.page_setup().header, ["{seite}", "{titel}{datei}", ""]);
}
