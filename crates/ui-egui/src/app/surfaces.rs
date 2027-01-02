//! Klickt alles an, was außerhalb des Menübands liegt (Seitenleiste, Dateibereich, Fenster,
//! Rechtsklickmenüs, Gliederung, Gantt, Kanban, Präsentation), und prüft nach jedem Klick:
//! er wirkt, die Änderung lässt sich rückgängig machen, und die Datei behält sie.
//! `cargo test --release -p mindfrei-ui-egui every_surface -- --ignored --nocapture`

use super::buttons::{Probe, Target};
use super::*;

pub(super) type Setup = fn(&mut Probe);

/// Formatbereich für zwei Punkte, deren Farben, Linien, Effekte und Größen sich unterscheiden.
fn differs(p: &mut Probe, page: inspector::Page) {
    let ids = [p.app.s.sel, p.app.s.map.root];
    for (id, color, n) in [(ids[0], "#2f6db5", 2), (ids[1], "#c8453b", 5)] {
        for (cmd, params) in [
            ("node.fill", json!({"id": id, "color": color, "gradient": "vertical", "transparency": n * 10})),
            ("node.border", json!({"id": id, "color": color, "width": n})),
            ("node.shadow", json!({"id": id, "shadow": true, "color": color, "distance": n, "blur": 8})),
            ("node.glow", json!({"id": id, "color": color, "size": n * 5})),
            ("node.size", json!({"id": id, "width": n * 60, "padding": n * 4})),
        ] {
            p.app.exec(cmd, params);
        }
    }
    p.app.multi.insert(ids[1]);
    format_pane(p, page);
}

/// Fenster für zwei Punkte, die sich in allem unterscheiden.
fn different(p: &mut Probe, id: &str) {
    let other = p.app.s.map.root;
    p.app.multi.insert(other);
    for (cmd, params) in [("node.font", json!({"id": other, "size": 40, "family": "Lato", "italic": true, "underline": true, "strike": true, "align": "right", "color": "#c42b1c"})), ("node.lineSpacing", json!({"id": other, "value": 2.0})), ("node.size", json!({"id": other, "width": 200.0, "height": 60.0, "padding": 12.0}))] {
        p.app.exec(cmd, params);
    }
    cmd(p, id);
}

fn cmd(p: &mut Probe, id: &str) {
    p.app.run(id);
    p.frames(vec![], 3);
}

fn panel(p: &mut Probe) {
    p.size = vec2(1800.0, 2600.0);
    p.app.show_panel = true;
    p.app.pane_page = inspector::Page::Content;
    p.frames(vec![], 4);
}

fn format_pane(p: &mut Probe, page: inspector::Page) {
    p.app.open_format_pane(page);
    p.frames(vec![], 4);
}

fn page(p: &mut Probe, page: backstage::Page) {
    p.size = vec2(1800.0, 1800.0);
    p.app.backstage = Some(page);
    p.frames(vec![], 4);
}

fn options(p: &mut Probe, cat: usize) {
    p.app.opt_cat = backstage::OptCat::ALL[cat];
    page(p, backstage::Page::Options);
}

fn export(p: &mut Probe, cat: backstage::ExportCat, view: crate::export::View) {
    p.app.export_cat = cat;
    p.app.export_choice.view = Some(view);
    page(p, backstage::Page::Export);
}

/// Menü im Register Schriftkopf öffnen.
fn title_menu(p: &mut Probe, text: &str) {
    sheet(p);
    p.app.open_title_block(None);
    let (_, texts) = p.frames(vec![], 6);
    let text = crate::i18n::tr(text);
    if let Some((r, _)) = texts.iter().find(|(r, t)| t == text && r.top() < 200.0) {
        p.click(r.center());
    }
    p.frames(vec![], 4);
}

/// Protokoll des Entwicklermodus mit einigen Handlungen darin.
fn log(p: &mut Probe) {
    p.app.beh.dev.on = true;
    p.frames(vec![], 2);
    for t in ["Duplizieren", "Fett", "Ansicht", "Gantt", "Mindmap", "Start"] {
        let (_, texts) = p.frames(vec![], 3);
        if let Some((r, _)) = texts.iter().find(|(r, s)| s.replace("-\n", "") == t && r.top() < 200.0) {
            p.click(r.center());
            p.frames(vec![], 6);
        }
    }
    p.app.exec("node.edit", json!({"id": 999, "newText": "x"}));
    cmd(p, "dev.log");
}

/// Rechtsklick auf den Text `t` (leer: freie Stelle der Arbeitsfläche).
pub(super) fn right_click(p: &mut Probe, t: &str) {
    // ein Punkt der Map oder eine Beschriftung, die es in jeder Sprache gibt
    let said = crate::i18n::tr_dyn(t);
    let (_, texts) = p.frames(vec![], 3);
    let at = if t.is_empty() { p.app.canvas_rect.unwrap().left_top() + vec2(30.0, 30.0) } else { texts.iter().rev().find(|(_, s)| s == t || *s == said).unwrap_or_else(|| panic!("kein Text {t}")).0.center() };
    p.frame(vec![egui::Event::PointerMoved(at)]);
    for pressed in [true, false] {
        p.frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Default::default() }]);
    }
    p.frames(vec![], 4);
}

