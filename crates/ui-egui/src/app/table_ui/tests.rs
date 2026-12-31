//! Tabellen in der Oberfläche: schreiben, markieren, ziehen, Menü und Register – mit denselben
//! Maus- und Tastenereignissen wie ein Mensch.

use super::super::ribbon;
use super::*;
use egui::{Event, Key, Modifiers, PointerButton};

struct Ui {
    app: Mindfrei,
    ctx: egui::Context,
    time: f64,
    id: NodeId,
    copied: String,
}

impl Ui {
    fn new(cells: Json) -> Ui {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings { auto_update: false, ..Settings::default() });
        let mut m = Map::new("Mitte");
        let id = m.add_child(m.root, "Preise");
        app.s = Session::new(m);
        app.s.execute("node.table", json!({"id": id, "cells": cells})).unwrap();
        app.s.sel = id;
        app.mini_toolbar = false;
        let mut u = Ui { app, ctx, time: 0.0, id, copied: String::new() };
        u.frames(4);
        u
    }

    fn frame(&mut self, mut events: Vec<Event>, modifiers: Modifiers) {
        events.insert(0, Event::ModifiersChanged(modifiers));
        self.time += 0.1;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 950.0))), time: Some(self.time), events, ..Default::default() };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(raw, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
        for c in &out.platform_output.commands {
            if let egui::OutputCommand::CopyText(t) = c {
                self.copied = t.clone();
            }
        }
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(vec![], Modifiers::NONE);
        }
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        let e = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers };
        self.frame(vec![e(true)], modifiers);
        self.frame(vec![e(false)], modifiers);
        self.frames(1);
    }

    fn text(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())], Modifiers::NONE);
        self.frames(1);
    }

    fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.frame(vec![Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }], Modifiers::NONE);
    }

    fn move_to(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)], Modifiers::NONE);
    }

    fn click(&mut self, p: Pos2) {
        // Abstand zum letzten Klick, sonst zählt es als Doppelklick
        self.time += 1.0;
        self.move_to(p);
        self.move_to(p);
        self.button(p, PointerButton::Primary, true);
        self.button(p, PointerButton::Primary, false);
        self.frames(2);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.time += 1.0;
        self.move_to(from);
        self.move_to(from);
        self.button(from, PointerButton::Primary, true);
        for i in 1..=6 {
            self.move_to(from + (to - from) * (i as f32 / 6.0));
        }
        self.button(to, PointerButton::Primary, false);
        self.frames(2);
    }

    fn hit(&self) -> TableHit {
        draw::table_hits().into_iter().find(|h| h.id == self.id).expect("Tabelle gezeichnet")
    }

    /// Mitte einer Zelle auf dem Bildschirm
    fn cell(&self, r: usize, c: usize) -> Pos2 {
        let h = self.hit();
        let (xs, ys) = (&h.grid.xs, &h.grid.ys);
        h.origin + vec2((xs[c] + xs[c + 1]) / 2.0, (ys[r] + ys[r + 1]) / 2.0) * h.z
    }

    /// Rechte Linie der Spalte in der Mitte der Zeile
    fn edge(&self, r: usize, c: usize) -> Pos2 {
        let h = self.hit();
        h.origin + vec2(h.grid.xs[c + 1], (h.grid.ys[r] + h.grid.ys[r + 1]) / 2.0) * h.z
    }

    fn table(&self) -> Table {
        self.app.table_of(self.id).expect("Tabelle")
    }

    fn at(&self) -> ((usize, usize), (usize, usize), bool) {
        let c = self.app.cell_cursor().expect("Einfügemarke in der Tabelle");
        (c.anchor, c.head, c.edit.is_some())
    }
}

fn two() -> Json {
    json!([["Brot", "3"], ["Milch", "2"]])
}

