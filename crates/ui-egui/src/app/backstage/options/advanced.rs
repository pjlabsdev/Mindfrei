//! Seiten „Speichern“, „Tastenkürzel“, „Updates“ und „Erweitert“.

use super::rows::check;
use super::*;
use crate::app::syslook;
use crate::i18n::tr;

pub(super) fn saving(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Mindmaps speichern");
    check(ui, k, &mut app.autosave, "AutoSpeichern einschalten", Some("Mindfrei schreibt jede Änderung sofort in die geöffnete Datei."));

    band(ui, k, "Nach einem Absturz wiederherstellen");
    Row::new("Sicherung anlegen alle:")
        .info("Ungespeicherte Änderungen werden in diesem Abstand zur Wiederherstellung nach einem Absturz gesichert.")
        .show(ui, k, |ui| {
            syslook::spin(ui, &mut app.backup_secs, 15..=900, 15.0, 78.0, |d| d);
            ui.label(tr("Sekunden"));
        });

    #[cfg(not(target_arch = "wasm32"))]
    {
        band(ui, k, "Speicherort neuer Mindmaps");
        let dir = app.beh.save_dir.clone().or_else(crate::app::places::documents).map(|d| d.display().to_string()).unwrap_or_default();
        Row::new("Ordner:")
            .info("Gilt für Mindmaps, die noch keine Datei haben. Sonst beginnen Speichern unter und Exportieren im Ordner der Datei.")
            .show(ui, k, |ui| {
                ui.scope(|ui| {
                    ui.set_max_width(rows::FIELD_W);
                    ui.add(egui::Label::new(RichText::new(&dir).color(k.text)).truncate()).tip(dir);
                });
            });
        Row::new("").show(ui, k, |ui| {
            if ui.button(tr("Durchsuchen …")).clicked() {
                if let Some(d) = native::FileDlg::new().set_directory(app.save_dir()).pick_folder() {
                    app.beh.save_dir = Some(d);
                }
            }
            if ui.button_if(gate(app.beh.save_dir.is_some(), "Es gilt schon der übliche Ordner"), "Zurücksetzen").clicked() {
                app.beh.save_dir = None;
            }
        });
    }
}

pub(super) fn updates(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::app::behaviour::{During, Often};
    band(ui, k, "Automatisch nach Updates suchen");
    check(ui, k, &mut app.auto_update, "Beim Starten von Mindfrei", None);
    let look = &mut app.beh.updates;
    check(ui, k, &mut look.on_close, "Beim Schließen eines Fensters", None);
    check(ui, k, &mut look.on_quit, "Beim Beenden von Mindfrei", Some("Mindfrei wartet dann höchstens ein paar Sekunden auf die Antwort. Gibt es eine neue Version, lässt sie sich vor dem Beenden installieren."));
    let any = app.auto_update || look.on_close || look.on_quit;
    const OFTEN: [(Often, &str); 4] = [(Often::Always, "Jedes Mal"), (Often::Day, "Höchstens einmal täglich"), (Often::Week, "Höchstens einmal pro Woche"), (Often::Month, "Höchstens einmal im Monat")];
    Row::new("Wie oft:").info("Gilt für das Starten, Schließen und Beenden. Es zählt jede Suche, die eine Antwort bekommen hat.").under(any).select(ui, k, &mut look.often, &OFTEN);
    const DURING: [(During, &str); 4] = [(During::Never, "Nicht suchen"), (During::Hour, "Jede Stunde"), (During::FourHours, "Alle 4 Stunden"), (During::Day, "Einmal täglich")];
    Row::new("Während der Arbeit:").info("Eine neue Version meldet Mindfrei erst, wenn Sie gerade nicht schreiben oder präsentieren.").select(ui, k, &mut look.during, &DURING);
    band(ui, k, "Version");
    let version = |ui: &mut Ui| _ = ui.label(mindfrei_core::build::VERSION);
    #[cfg(target_arch = "wasm32")]
    Row::new("Installierte Version:").show(ui, k, version);
    #[cfg(not(target_arch = "wasm32"))]
    if rows::with_button(Row::new("Installierte Version:"), ui, k, "Jetzt nach Updates suchen", |ui| {
        version(ui);
        crate::app::syslook::Gate::OPEN
    }) {
        app.run("help.update");
    }
    Row::new("Buildnummer:").info("Unterscheidet Programme mit derselben Version: Zeitpunkt des Quelltexts (Jahr, Monat, Tag, Uhrzeit in UTC) und sein Commit.").show(ui, k, |ui| {
        ui.label(mindfrei_core::build::number());
    });
    if let Some(dir) = mindfrei_core::portable::data_dir() {
        let text = crate::i18n::trf("Portable Version: Einstellungen liegen in {}", &[&dir.display()]);
        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(k.dim)).wrap());
    }
}

pub(super) fn shortcuts(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Eigene Tastenkürzel");
    hint(ui, k, "Tasten aufnehmen, Befehl wählen, „Hinzufügen“ klicken.");
    if find::collecting(ui) {
        return;
    }
    app.custom_keys_ui(ui);
    for (group, keys) in crate::app::settings::SHORTCUT_GROUPS {
        band(ui, k, group);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, (key, what)) in keys.iter().enumerate() {
                key_row(ui, k, i % 2 == 1, &crate::app::keys(key), &crate::app::settings::shortcut_text(what));
            }
        });
    }
}