fn fill(p: &mut Probe, tab: usize) {
    p.app.run("dialog.fillEffects");
    if let Some(details::Details::Fill(t, ..)) = &mut p.app.details {
        *t = details::FillTab::ALL[tab].0;
    }
    p.frames(vec![], 3);
}

fn view(p: &mut Probe, v: View) {
    p.app.view = v;
    p.app.canvas_rect = None;
    p.frames(vec![], 5);
}

fn sheet(p: &mut Probe) {
    p.app.exec("sheet.apply", json!({"id": "iso7200"}));
}

fn table(p: &mut Probe) {
    p.app.s.execute("node.table", json!({"id": 3, "cells": [["a", "1"], ["b", "2"], ["c", "3"]]})).unwrap();
    p.app.select_cells(3, (1, 0), (1, 1));
}

fn table_dlg(p: &mut Probe, i: usize) {
    table(p);
    p.app.tbl.dlg = Some(table_ui::TableDlg::samples().swap_remove(i));
    p.frames(vec![], 4);
}

pub(super) const SURFACES: &[(&str, Setup)] = &[
    ("Seitenleiste Punkt", panel),
    ("Seitenleiste Zentrum", |p| {
        p.app.s.sel = 0;
        panel(p)
    }),
    ("Seitenleiste Aufgabe", |p| {
        p.app.s.sel = 5;
        panel(p)
    }),
    ("Seitenleiste voll", |p| {
        let n = &mut p.app.s.map.nodes[3];
        n.image = Some(headless::sample_picture().into());
        n.note = "Notiz".into();
        n.link = Some("https://example.com".into());
        n.boundary = Some("#d8e7f8".into());
        n.summary = Some("Zusammen".into());
        n.icons.push("full-1".into());
        p.app.s.execute("node.comment", json!({"id": 3, "text": "eins"})).unwrap();
        p.app.s.execute("node.tags", json!({"id": 3, "tags": ["rot", "blau"]})).unwrap();
        panel(p)
    }),
    ("Seitenleiste mehrere", |p| {
        p.app.multi = [3, 4].into_iter().collect();
        panel(p)
    }),
    ("Seitenleiste Beziehung", |p| {
        p.app.pick_arrow(0);
        panel(p)
    }),
    ("Seitenleiste ohne Auswahl", |p| {
        p.app.deselect();
        panel(p)
    }),
    ("Hinweis", |p| {
        p.app.deselect();
        p.app.run("node.bold");
        p.frames(vec![], 4);
    }),
    ("Seitenleiste Schriftkopf", |p| {
        sheet(p);
        p.app.open_title_block(None);
        p.app.tb_sel = Some(1);
        panel(p)
    }),
    ("Menü Vorlagen des Schriftkopfs", |p| title_menu(p, "Alle Vorlagen")),
    ("Menü Größe des Schriftkopfs", |p| title_menu(p, "Größe")),
    ("Datei Start", |p| page(p, backstage::Page::Home)),
    ("Datei Start mit Tabulator", |p| {
        page(p, backstage::Page::Home);
        for _ in 0..4 {
            p.frames(vec![egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }], 2);
        }
    }),
    ("Datei Neu", |p| page(p, backstage::Page::New)),
    ("Datei Öffnen", |p| page(p, backstage::Page::Open)),
    ("Datei Öffnen mit Liste", |p| {
        for f in recent_examples() {
            p.app.remember(std::path::Path::new(&f));
        }
        page(p, backstage::Page::Open)
    }),
    ("Datei Öffnen, nichts gefunden", |p| {
        p.app.remember(std::path::Path::new("/x/Plan.mm"));
        page(p, backstage::Page::Open);
        p.app.recent_find = "xyz".into();
        p.frames(vec![], 3);
    }),
    ("Rechtsklick geöffnete Datei", |p| {
        for f in recent_examples() {
            p.app.remember(std::path::Path::new(&f));
        }
        page(p, backstage::Page::Open);
        right_click(p, "Urlaub.mm");
    }),
    ("Datei Favoriten", |p| {
        for (i, f) in ["Urlaub.mm", "Projekt/Plan.mm", "Büro/Plan.mm"].into_iter().enumerate() {
            p.app.remember(&std::env::temp_dir().join(f));
            if i < 2 {
                let path = p.app.recent[0].clone();
                p.app.toggle_favorite(&path);
            }
        }
        p.app.show_favorites = true;
        page(p, backstage::Page::Open)
    }),
    ("Datei Informationen", |p| page(p, backstage::Page::Info)),
    ("Datei Speichern unter", |p| page(p, backstage::Page::SaveAs)),
    ("Datei Drucken", |p| page(p, backstage::Page::Print)),
    ("Datei Drucken mit Drucker", |p| {
        p.app.printing = print_ui::PrintUi::sample();
        page(p, backstage::Page::Print)
    }),
    ("Datei Informationen mit Datei", |p| {
        let _ = p.app.s.save_over(std::env::temp_dir().join("Mindfrei Beispiel.mm"));
        page(p, backstage::Page::Info)
    }),
    ("Datei Drucken Blätter", |p| {
        let ps = crate::page::PageSetup { scale_pct: 400.0, canvas: true, ..Default::default() };
        p.app.s.map.style.page = Some(ps.encode());
        // die Arbeitsfläche hält beim ersten Zeigen fest, wo das Blatt liegt
        p.frames(vec![], 3);
        page(p, backstage::Page::Print)
    }),
    ("Export PDF Map", |p| export(p, backstage::ExportCat::Pdf, crate::export::View::Map)),
    ("Export PDF Gantt", |p| export(p, backstage::ExportCat::Pdf, crate::export::View::Gantt)),
    ("Export Bild", |p| export(p, backstage::ExportCat::Image, crate::export::View::Kanban)),
    ("Export PDF Gantt mit Schriftkopf", |p| {
        sheet(p);
        // die Arbeitsfläche hält beim ersten Zeigen fest, wo das Blatt liegt
        p.frames(vec![], 3);
        export(p, backstage::ExportCat::Pdf, crate::export::View::Gantt)
    }),
    ("Export Bild als Blatt", |p| {
        sheet(p);
        p.frames(vec![], 3);
        p.app.export_choice.on_sheet = true;
        export(p, backstage::ExportCat::Image, crate::export::View::Gantt)
    }),
    ("Export Dateityp", |p| export(p, backstage::ExportCat::FileType, crate::export::View::Map)),
    ("Export Dateityp gewählt", |p| {
        p.app.export_folded = true;
        export(p, backstage::ExportCat::FileType, crate::export::View::Map)
    }),
    ("Einstellungen 0", |p| options(p, 0)),
    ("Einstellungen 1", |p| options(p, 1)),
    ("Einstellungen 2", |p| options(p, 2)),
    ("Einstellungen 3", |p| options(p, 3)),
    ("Einstellungen 4", |p| options(p, 4)),
    ("Einstellungen 5", |p| options(p, 5)),
    ("Einstellungen 6", |p| options(p, 6)),
    ("Einstellungen 7", |p| options(p, 7)),
    ("Einstellungen 8", |p| options(p, 8)),
    ("Einstellungen 9", |p| options(p, 9)),
    ("Einstellungen 10", |p| options(p, 10)),
    ("Einstellungen 11", |p| options(p, 11)),
    ("Einstellungen 12", |p| options(p, 12)),
    ("Einstellungen Suche", |p| {
        options(p, 0);
        p.ctx.memory_mut(|m| m.request_focus(egui::Id::unique("pj_opt_find_field")));
        p.frames(vec![], 2);
        p.frames(vec![egui::Event::Text("an".into())], 4);
    }),
    ("Einstellungen Entwickler an", |p| {
        p.app.beh.dev.on = true;
        options(p, 12)
    }),
    ("Protokoll", log),
    ("Rechtsklick Punkt", |p| right_click(p, "A1")),
    ("Rechtsklick Aufgabe", |p| right_click(p, "B1")),
    ("Rechtsklick beim Schreiben", |p| {
        p.app.start_edit(p.app.s.sel, false, None);
        right_click(p, "A1")
    }),
    ("Rechtsklick Zentrum", |p| right_click(p, "Mitte")),
    ("Rechtsklick Fläche", |p| right_click(p, "")),
    ("Rechtsklick Menüband", |p| right_click(p, "Suchen")),
    ("Rechtsklick Seite", |p| {
        p.app.s.execute("page.add", json!({"title": "Zwei"})).unwrap();
        right_click(p, "Zwei")
    }),
    ("Rechtsklick Karte", |p| {
        view(p, View::Kanban);
        right_click(p, "B1")
    }),
    ("Rechtsklick Tabelle", |p| {
        table(p);
        right_click(p, "b")
    }),
    ("Gliederung", |p| view(p, View::Outline)),
    ("Gantt", |p| view(p, View::Gantt)),
    ("Kanban", |p| view(p, View::Kanban)),
    ("Brainstorming", |p| view(p, View::Brainstorm)),
    ("Folienleiste", |p| {
        p.app.s.execute("slide.auto", json!({})).ok();
        p.app.slides.open = true;
        p.frames(vec![], 4);
    }),
    ("Rechtsklick Folie", |p| {
        p.app.s.execute("slide.auto", json!({})).ok();
        p.app.slides.open = true;
        p.frames(vec![], 4);
        right_click(p, "2");
    }),
    ("Präsentation", |p| {
        cmd(p, "view.present");
        p.app.canvas_rect = None;
    }),
    ("Schriftart", |p| cmd(p, "dialog.font")),
    ("Absatz", |p| cmd(p, "dialog.paragraph")),
    ("Schriftart, gewellt und erweitert", |p| {
        p.app.exec("node.font", json!({"id": 3, "underline": "wavy", "letterSpacing": 2.5, "size": 24}));
        cmd(p, "dialog.font")
    }),
    ("Schriftart, Kapitälchen und doppelt durchgestrichen", |p| {
        p.app.exec("node.font", json!({"id": 3, "caps": "small", "strike": "double", "size": 24}));
        cmd(p, "dialog.font")
    }),
    ("Schriftart, verschiedene Punkte", |p| different(p, "dialog.font")),
    ("Absatz, verschiedene Punkte", |p| different(p, "dialog.paragraph")),
    ("Formatbereich Füllung, verschiedene Punkte", |p| differs(p, inspector::Page::Fill)),
    ("Formatbereich Effekte, verschiedene Punkte", |p| differs(p, inspector::Page::Effects)),
    ("Formatbereich Größe, verschiedene Punkte", |p| differs(p, inspector::Page::Size)),
    ("Formatbereich Füllung und Linie", |p| format_pane(p, inspector::Page::Fill)),
    ("Formatbereich Verlauf", |p| {
        let id = p.app.s.sel;
        p.app.exec("node.fill", json!({"id": id, "gradient": "vertical"}));
        p.app.exec("node.border", json!({"id": id, "color": "#1e6fd9"}));
        format_pane(p, inspector::Page::Fill);
    }),
    ("Formatbereich Effekte", |p| {
        let id = p.app.s.sel;
        p.app.exec("node.shadow", json!({"id": id, "shadow": true}));
        p.app.exec("node.glow", json!({"id": id, "size": 10}));
        format_pane(p, inspector::Page::Effects);
    }),
    ("Formatbereich Größe", |p| format_pane(p, inspector::Page::Size)),
    ("Formatbereich Bild", |p| {
        let id = p.app.s.sel;
        p.app.exec("node.clipart", json!({"id": id, "name": "star"}));
        format_pane(p, inspector::Page::Picture);
    }),
    ("Formatbereich Schrift", |p| format_pane(p, inspector::Page::Font)),
    ("Formatbereich Textfeld", |p| format_pane(p, inspector::Page::TextBox)),
    ("Form und Linie", |p| cmd(p, "dialog.mapLook")),
    ("Fülleffekte Graduell", |p| fill(p, 0)),
    ("Fülleffekte Struktur", |p| fill(p, 1)),
    ("Fülleffekte Muster", |p| fill(p, 2)),
    ("Fülleffekte Bild", |p| fill(p, 3)),
    ("Fülleffekte Handgezeichnet", |p| fill(p, 4)),
    ("Wasserzeichen", |p| {
        p.app.exec("style.set", json!({"watermark": "Entwurf"}));
        cmd(p, "dialog.watermark")
    }),
    ("Zoom", |p| cmd(p, "dialog.zoom")),
    ("Zeitachse der Gantt-Ansicht", |p| cmd(p, "dialog.gantt")),
    ("Balken der Gantt-Ansicht", |p| cmd(p, "dialog.ganttBars")),
    ("Weitere Befehle", |p| cmd(p, "quick.customize")),
    ("Alle Designs", |p| {
        p.app.ribbon_tab = 2;
        for (name, design) in [("Atlas", "Höhenlinien"), ("Nova", "Sternbild")] {
            p.app.exec("style.design", json!({"name": design}));
            p.app.exec("style.save", json!({"name": name, "overwrite": true}));
        }
        p.press(crate::i18n::tr("Alle Designs"));
    }),
    ("Designgruppen", |p| {
        p.app.ribbon_tab = 2;
        p.press(crate::i18n::tr("Alle Designs"));
        p.press(crate::i18n::tr("Gruppen wählen"));
    }),
    ("Farben", |p| {
        p.app.open_colors(colors_ui::ColorTarget::Sel("node.fill", "color"), Some("#336699"));
        p.frames(vec![], 4);
    }),
    ("Tastenkürzel", |p| {
        p.app.show_help = true;
        p.frames(vec![], 4);
    }),
    ("Über", |p| {
        p.app.show_about = true;
        p.frames(vec![], 4);
    }),
    ("Neue Version", |p| {
        p.app.offer_update(updates::tests::NOTES);
        p.frames(vec![], 4);
    }),
    ("Neue Version ohne Paket", |p| {
        p.app.announce_update();
        p.frames(vec![], 4);
    }),
    ("Datei nicht gefunden", |p| {
        let path = "/x/Plan.mm".to_string();
        p.app.recent = vec![path.clone()];
        p.app.missing = Some(path);
        p.frames(vec![], 4);
    }),
    ("Liste leeren", |p| {
        p.app.recent = vec!["/x/Plan.mm".to_string()];
        p.app.ask_clear_recent();
        p.frames(vec![], 4);
    }),
    ("Hilfe", |p| cmd(p, "help.manual")),
    ("Hilfe Artikel", |p| {
        cmd(p, "help.manual");
        p.app.manual.go("bearbeiten", None);
        p.frames(vec![], 4);
    }),
    ("Befehlssuche", |p| {
        p.app.palette = Some(String::new());
        p.frames(vec![], 4);
    }),
    ("Suchen und Ersetzen", |p| {
        p.app.replace = Some(("A".into(), "X".into()));
        p.frames(vec![], 4);
    }),
    ("Formel", |p| {
        p.app.formula_edit = Some((3, "x^2".into()));
        p.frames(vec![], 4);
    }),
    ("Normblätter", |p| {
        sheet(p);
        p.app.open_sheet_manager(Some("iso7200".into()));
        p.frames(vec![], 4);
    }),
    ("Felder des Schriftkopfs", |p| {
        sheet(p);
        p.app.open_fields_dialog();
        p.frames(vec![], 4);
    }),
    ("Normblatt speichern", |p| {
        sheet(p);
        p.app.open_sheet_save();
        p.frames(vec![], 4);
    }),
    ("Tabelle einfügen", |p| table_dlg(p, 0)),
    ("Zellen einfügen", |p| table_dlg(p, 1)),
    ("Zellen löschen", |p| table_dlg(p, 2)),
    ("Zellen teilen", |p| table_dlg(p, 3)),
    ("Tabelle sortieren", |p| table_dlg(p, 4)),
    ("Tabellenformel", |p| table_dlg(p, 5)),
    ("Tabelle in Text", |p| table_dlg(p, 6)),
    ("Text in Tabelle", |p| table_dlg(p, 7)),
    ("Tabelleneigenschaften", |p| {
        table(p);
        p.app.open_table_props(0);
        p.frames(vec![], 4);
    }),
    ("Tabelleneigenschaften, verschiedene Zellen", |p| {
        table(p);
        let id = p.app.s.sel;
        p.app.exec("table.height", json!({"id": id, "row": 0, "height": 60.0}));
        p.app.exec("table.format", json!({"id": id, "row": 0, "col": 0, "rows": 1, "cols": 1, "valign": "top"}));
        p.app.select_cells(id, (0, 0), (1, 1));
        p.app.open_table_props(1);
        p.frames(vec![], 4);
    }),
    ("Stapelexport", |p| cmd(p, "file.exportBatch")),
    ("Mehrere Themen", |p| cmd(p, "edit.addMultiple")),
    ("Inhalte einfügen", |p| cmd(p, "edit.pasteSpecial")),
    ("Tag-Verwaltung", |p| cmd(p, "tags.manage")),
    ("Wörter zählen", |p| cmd(p, "words.count")),
    ("Kommentarleiste", |p| {
        p.app.s.execute("node.comment", json!({"id": 3, "text": "eins"})).unwrap();
        cmd(p, "view.comments")
    }),
    ("Kommentarthreads", |p| {
        threads(p);
        p.app.review.comment = Some((3, 0));
        cmd(p, "view.comments")
    }),
    ("Kommentare am Punkt", |p| {
        threads(p);
        p.app.show_panel = false;
        p.app.comment_mark(3);
        p.frames(vec![], 10);
    }),
    ("Neuer Kommentar", |p| cmd(p, "node.commentEdit")),
    ("Kommentar-Entwurf", |p| {
        cmd(p, "node.commentEdit");
        p.frames(vec![egui::Event::Text("Preis klären".into())], 4);
    }),
    ("Überarbeitungsbereich", |p| {
        tracked(p);
        cmd(p, "view.changes")
    }),
    ("Änderungen in der Gliederung", |p| {
        tracked(p);
        cmd(p, "view.outline")
    }),
    ("Trefferleiste", |p| {
        p.app.search = "A".into();
        p.app.run_search();
        p.frames(vec![], 4);
    }),
    ("Treffer auf allen Seiten", |p| {
        two_pages(p);
        p.app.search = "A".into();
        p.app.run_search();
        p.frames(vec![], 4);
    }),
    ("Suchen und Ersetzen auf allen Seiten", |p| {
        two_pages(p);
        cmd(p, "find.replace")
    }),
    ("Wörter zählen auf allen Seiten", |p| {
        two_pages(p);
        cmd(p, "words.count")
    }),
    ("Rechtschreibung auf allen Seiten", |p| {
        two_pages(p);
        p.app.spell_lang = Some("xy".into());
        mindfrei_core::spell::preload("xy", "SET UTF-8\n", "2\nMitte\nAst\n");
        cmd(p, "spell.dialog")
    }),
    ("Makros verwalten", |p| {
        p.app.exec("macro.record", json!({}));
        p.app.exec("node.addChild", json!({"text": "Neu"}));
        p.app.exec("macro.stop", json!({"name": "Fett"}));
        cmd(p, "macro.manage")
    }),
    ("Makro speichern", |p| {
        cmd(p, "macro.record");
        p.app.exec("node.addChild", json!({"text": "Neu"}));
        cmd(p, "macro.record")
    }),
    ("Makro-Aufnahme", |p| {
        cmd(p, "macro.record");
        p.app.exec("node.addChild", json!({"text": "Neu"}));
        p.frames(vec![], 3);
    }),
    ("Rechtschreibung", |p| cmd(p, "spell.dialog")),
    ("Rechtschreibung mit Fehler", |p| {
        mindfrei_core::spell::preload("xy", "SET UTF-8\nTRY aeiouHmnrstu\n", "5\nMitte\nAst\nHaus\nHase\nHaut\n");
        p.app.spell_lang = Some("xy".into());
        p.app.exec("node.edit", serde_json::json!({"id": p.app.s.sel, "newText": "Ast Hauz Ast"}));
        cmd(p, "spell.dialog");
    }),
    ("Synonyme", |p| cmd(p, "review.synonyms")),
    ("Synonyme mit Treffern", |p| {
        p.app.synonyms_sample();
        p.frames(vec![], 3);
    }),
    ("Barrierefreiheit", |p| {
        p.app.exec("node.set", json!({"id": 1, "background": "#ffffff"}));
        p.app.exec("node.font", json!({"id": 1, "color": "#eeeeee"}));
        p.app.exec("node.font", json!({"id": 3, "scale": 0.5}));
        cmd(p, "review.access");
    }),
    ("Vergleich", |p| {
        p.app.compare_sample();
        p.frames(vec![], 3);
    }),
    ("Änderungen anderer", |p| {
        p.app.others_sample();
        p.frames(vec![], 3);
    }),
    ("Persönliche Angaben", |p| {
        p.app.exec("node.comment", json!({"id": 1, "text": "Stimmt das?", "author": "Kim Berger"}));
        p.app.exec("node.set", json!({"id": 3, "note": "Nur für uns", "link": "file:///home/kim/Plan.pdf"}));
        cmd(p, "file.inspect");
    }),
    ("Kennwort", |p| cmd(p, "file.protect")),
    ("Filter", |p| {
        p.app.exec("filter.set", json!({"text": "a", "tags": ["Fehlt"]}));
        cmd(p, "view.filter");
    }),
    ("Regeln", |p| {
        p.app.exec("rules.set", json!({"rules": [{"when": {"text": "a"}, "look": {"fill": "#ffdddd"}}, {"when": {"text": "b"}, "look": {"bold": true}}]}));
        cmd(p, "view.rules");
    }),
    ("Doppelte Punkte", |p| {
        p.app.exec("node.addChild", json!({"id": 1, "text": "Zweimal"}));
        p.app.exec("node.addChild", json!({"id": 3, "text": "Zweimal"}));
        cmd(p, "review.duplicates");
    }),
    ("Verweise hierher", |p| {
        p.app.exec("arrow.add", json!({"from": 3, "to": 1}));
        p.app.s.sel = 1;
        cmd(p, "review.backlinks");
    }),
    ("Quellen", |p| {
        p.app.exec("source.add", json!({"title": "Ordnung im Kopf", "authors": ["Berger, Kim"], "year": "2020"}));
        p.app.exec("node.cite", json!({"id": 1, "key": "berger2020"}));
        p.app.s.sel = 1;
        cmd(p, "view.sources");
    }),
    ("Neue Quelle", |p| cmd(p, "source.add")),
    ("Zahlen hochrechnen", |p| cmd(p, "dialog.sums")),
    ("Wert eintragen", |p| cmd(p, "node.valueEdit")),
    ("Reihe fortsetzen", |p| {
        p.app.exec("node.addChild", json!({"id": 1, "text": "Woche 1"}));
        cmd(p, "edit.series");
    }),
    ("Ansicht speichern", |p| cmd(p, "view.save")),
    ("Dokumenteigenschaften", |p| cmd(p, "file.properties")),
    ("Kennwort zum Ändern", |p| cmd(p, "file.protectChanges")),
    ("Als Vorlage speichern", |p| cmd(p, "template.save")),
    ("Design löschen", |p| p.app.ask_to_drop_design("Unser Stil")),
    ("Bild zuschneiden", |p| {
        p.app.s.map.nodes[3].image = Some(headless::sample_picture().into());
        cmd(p, "image.cropEdit")
    }),
    ("Rückfrage Speichern", |p| {
        p.app.s.dirty = true;
        p.app.request(Pending::Close);
        p.frames(vec![], 4);
    }),
    ("Seite umbenennen", |p| {
        // der bisherige Name: Ein Klick daneben übernimmt ihn, auch auf einem grauen Knopf
        p.app.page_rename = Some((0, p.app.s.map.title_of_page().to_string()));
        p.frames(vec![], 4);
    }),
    ("Kleine Formatleiste", |p| {
        p.app.mini_toolbar = true;
        p.frames(vec![], 4);
    }),
    ("Formatleiste als Kreis", |p| {
        p.app.mini_toolbar = true;
        p.app.beh.mini.folded = true;
        p.frames(vec![], 4);
    }),
];