#[test]
fn click_writes_and_tab_adds_a_row() {
    let mut u = Ui::new(two());
    let p = u.cell(0, 0);
    u.click(p);
    assert_eq!(u.at(), ((0, 0), (0, 0), true));
    u.key(Key::End, Modifiers::NONE);
    u.text("e");
    // Tab markiert den Inhalt der nächsten Zelle, Tippen ersetzt ihn
    u.key(Key::Tab, Modifiers::NONE);
    assert_eq!(u.at().1, (0, 1));
    u.text("4");
    u.key(Key::Tab, Modifiers::SHIFT);
    assert_eq!(u.at().1, (0, 0));
    assert_eq!(u.table().cells[0], ["Brote", "4"]);
    // Tab in der letzten Zelle hängt eine Zeile an
    let p = u.cell(1, 1);
    u.click(p);
    u.key(Key::Tab, Modifiers::NONE);
    assert_eq!((u.table().rows(), u.at().1), (3, (2, 0)));
    u.text("Käse");
    // die Eingabetaste macht einen Absatz in der Zelle, Esc verlässt die Tabelle
    u.key(Key::Enter, Modifiers::NONE);
    u.text("alt");
    u.key(Key::Escape, Modifiers::NONE);
    u.frames(2);
    assert_eq!(u.table().cells[2][0], "Käse\nalt");
    u.app.s.execute("edit.undo", json!({})).unwrap();
    assert_ne!(u.table().cells.get(2).map(|r| r[0].as_str()), Some("Käse\nalt"));
}

#[test]
fn drag_marks_cells_and_keys_act_on_them() {
    let mut u = Ui::new(json!([["1", "2", "3"], ["4", "5", "6"], ["7", "8", "9"]]));
    let (a, b) = (u.cell(0, 0), u.cell(1, 1));
    u.drag(a, b);
    let (x, y, editing) = u.at();
    assert_eq!((x, y, editing), ((0, 0), (1, 1), false));
    u.frame(vec![Event::Copy], Modifiers::NONE);
    u.frames(2);
    assert_eq!(u.copied, "1\t2\n4\t5");
    // Kursiv gilt nur den markierten Zellen (die Kopfzeile ist schon fett)
    u.app.run("node.italic");
    let t = u.table();
    let italic = |r, c| t.fmt.look(r, c, 3, 3).italic;
    assert!(italic(0, 0) && italic(1, 1) && !italic(2, 2));
    assert!(!u.app.s.map.nodes[u.id].italic);
    // Entf leert, Rücktaste löscht erst mit ganzen Zeilen
    u.key(Key::Delete, Modifiers::NONE);
    assert_eq!(u.table().cells, [["", "", "3"], ["", "", "6"], ["7", "8", "9"]]);
    // Einfügen ab der ersten markierten Zelle
    u.frame(vec![Event::Paste("a\tb\nc\td".into())], Modifiers::NONE);
    u.frames(2);
    assert_eq!(u.table().cells, [["a", "b", "3"], ["c", "d", "6"], ["7", "8", "9"]]);
    // auch über das Menüband: die Antwort der Zwischenablage kommt ein Bild später
    u.app.run("edit.paste");
    u.frame(vec![Event::Paste("x\ty".into())], Modifiers::NONE);
    u.frames(2);
    assert_eq!(u.table().cells, [["x", "y", "3"], ["c", "d", "6"], ["7", "8", "9"]]);
}

#[test]
fn copied_cells_keep_their_look() {
    let mut u = Ui::new(json!([["1", "2", "3"], ["4", "5", "6"], ["7", "8", "9"]]));
    u.app.exec("table.format", json!({"id": u.id, "row": 1, "col": 0, "italic": true}));
    u.app.exec("table.fill", json!({"id": u.id, "row": 1, "col": 1, "color": "#ffff00"}));
    u.app.select_cells(u.id, (1, 0), (1, 1));
    u.frame(vec![Event::Copy], Modifiers::NONE);
    u.frames(2);
    assert_eq!(u.copied, "4\t5");
    let html = super::super::clipboard_ui::last_html().unwrap();
    assert!(html.contains("font-style:italic") && html.contains("#ffff00") && !html.contains(">6<"), "{html}");
    u.app.select_cells(u.id, (2, 1), (2, 1));
    u.frame(vec![Event::Paste("4\t5\r\n".into())], Modifiers::NONE);
    u.frames(2);
    let t = u.table();
    assert_eq!(t.cells[2], ["7", "4", "5"]);
    assert!(t.fmt.look(2, 1, 3, 3).italic && t.fmt.fill(2, 2) == Some("#ffff00"));

    // aus einem anderen Programm; „Nur Text“ lässt das Format der Zellen am Ziel
    super::super::clipboard_ui::set_html(Some("<table><tr><td style=\"text-decoration:underline\">x</td><td>y</td></tr></table>"));
    u.app.select_cells(u.id, (0, 0), (0, 0));
    u.frame(vec![Event::Paste("x\ty".into())], Modifiers::NONE);
    u.frames(2);
    assert!(u.table().fmt.look(0, 0, 3, 3).underline);
    u.app.select_cells(u.id, (1, 0), (1, 0));
    u.app.paste_cells("x\ty", true);
    let look = u.table().fmt.look(1, 0, 3, 3);
    assert!(look.italic && !look.underline);
    super::super::clipboard_ui::set_html(None);
}