/// Zeile der Übersicht: Tasten links, Wirkung rechts, beide umbrochen; jede zweite Zeile grau.
fn key_row(ui: &mut Ui, k: &Tok, grey: bool, keys: &str, what: &str) {
    let w = ui.available_width();
    let col = w / 2.0;
    let size = egui::TextStyle::Body.resolve(ui.style()).size;
    let cell = |text: &str, family| ui.painter().layout(text.to_string(), FontId::new(size, family), k.text, col - 20.0);
    let cells = [cell(keys, draw::ui_bold()), cell(what, egui::FontFamily::Proportional)];
    let h = cells.iter().map(|g| g.size().y).fold(0.0, f32::max) + 10.0;
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{keys}: {what}")));
    if grey {
        ui.painter().rect_filled(r, 0.0, k.window.gamma_multiply(0.6));
    }
    for (i, g) in cells.into_iter().enumerate() {
        ui.painter().galley(pos2(r.left() + 10.0 + col * i as f32, r.center().y - g.size().y / 2.0), g, k.text);
    }
}

pub(super) fn advanced(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "KI-Assistenten (MCP)");
    hint(ui, k, "Diesen Text in die Einstellungen eines MCP-fähigen Assistenten einfügen, dann kann er Mindmaps lesen und bearbeiten:");
    let snippet = mcp_snippet(std::env::current_exe().ok().as_deref(), this_appimage().as_deref());
    let mut s = snippet.clone();
    ui.add(egui::TextEdit::multiline(&mut s).code_editor().desired_rows(2).desired_width(f32::INFINITY));
    if ui.button(tr("Kopieren")).clicked() {
        ui.ctx().copy_text(snippet);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        band(ui, k, "Einstellungen übertragen");
        hint(ui, k, "Sichert alle Einstellungen in einer Datei, auch eigene Tastenkürzel, Designs, Farben, Wörter und Normblatt-Vorlagen. Zuletzt verwendete Dateien sind nicht enthalten.");
        ui.horizontal_wrapped(|ui| {
            if rows::button(ui, "Einstellungen exportieren …").clicked() {
                app.export_settings();
            }
            if rows::button(ui, "Einstellungen importieren …").clicked() {
                app.pick_settings();
            }
        });
        if !app.settings_note.is_empty() {
            ui.label(crate::i18n::tr_dyn(&app.settings_note));
        }
    }
    band(ui, k, "Einstellungen zurücksetzen");
    hint(ui, k, "Erhalten bleiben Ihre Mindmaps, die zuletzt geöffneten Dateien, Ihr Name für Kommentare und eigene Tastenkürzel.");
    if rows::button(ui, "Alle Einstellungen auf Standard").clicked() {
        app.reset_settings();
    }
}

/// Einstellung für MCP-Programme. `mindfrei-cli` liegt neben dem Programm (auf dem Mac im
/// App-Paket) und meist nicht im Suchpfad, daher mit vollem Pfad, wenn es dort zu finden ist.
fn mcp_snippet(exe: Option<&std::path::Path>, appimage: Option<&std::path::Path>) -> String {
    let (command, args) = match appimage {
        // die Programme darin haben bei jedem Start einen anderen Pfad
        Some(file) => (file.display().to_string(), vec!["cli", "mcp"]),
        None => {
            let cli = exe
                .and_then(std::path::Path::parent)
                .map(|d| d.join(format!("mindfrei-cli{}", std::env::consts::EXE_SUFFIX)))
                .filter(|p| p.is_file())
                .map_or_else(|| "mindfrei-cli".to_string(), |p| p.display().to_string());
            (cli, vec!["mcp"])
        }
    };
    let args: String = args.iter().map(|a| format!("\"{a}\", ")).collect();
    format!(r#"{{ "mcpServers": {{ "mindfrei": {{ "command": {}, "args": [{args}"/pfad/zur/map.mm"] }} }} }}"#, serde_json::Value::from(command))
}

/// Die AppImage-Datei, falls Mindfrei als solche läuft.
fn this_appimage() -> Option<std::path::PathBuf> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(crate::update::Install::AppImage(file)) = crate::update::this_install() {
        return Some(file);
    }
    None
}

#[cfg(test)]
#[test]
fn mcp_snippet_names_the_bundled_cli() {
    let dir = std::env::temp_dir().join(format!("mindfrei-mcp \"x\" {}", std::process::id()).replace('"', if cfg!(windows) { "_" } else { "\"" }));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("mindfrei");
    let command = |s: &str| serde_json::from_str::<serde_json::Value>(s).unwrap()["mcpServers"]["mindfrei"]["command"].as_str().unwrap().to_string();
    assert_eq!(command(&mcp_snippet(Some(&exe), None)), "mindfrei-cli");
    let cli = dir.join(format!("mindfrei-cli{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&cli, "").unwrap();
    assert_eq!(command(&mcp_snippet(Some(&exe), None)), cli.display().to_string());
    std::fs::remove_dir_all(dir).unwrap();
    let v: serde_json::Value = serde_json::from_str(&mcp_snippet(Some(&exe), Some(std::path::Path::new("/home/a/M.AppImage")))).unwrap();
    assert_eq!(v["mcpServers"]["mindfrei"], serde_json::json!({"command": "/home/a/M.AppImage", "args": ["cli", "mcp", "/pfad/zur/map.mm"]}));
}