fn xml(p: &Probe) -> String {
    // welche Seite offen ist, gehört nicht zum Inhalt: die Datei immer von der ersten Seite aus
    let mut m = p.app.s.map.clone();
    let _ = m.switch_page(0);
    crate::mm::write(&m)
}

/// Dateien für die Liste der zuletzt geöffneten: drei Vorlagen, eine gibt es nicht mehr.
pub(super) fn recent_examples() -> Vec<String> {
    static FILES: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        let dir = std::env::temp_dir().join(format!("mindfrei-liste-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("Büro"));
        let made = [(1, "Urlaub.mm"), (3, "Plan.mm"), (4, "Büro/Plan.mm")].map(|(i, name)| {
            let to = dir.join(name);
            engine::Session::new(crate::templates::template(i)).save_to(to.clone()).expect("Beispiel speichern");
            to
        });
        made.into_iter().chain([dir.join("Weg.mm")]).map(|p| p.display().to_string()).collect()
    });
    FILES.clone()
}

pub(super) fn start(setup: Setup) -> Probe {
    let mut p = Probe::new(0);
    setup(&mut p);
    // ein Schritt vorweg: so ist ein neues Dokument (Verlauf leer) erkennbar
    p.app.s.checkpoint("Anfang");
    p.app.s.dirty = false;
    p.frames(vec![], 2);
    p
}

