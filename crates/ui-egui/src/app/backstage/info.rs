//! Seite Datei › Informationen nach dem Aufbau von Word: oben Name und Ort der Datei, links die
//! Aufgaben, rechts die Eigenschaften.

use super::*;
use crate::i18n::tr;

/// Zustand der Datei; ohne Datei ist auch eine unveränderte Map nirgends gespeichert.
fn save_state(has_file: bool, dirty: bool) -> &'static str {
    match (has_file, dirty) {
        (_, true) => "ungespeicherte Änderungen",
        (true, false) => "gespeichert",
        (false, false) => "keine Änderungen",
    }
}

/// „812 Byte“, „24 KB“, „1,3 MB“ in der Schreibweise der Sprache.
pub(super) fn size_text(bytes: u64) -> String {
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} Byte")
    } else if b < 1024.0 * 1024.0 {
        format!("{} KB", crate::i18n::number((b / 1024.0).round(), 0))
    } else {
        format!("{} MB", crate::i18n::number(b / 1024.0 / 1024.0, 1))
    }
}

/// Zeitpunkt für Menschen: „heute 14:05“, „26.12.2026 13:39“.
pub(in crate::app) fn when(t: std::io::Result<std::time::SystemTime>) -> Option<String> {
    let secs = t.ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some(crate::app::recent::opened_at(i64::try_from(secs).ok()?, chrono::Local::now().naive_local()))
}

fn group(ui: &mut Ui, k: &Tok, title: &str, rows: &[(&str, String)]) {
    section(ui, k, title);
    // lange Titel und Stichwörter brechen um
    let room = (ui.available_width() - 130.0).max(120.0);
    egui::Grid::new(("pj_info", title)).num_columns(2).spacing(vec2(20.0, 8.0)).min_col_width(110.0).show(ui, |ui| {
        for (a, b) in rows {
            let name = RichText::new(crate::i18n::trc("Info", a)).color(k.dim);
            let value = RichText::new(b).color(k.text);
            if ui.painter().layout_no_wrap(b.clone(), egui::TextStyle::Body.resolve(ui.style()), k.text).size().x <= room {
                ui.label(name);
                ui.label(value);
            } else {
                // oben bündig mit der ersten Zeile
                ui.vertical(|ui| ui.label(name));
                ui.vertical(|ui| {
                    ui.set_max_width(room);
                    ui.add(egui::Label::new(value).wrap());
                });
            }
            ui.end_row();
        }
    });
    ui.add_space(18.0);
}

pub(super) fn info(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, out: &mut Out) {
    // Name, Ort und was man mit der Datei selbst tun kann
    ui.label(RichText::new(app.title_text()).size(18.0).color(k.text));
    ui.add_space(4.0);
    match app.s.path.as_ref().map(|p| p.display().to_string()) {
        Some(path) => {
            ui.add(egui::Label::new(RichText::new(path).color(k.dim)).wrap());
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr("Dateispeicherort öffnen")).clicked() {
                    app.run("file.reveal");
                }
                if ui.button(tr("Pfad kopieren")).clicked() {
                    app.run("file.copyPath");
                }
            });
        }
        None => {
            ui.label(RichText::new(tr("noch nicht gespeichert")).color(k.dim));
            ui.add_space(8.0);
            if ui.button(tr("Speichern unter …")).clicked() {
                out.page = Some(Page::SaveAs);
            }
        }
    }
    ui.add_space(20.0);
    if ui.available_width() < 660.0 {
        // schmales Fenster: untereinander
        ui.spacing_mut().item_spacing.y = 8.0;
        tasks(app, ui, k);
        ui.add_space(18.0);
        properties(app, ui, k);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 330.0).clamp(300.0, 520.0));
            ui.spacing_mut().item_spacing.y = 8.0;
            tasks(app, ui, k);
        });
        ui.add_space(36.0);
        ui.vertical(|ui| properties(app, ui, k));
    });
}

fn tasks(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let (title, desc) = if app.s.password.is_some() {
        ("Kennwort ändern oder aufheben …", "Die Datei wird beim Speichern mit dem Kennwort verschlüsselt")
    } else {
        ("Mit Kennwort schützen …", "Die Datei beim Speichern verschlüsseln – öffnen nur mit Kennwort")
    };
    if tile_row(ui, k, Icon::Protect, title, desc).clicked() {
        app.password_dlg = Some(crate::app::protect::PasswordDlg::new(crate::app::protect::PwKind::Set));
    }
    let guard = if app.s.read_only {
        (Icon::Protect, "Ändern erlauben …", "Die Datei ist schreibgeschützt geöffnet. Mit dem Kennwort lässt sie sich wieder unter ihrem Namen speichern.", "file.unlock")
    } else if mindfrei_core::props::is_guarded(&app.s.map) {
        (Icon::Protect, "Kennwort zum Ändern ändern oder aufheben …", "Andere können die Datei öffnen, aber nur mit Kennwort unter ihrem Namen speichern", "file.protectChanges")
    } else {
        (Icon::Protect, "Kennwort nur zum Ändern …", "Andere können die Datei öffnen, aber nur mit Kennwort unter ihrem Namen speichern", "file.protectChanges")
    };
    for (icon, title, desc, cmd) in [
        guard,
        (Icon::Edit, "Dokumenteigenschaften …", "Titel, Verfasser, Thema und Stichwörter, auch für Word, PDF und andere Exporte", "file.properties"),
        (Icon::Save, "Als Vorlage speichern …", "Die Mindmap mit Inhalt und Aussehen unter „Neu“ ablegen", "template.save"),
        (Icon::InspectDoc, "Persönliche Angaben entfernen …", "Namen, Kommentare, Notizen und Dateipfade finden und löschen, bevor die Datei weitergegeben wird", "file.inspect"),
        (Icon::Compare, "Versionen …", "Frühere gespeicherte Fassungen ansehen und wiederherstellen", "file.versions"),
        (Icon::Compare, "Andere Fassung zusammenführen …", "Änderungen aus einer Konfliktkopie oder einer weitergegebenen Kopie dieser Mindmap übernehmen", "file.mergeVersions"),
        (Icon::Import, "Dateien zusammenführen …", "Eine andere Mindmap als Hauptast oder als weitere Seiten übernehmen", "file.merge"),
        (Icon::Folder, "Ordnerstruktur importieren …", "Ordner und Dateien als Ast einfügen", "file.importFolder"),
    ] {
        if tile_row(ui, k, icon, title, desc).clicked() {
            app.run(cmd);
        }
    }
    // wie „Verknüpfungen bearbeiten“ in Word: nur da, wenn die Map verknüpfte Bilder hat
    if app.gate("file.embedImages").open() && tile_row(ui, k, Icon::Embed, "Bilder einbetten", "Verknüpfte Bilddateien in die Datei übernehmen, damit sie überall mitkommen").clicked() {
        app.run("file.embedImages");
    }
}

