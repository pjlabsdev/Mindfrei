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

const SMALL: Vec2 = vec2(1280.0, 720.0);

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
fn frame_from_the_paper_tab() {
    let mut p = probe(vec2(1440.0, 900.0), Some(welcome::welcome_map()));
    p.app.run("view.pageTools");
    press(&mut p, "Rahmen");
    press(&mut p, "Normrahmen (ISO 5457)");
    let ps = p.app.page_setup();
    assert!(ps.canvas && ps.fit_one && ps.frame.kind == crate::page::FrameKind::Norm);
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