/// Ein offener Thread mit Antwort und ein aufgelöster an Punkt 3, einer an Punkt 4.
fn threads(p: &mut Probe) {
    let at = |d: &str| format!("2026-01-0{d}");
    for v in [
        json!({"id": 3, "text": "Ist der Preis schon mit dem Einkauf abgestimmt?", "author": "Kim Berger", "date": at("5 09:12")}),
        json!({"id": 3, "text": "Ja, seit gestern.", "author": "Alex", "date": at("6 14:30"), "replyTo": 0}),
        json!({"id": 3, "text": "Logo austauschen", "author": "Sam Lind", "date": at("7 08:00")}),
        json!({"id": 4, "text": "Bitte noch einen Termin nennen", "author": "Alex", "date": at("8 11:45")}),
    ] {
        p.app.s.execute("node.comment", v).unwrap();
    }
    p.app.s.execute("node.commentResolve", json!({"id": 3, "index": 2})).unwrap();
    p.app.s.sel = 3;
}

/// Von jeder Art eine nachverfolgte Änderung, von zwei Personen.
/// Eine zweite Seite hinter der ersten; offen bleibt die erste.
fn two_pages(p: &mut Probe) {
    p.app.exec("page.add", json!({"title": "Anhang"}));
    p.app.exec("node.addChild", json!({"id": 0, "text": "Ablauf"}));
    p.app.exec("page.switch", json!({"index": 0}));
}