fn properties(app: &Mindfrei, ui: &mut Ui, k: &Tok) {
    let m = &app.s.map;
    // die Datei als Ganzes, also alle Seiten
    let pages: Vec<(&crate::model::Map, Vec<NodeId>)> = m.page_range(true).filter_map(|j| m.page(j)).map(|p| (p, p.preorder())).collect();
    let count = |f: &dyn Fn(&crate::model::Node) -> bool| pages.iter().map(|(p, ids)| ids.iter().filter(|&&i| f(&p.nodes[i])).count()).sum::<usize>().to_string();
    let meta = app.s.path.as_ref().and_then(|p| std::fs::metadata(p).ok());
    let doc = mindfrei_core::props::DocProps::of(m);
    let mut rows = vec![("Titel", mindfrei_core::props::DocProps::title_of(m))];
    for (name, v) in [("Verfasser", doc.author), ("Thema", doc.subject), ("Stichwörter", doc.keywords), ("Kategorie", doc.category), ("Firma", doc.company)] {
        if !v.is_empty() {
            rows.push((name, v));
        }
    }
    if let Some(f) = &meta {
        rows.push(("Größe", size_text(f.len())));
    }
    rows.extend([
        ("Zustand", tr(save_state(app.s.path.is_some(), app.s.dirty)).to_string()),
        ("Schutz", tr(if app.s.password.is_some() { "mit Kennwort verschlüsselt" } else if app.s.read_only { "schreibgeschützt geöffnet" } else if mindfrei_core::props::is_guarded(m) { "Kennwort zum Ändern" } else { "kein Kennwort" }).to_string()),
        ("Seiten", m.page_count().to_string()),
        ("Punkte", count(&|_| true)),
        ("Hauptäste", pages.iter().map(|(p, _)| p.nodes[p.root].children.len()).sum::<usize>().to_string()),
        ("Tiefste Ebene", pages.iter().map(|(p, _)| p.max_depth()).max().unwrap_or(0).to_string()),
        ("Wörter", m.count_all_pages(true).words.to_string()),
        ("Notizen", count(&|n| !n.note.is_empty())),
        ("Links", count(&|n| n.link.is_some())),
        ("Markierte Punkte", count(&|n| n.background.is_some() && !crate::theme::is_no_color(n.background.as_deref()))),
    ]);
    group(ui, k, "Eigenschaften", &rows);
    if let Some(f) = &meta {
        let dates: Vec<(&str, String)> = [("Letzte Änderung", when(f.modified())), ("Erstellt", when(f.created()))].into_iter().filter_map(|(a, b)| Some((a, b?))).collect();
        group(ui, k, "Relevante Datumsangaben", &dates);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_without_a_file_is_never_called_saved() {
        assert_eq!(save_state(false, false), "keine Änderungen");
        assert_eq!(save_state(true, false), "gespeichert");
        assert_eq!((save_state(false, true), save_state(true, true)), ("ungespeicherte Änderungen", "ungespeicherte Änderungen"));
    }

    /// Die Zahlen gelten der Datei, nicht nur der offenen Seite.
    #[test]
    fn figures_cover_all_pages() {
        let mut p = crate::app::buttons::Probe::new(0);
        p.app.s = Session::new(Map::new("Mitte"));
        for title in ["Keller", "Dach"] {
            p.app.exec("page.add", json!({"title": title}));
            p.app.exec("node.addChild", json!({"id": 0, "text": "zwei Wörter"}));
        }
        p.app.backstage = Some(super::super::Page::Info);
        let all: Vec<String> = p.frames(vec![], 6).1.into_iter().map(|t| t.1).collect();
        let at = |name: &str| all.iter().rposition(|t| t == name).map(|i| all[i + 1].clone()).unwrap_or_default();
        assert_eq!(["Seiten", "Punkte", "Hauptäste", "Tiefste Ebene", "Wörter"].map(at), ["3", "5", "2", "1", "7"]);
    }

    #[test]
    fn sizes_are_readable() {
        assert_eq!([812, 24 * 1024, 1_363_149].map(size_text), ["812 Byte", "24 KB", "1,3 MB"]);
    }
}