#[test]
fn dragging_a_line_sets_the_width_in_one_step() {
    let mut u = Ui::new(json!([["Vollkornbrot", "Preis in Euro"], ["Milch", "2"]]));
    let before = drawn(&u);
    let steps = u.app.s.undo.len();
    let e = u.edge(0, 0);
    u.drag(e, e + vec2(30.0, 0.0));
    let after = drawn(&u);
    assert!(after.0[0] > before.0[0] + 20.0, "{before:?} → {after:?}");
    // die innere Linie verschiebt sich zwischen den Nachbarn, die Tabelle bleibt gleich breit
    let sum = |v: &[f32]| v.iter().sum::<f32>();
    assert!((sum(&after.0) - sum(&before.0)).abs() < 1.0);
    assert_eq!(u.app.s.undo.len(), steps + 1);
}

fn drawn(u: &Ui) -> (Vec<f32>, Vec<f32>) {
    super::menu::drawn_sizes(u.id).unwrap()
}

#[test]
fn commands_insert_delete_merge_and_split() {
    let mut u = Ui::new(two());
    u.app.enter_cell(u.id, (0, 0), Caret::End);
    u.app.run("table.rowBelow");
    // die neue Zeile ist markiert; für eine einzelne Spalte erst wieder in eine Zelle
    u.app.enter_cell(u.id, (0, 0), Caret::End);
    u.app.run("table.colRight");
    assert_eq!((u.table().rows(), u.table().cols()), (3, 3));
    u.app.select_cells(u.id, (0, 0), (0, 1));
    u.app.run("table.mergeCells");
    assert_eq!(u.table().fmt.span(0, 0), Some((1, 2)));
    u.app.run("table.splitDialog");
    assert!(matches!(u.app.tbl.dlg, Some(TableDlg::Split { several: false, .. })));
    u.app.tbl.dlg = None;
    u.app.select_cells(u.id, (1, 0), (1, 0));
    u.app.run("table.deleteRows");
    assert_eq!(u.table().rows(), 2);
    u.frames(2);
    u.app.run("table.distributeCols");
    let w = drawn_after(&mut u).0;
    assert!(w.iter().all(|x| (x - w[0]).abs() < 1.0), "{w:?}");
    u.app.run("table.deleteTable");
    assert!(u.app.table_of(u.id).is_none() && u.app.cell_cursor().is_none());
}

fn drawn_after(u: &mut Ui) -> (Vec<f32>, Vec<f32>) {
    u.frames(2);
    drawn(u)
}

#[test]
fn grid_menu_previews_and_inserts() {
    let mut u = Ui::new(two());
    u.app.run("table.deleteTable");
    u.app.tbl.preview = Some((3, 4));
    let steps = u.app.s.undo.len();
    u.frames(1);
    // die Vorschau ist gezeichnet, gehört aber nicht zur Map
    assert_eq!(draw::table_hits().len(), 1);
    assert!(u.app.table_of(u.id).is_none() && u.app.s.undo.len() == steps);
    u.app.tbl.preview = None;
    u.app.insert_table(json!({"rows": 3, "cols": 4}));
    assert_eq!((u.table().rows(), u.table().cols()), (3, 4));
    assert_eq!(u.at().1, (0, 0));
    assert_eq!(u.app.s.undo.len(), steps + 1);
    u.frames(2);
    // nach dem Einfügen direkt schreiben
    u.text("Los");
    u.app.flush_cell();
    assert_eq!(u.table().cells[0][0], "Los");
    // ein zweites Mal: neuer Unterpunkt statt Überschreiben
    let new = u.app.quick_table("calendar").unwrap_or_else(|| panic!("{}", u.app.status));
    assert_ne!(new, u.id);
}