fn tracked(p: &mut Probe) {
    p.app.s.execute("track.set", json!({"on": true})).unwrap();
    p.app.author = "Kim Berger".into();
    p.app.track_tick();
    let main = p.app.s.map.nodes[p.app.s.map.root].children.clone();
    let text = p.app.s.map.nodes[main[0]].text.clone();
    for (id, v) in [
        ("node.edit", json!({"id": main[0], "newText": format!("{text} und mehr")})),
        ("node.addChild", json!({"id": main[0], "text": "Neuer Punkt"})),
        ("node.font", json!({"id": main[1], "bold": true})),
        ("node.set", json!({"id": main[1], "note": "Bitte prüfen"})),
    ] {
        p.app.s.execute(id, v).unwrap();
    }
    p.app.author = "Alex".into();
    p.app.track_tick();
    let last = main[main.len() - 1];
    p.app.s.execute("node.delete", json!({"id": last})).unwrap();
    p.app.s.sel = main[0];
}

/// Stimmen Verlauf und Datei nach einer Handlung? `before`: Map und Schritte davor.
fn check(p: &mut Probe, before: &(String, usize)) -> Vec<String> {
    let mut bad = Vec::new();
    let now = xml(p);
    let steps = p.app.s.undo.len();
    // andere Datei geöffnet oder Verlauf zurückgesetzt: nichts zu vergleichen
    if steps < before.1 {
        return bad;
    }
    match crate::mm::parse(&now) {
        Ok(m) => {
            let again = crate::mm::write(&m);
            if again != now {
                let d = now.lines().zip(again.lines()).find(|(a, b)| a != b);
                bad.push(format!("Datei verliert etwas: {d:?}"));
            }
        }
        Err(e) => bad.push(format!("Datei nicht lesbar: {e}")),
    }
    if now == before.0 {
        if steps > before.1 {
            bad.push(format!("leerer Schritt „{}“", p.app.s.undo.last().unwrap().0));
        }
        return bad;
    }
    if steps == before.1 {
        // Nachverfolgen ein- und ausschalten ist wie in Word kein Schritt
        let plain = |x: &str| x.replace(&format!(" {}=\"true\"", mindfrei_core::track::P_TRACK), "");
        if p.app.edit.is_none() && p.app.board.edit.is_none() && plain(&now) != plain(&before.0) {
            bad.push("Änderung ohne Rückgängig-Schritt".into());
        }
        return bad;
    }
    p.app.edit = None;
    for _ in before.1..steps {
        p.app.s.execute("edit.undo", json!({})).ok();
    }
    if xml(p) != before.0 {
        let a = xml(p);
        let d = a.lines().zip(before.0.lines()).find(|(a, b)| a != b);
        bad.push(format!("Rückgängig führt nicht zurück: {d:?}"));
    }
    bad
}

