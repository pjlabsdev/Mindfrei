//! Angefangene Eingaben gehen beim Seitenwechsel, beim Kopieren einer Seite und beim Schließen
//! nicht verloren.

use super::headless::app;
use super::*;

/// Zwei Seiten („Quelle“ und die gezeigte „Ziel“), auf „Ziel“ wird gerade eine Karte und ein
/// Feld des Schriftkopfs bearbeitet.
fn editing_second_page() -> Mindfrei {
    let mut a = app(Map::new("Quelle"));
    a.run_page("page.add", json!({"title": "Ziel"}));
    a.run("paper.tb.compact");
    a.start_tb_edit(1);
    a.tb_edit.as_mut().unwrap().value = "Autor".into();
    a.board.edit = Some((a.s.map.root, "Entwurf".into(), false));
    a.board.new_col = Some("Spalte".into());
    a
}

fn assert_kept(a: &Mindfrei) {
    assert_eq!(a.s.map.title_of_page(), "Ziel");
    let root = &a.s.map.nodes[a.s.map.root];
    assert_eq!(root.text, "Entwurf");
    assert!(root.children.iter().any(|&c| a.s.map.nodes[c].text == "Spalte"));
    assert_eq!(a.page_setup().title_block.fields[1].1, "Autor");
}

#[test]
fn switching_pages_keeps_unfinished_input_on_its_page() {
    let mut a = editing_second_page();
    a.run("page.prev");
    assert_eq!(a.s.map.nodes[a.s.map.root].text, "Quelle");
    a.run("page.next");
    assert_kept(&a);
}

#[test]
fn copying_another_page_is_one_step_and_keeps_unfinished_input() {
    let mut a = editing_second_page();
    a.run_page("page.add", json!({"copy": true, "source": 0, "title": "Kopie"}));
    assert_eq!(a.s.map.title_of_page(), "Kopie");
    assert_eq!(a.s.map.nodes[a.s.map.root].text, "Quelle");
    a.undo();
    assert_kept(&a);
}

#[test]
fn changed_title_block_fields_are_not_dropped_on_close() {
    let mut a = app(Map::new("Plan"));
    a.run("paper.tb.compact");
    a.s.dirty = false;
    a.open_fields_dialog();
    assert!(a.commit_document_edits(), "nichts geändert: nichts zu verlieren");
    let Some(sheet_ui::SheetDlg::Fields(f)) = &mut a.sheet_dlg else { panic!("Fenster fehlt") };
    f.set_value(0, "Neuer Titel");
    a.request(Pending::Close);
    assert!(!a.allow_close && a.sheet_dlg.is_some());
}