#[test]
fn context_tabs_follow_the_table() {
    let mut u = Ui::new(two());
    assert!(u.app.table_tabs_shown());
    for tab in [ribbon::TD_TAB, ribbon::TL_TAB] {
        u.app.ribbon_tab = tab;
        u.frames(3);
        assert_eq!(u.app.ribbon_tab, tab);
    }
    let root = u.app.s.map.root;
    u.app.exec("select", json!({"id": root}));
    u.app.s.sel = root;
    u.frames(2);
    assert!(!u.app.table_tabs_shown());
    assert_ne!(u.app.ribbon_tab, ribbon::TL_TAB);
}

#[test]
fn right_click_opens_the_menu_and_keeps_the_marks() {
    let mut u = Ui::new(two());
    let (a, b) = (u.cell(0, 0), u.cell(1, 0));
    u.drag(a, b);
    u.time += 1.0;
    u.move_to(b);
    u.button(b, PointerButton::Secondary, true);
    u.button(b, PointerButton::Secondary, false);
    u.frames(3);
    assert_eq!((u.at().0, u.at().1), ((0, 0), (1, 0)));
    assert!(egui::Popup::is_any_open(&u.ctx));
}

#[test]
fn pen_draws_a_table_and_splits_cells() {
    let mut u = Ui::new(two());
    let n = u.app.s.map.nodes.len();
    u.app.run("table.draw");
    let c = u.app.canvas_rect.unwrap();
    let p = c.left_bottom() + vec2(60.0, -200.0);
    u.drag(p, p + vec2(180.0, 90.0));
    assert_eq!(u.app.s.map.nodes.len(), n + 1);
    assert!(u.app.s.map.nodes[n].table.is_some());
    // quer durch eine Zelle: die Zelle wird geteilt
    let h = u.hit();
    let r = Rect::from_min_size(h.origin, vec2(h.grid.xs[1], h.grid.ys[1]) * h.z);
    u.drag(pos2(r.left() + 1.0, r.center().y), pos2(r.right() - 1.0, r.center().y));
    assert_eq!(u.table().rows(), 3);
    assert_eq!(u.app.tbl.tool, DrawTool::Pen);
    u.key(Key::Escape, Modifiers::NONE);
    assert!(u.app.tbl.tool == DrawTool::Off);
}

#[test]
fn font_window_formats_the_marked_cells() {
    let mut u = Ui::new(json!([["a", "b"], ["c", "d"]]));
    u.app.select_cells(u.id, (1, 0), (1, 0));
    let undo = u.app.s.undo.len();
    u.app.apply_font_to_cells("Schriftart", vec![("node.font", json!({"family": "Lato", "size": 200.0, "italic": true}))]);
    let t = u.table();
    let (on, off) = (t.fmt.look(1, 0, 2, 2), t.fmt.look(1, 1, 2, 2));
    assert!(on.italic && on.size == Some(200.0) && !off.italic);
    assert_eq!(u.app.s.map.nodes[u.id].font.as_deref(), Some("Lato"));
    assert_eq!(u.app.s.undo.len(), undo + 1);
    // „Absatz“ führt in einer Tabelle zu ihren Eigenschaften
    u.app.run("dialog.paragraph");
    assert!(u.app.details.is_none() && u.app.tbl.dlg.is_some());
}

#[test]
fn cells_from_the_clipboard_keep_their_quotes() {
    let cells = |t: &str| super::cells::split_cells(t);
    assert_eq!(cells("\"Zoll\tB\nC\tD\n"), [["\"Zoll", "B"], ["C", "D"]], "ein einzelnes Zeichen am Anfang ist Text");
    assert_eq!(cells("\"zwei\r\nZeilen\"\t\"er sagte \"\"ja\"\"\""), [["zwei\nZeilen", "er sagte \"ja\""]]);
    assert_eq!(cells("5\"\t\"A\" und B\t"), [["5\"", "\"A\" und B", ""]]);
    assert_eq!(cells("a\n\nb"), [["a"], [""], ["b"]]);
}

/// Umschalt+Alt+Pfeil schiebt wie in Word die Zeile; was gerade geschrieben ist, geht mit.
#[test]
fn rows_move_by_key() {
    let mut u = Ui::new(json!([["a", "1"], ["b", "2"], ["c", "3"]]));
    let p = u.cell(0, 0);
    u.click(p);
    u.key(Key::End, Modifiers::NONE);
    u.text("x");
    u.key(Key::ArrowDown, crate::app::shortcuts::word::OUTLINE);
    assert_eq!((u.table().cells[1][0].as_str(), u.at()), ("ax", ((1, 0), (1, 0), true)));
    u.text("y");
    u.app.leave_table();
    assert_eq!(u.table().cells.iter().map(|r| r[0].clone()).collect::<Vec<_>>(), ["b", "axy", "c"]);
}