struct Outcome {
    name: String,
    changed: bool,
    bad: Vec<String>,
    popups: Vec<Target>,
}

fn try_path(setup: Setup, path: &[Pos2]) -> Outcome {
    let mut o = Outcome { name: String::new(), changed: true, bad: Vec::new(), popups: Vec::new() };
    let mut p = start(setup);
    for (depth, &at) in path.iter().enumerate() {
        let base = p.still();
        let (_, texts) = p.frames(vec![], 1);
        let ts = p.all_targets();
        let Some(t) = buttons::topmost(&ts, at) else {
            o.name.push_str(" (übersprungen)");
            return o;
        };
        let n = p.name_of(&t, &texts);
        o.name = if o.name.is_empty() { n } else { format!("{} › {n}", o.name) };
        let before = (xml(&p), p.app.s.undo.len());
        let status = p.app.status.clone();
        p.app.notice = None;
        let layers: std::collections::HashSet<egui::LayerId> = ts.iter().map(|t| t.layer).collect();
        p.outside.clear();
        native::take_requests();
        let last = depth + 1 == path.len();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            p.click(at);
            p.frames(vec![], 3);
            let asked = !native::take_requests().is_empty();
            let changed = asked || p.app.s.undo.len() != before.1 || p.app.status != status || !p.outside.is_empty() || xml(&p) != before.0 || p.still() != base;
            if !last {
                return (changed, vec![], vec![]);
            }
            p.still();
            p.frames(vec![], 1);
            let popups: Vec<Target> = p.all_targets().into_iter().filter(|t| !layers.contains(&t.layer)).collect();
            let mut bad = Vec::new();
            if t.grey && !p.said_why() {
                bad.push("grau ohne Grund".into());
            }
            if t.grey && xml(&p) != before.0 {
                bad.push("ausgegraut, ändert aber etwas".into());
            }
            // Textfeld: etwas eintippen und das Feld verlassen
            if p.ctx.egui_wants_keyboard_input() && p.app.edit.is_none() {
                p.frames(vec![egui::Event::Text("12".into())], 3);
                let key = |pressed| egui::Event::Key { key: Key::Tab, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
                p.frames(vec![key(true)], 2);
                p.frames(vec![key(false)], 3);
                bad.extend(check(&mut p, &before).into_iter().map(|b| format!("nach Eingabe: {b}")));
            } else {
                bad.extend(check(&mut p, &before));
            }
            (changed, popups, bad)
        }));
        match r {
            Ok((changed, popups, bad)) => {
                o.changed = changed;
                o.popups = popups;
                o.bad = bad;
            }
            Err(_) => {
                o.bad = vec!["ABSTURZ".into()];
                return o;
            }
        }
    }
    o
}

fn key(t: &Target) -> (i32, i32, i32) {
    (t.rect.min.x as i32, t.rect.min.y as i32, t.rect.max.x as i32)
}

#[test]
#[ignore = "lang: klickt jede Schaltfläche außerhalb des Menübands einzeln"]
fn every_surface_does_something() {
    let only = std::env::var("SURFACE").unwrap_or_default();
    let base: std::collections::HashSet<(i32, i32, i32)> = {
        let mut p = Probe::new(0);
        p.still();
        p.frames(vec![], 1);
        p.targets().iter().map(key).collect()
    };
    let (next, log) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(Vec::new()));
    let list: Vec<_> = SURFACES.iter().filter(|(n, _)| only.is_empty() || only.split(',').any(|o| n.contains(o))).collect();
    // lange Flächen zuerst sind nicht nötig: die Einträge sind klein genug
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()).min(4) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((name, setup)) = list.get(i) else { break };
                let t0 = std::time::Instant::now();
                let Ok((targets, files)) = std::panic::catch_unwind(|| {
                    let mut p = start(*setup);
                    p.still();
                    p.frames(vec![], 1);
                    // im Bereich „Datei“ wirkt die Titelleiste anders als über der Arbeitsfläche
                    (p.all_targets(), p.app.backstage.is_some())
                }) else {
                    log.lock().unwrap().push(format!("AUFBAU {name}"));
                    continue;
                };
                let targets: Vec<Target> = targets.into_iter().filter(|t| files || !base.contains(&key(t))).collect();
                let mut clicks = 0;
                let mut note = |o: &Outcome| {
                    clicks += 1;
                    let mut l = log.lock().unwrap();
                    if !o.changed {
                        l.push(format!("OHNE WIRKUNG {name}: {}", o.name));
                    }
                    l.extend(o.bad.iter().map(|b| format!("FEHLER {name}: {} – {b}", o.name)));
                };
                for t in &targets {
                    let at = t.rect.center();
                    let o = try_path(*setup, &[at]);
                    note(&o);
                    if o.popups.len() < 60 {
                        for q in &o.popups {
                            note(&try_path(*setup, &[at, q.rect.center()]));
                        }
                    }
                }
                eprintln!("{name}: {} Ziele, {clicks} Klicks, {:.0} s", targets.len(), t0.elapsed().as_secs_f32());
            });
        }
    });
    let mut l = log.into_inner().unwrap();
    l.sort();
    for x in &l {
        eprintln!("{x}");
    }
    assert!(!l.iter().any(|x| x.starts_with("FEHLER")), "siehe oben");
}