/// F4 wiederholt die Formatierung an der Zelle, in der man jetzt steht; Umschalt+F3 wechselt die Schreibweise.
#[test]
fn repeat_and_case_work_in_cells() {
    let mut u = Ui::new(two());
    let (a, b) = (u.cell(0, 0), u.cell(1, 1));
    u.click(a);
    u.key(Key::B, Modifiers::COMMAND);
    let bold = |u: &Ui, r, c| u.table().fmt.look(r, c, 2, 2).bold;
    let was = bold(&u, 1, 1);
    u.click(b);
    u.key(Key::F4, Modifiers::NONE);
    assert_eq!(bold(&u, 1, 1), bold(&u, 0, 0));
    assert!(was != bold(&u, 1, 1) || was == bold(&u, 0, 0));
    u.click(a);
    u.key(Key::F3, Modifiers::SHIFT);
    assert_ne!(u.table().cells[0][0], "Brot");
}

/// ⌘K und der Kommentar gelten auch, während man in einer Zelle schreibt.
#[test]
fn link_key_works_in_a_cell() {
    let mut u = Ui::new(two());
    let a = u.cell(0, 0);
    u.click(a);
    u.key(Key::K, Modifiers::COMMAND);
    u.frames(3);
    let focus = u.ctx.memory(|m| m.focused());
    assert!(focus.is_some_and(|f| f != super::cells::cell_field()), "die Marke steht im Feld für den Link");
}

/// Umschalt+F10 öffnet das Menü der Tabelle, beim Schreiben und mit markierten Zellen.
#[test]
fn the_menu_opens_by_key_in_a_cell() {
    let mut u = Ui::new(two());
    let a = u.cell(0, 0);
    for marked in [false, true] {
        u.click(a);
        if marked {
            u.app.run("table.selectRow");
            u.frames(2);
        }
        u.key(Key::F10, Modifiers::SHIFT);
        assert!(egui::Popup::is_any_open(&u.ctx), "markiert: {marked}");
        u.key(Key::Escape, Modifiers::NONE);
        u.frames(3);
        assert!(!egui::Popup::is_any_open(&u.ctx));
    }
}

/// Rechtsklick auf ein falsch geschriebenes Wort in einer Zelle zeigt Vorschläge wie im Text daneben.
#[test]
fn a_wrong_word_in_a_cell_gets_suggestions() {
    mindfrei_core::spell::preload("xc", "SET UTF-8\nTRY aeiouHmnrstu\n", "3\nBrot\nMilch\nHaus\n");
    let mut u = Ui::new(json!([["Hauz", "3"], ["Milch", "2"]]));
    (u.app.spell_lang, u.app.spell_check) = (Some("xc".into()), true);
    let a = u.cell(0, 0);
    u.click(a);
    u.key(Key::End, Modifiers::NONE);
    u.key(Key::F10, Modifiers::SHIFT);
    let word = u.app.tbl.menu_word.clone().expect("Vorschläge");
    assert_eq!((word.1.as_str(), word.2.first().map(String::as_str)), ("Hauz", Some("Haus")));
    // der erste Eintrag ist der Vorschlag
    u.key(Key::ArrowDown, Modifiers::NONE);
    u.key(Key::Enter, Modifiers::NONE);
    u.text("!");
    u.app.leave_table();
    assert_eq!(u.table().cells[0][0], "Haus!");
}

/// Wie in Word: Umschalt+Alt+Ende markiert bis zum Ende der Zeile, Umschalt+Bild ab bis zum Ende der Spalte.
#[test]
fn rows_and_columns_are_marked_by_key() {
    let mut u = Ui::new(json!([["a", "b", "c"], ["d", "e", "f"], ["g", "h", "i"]]));
    let a = u.cell(0, 1);
    u.click(a);
    u.key(Key::End, Modifiers::ALT | Modifiers::SHIFT);
    assert_eq!(u.app.cell_range().map(|r| r.1), Some((0, 1, 0, 2)));
    u.key(Key::PageDown, Modifiers::SHIFT);
    assert_eq!(u.app.cell_range().map(|r| r.1), Some((0, 1, 2, 2)));
    u.key(Key::Home, Modifiers::ALT | Modifiers::SHIFT);
    assert_eq!(u.app.cell_range().map(|r| r.1), Some((0, 0, 2, 1)));
}

/// Verschieden formatierte Zellen: Der Schalter ist erst an, wenn alle fett sind, wie in Word.
#[test]
fn marked_cells_answer_together() {
    let mut u = Ui::new(two());
    u.drag(u.cell(0, 0), u.cell(0, 0) + vec2(1.0, 0.0));
    u.click(u.cell(0, 0));
    u.app.run("node.italic");
    u.app.exec_sel("node.font", json!({"size": 20}));
    u.drag(u.cell(0, 0), u.cell(0, 1));
    assert!(!u.app.is_on("node.italic") && u.app.shown_size().is_nan());
    assert_eq!(u.app.mixed_cells(), ["size", "italic"]);
    u.app.run("node.italic");
    assert!(u.app.is_on("node.italic"), "erst alle an");
    u.app.run("node.italic");
    assert!(!u.app.cell_look().unwrap().italic, "dann alle aus");
}

/// Wie in Word: Derselbe Eintrag im Menü „Rahmen“ setzt die Linie und nimmt sie wieder weg.
#[test]
fn the_same_border_twice_takes_it_away() {
    let mut u = Ui::new(two());
    let (a, b) = (u.cell(0, 0), u.cell(1, 1));
    u.drag(a, b);
    assert!(u.app.border_on("all") && !u.app.border_on("none"), "das Gitter der Map ist zu sehen");
    u.app.run("table.border.bottom");
    let lines = |u: &Ui| u.table().fmt.lines_h.values().map(|l| (l.kind, l.width)).collect::<Vec<_>>();
    assert_eq!(lines(&u), [(LineKind::Solid, 0.5); 2]);
    // ein anderer Stift ersetzt die Linie, statt sie zu entfernen
    u.app.tbl.line.width = 3.0;
    u.app.run("table.border.bottom");
    assert_eq!(lines(&u), [(LineKind::Solid, 3.0); 2]);
    assert!(u.app.is_on("table.border.bottom"));
    let steps = u.app.s.undo.len();
    u.app.run("table.border.bottom");
    assert_eq!(lines(&u), [(LineKind::None, 3.0); 2]);
    assert!(!u.app.is_on("table.border.bottom") && !u.app.border_on("outside") && u.app.border_on("top"));
    assert_eq!(u.app.s.undo.len(), steps + 1);
    u.app.run("table.border.none");
    assert!(u.app.border_on("none") && !u.app.border_on("insideH"));
}

/// Ein richtig geschriebenes Wort in einer Zelle bekommt im Rechtsklickmenü seine Synonyme.
#[test]
fn a_right_word_in_a_cell_offers_synonyms() {
    let mut u = Ui::new(two());
    let a = u.cell(0, 0);
    u.click(a);
    u.key(Key::F10, Modifiers::SHIFT);
    assert_eq!(u.app.tbl.menu_near.as_ref().map(|n| n.word.as_str()), Some("Brot"));
    u.key(Key::Escape, Modifiers::NONE);
    u.app.run("table.selectRow");
    u.frames(2);
    u.key(Key::F10, Modifiers::SHIFT);
    assert!(u.app.tbl.menu_near.is_none(), "markierte Zellen haben keine Schreibmarke");
}

/// Rechtsklick auf einen anderen Punkt mitten in einer Zelle: Der Zellentext bleibt, das Menü gilt
/// dem angeklickten Punkt.
#[test]
fn a_right_click_on_another_topic_leaves_the_cell() {
    let mut u = Ui::new(two());
    let cell = u.cell(0, 0);
    u.click(cell);
    u.text("neu");
    let root = u.app.s.map.root;
    let r = u.app.last_layout.as_ref().unwrap().get(root).unwrap().rect.center();
    let spot = u.app.canvas_rect.unwrap().center() + u.app.pan + vec2(r.0, r.1) * u.app.zoom;
    u.move_to(spot);
    u.button(spot, PointerButton::Secondary, true);
    u.button(spot, PointerButton::Secondary, false);
    u.frames(4);
    assert!(u.app.cell_cursor().is_none() && u.app.s.sel == root && egui::Popup::is_any_open(&u.ctx));
    assert!(serde_json::to_string(&u.app.s.map.nodes[u.id].table).unwrap_or_default().contains("neu"));
}
