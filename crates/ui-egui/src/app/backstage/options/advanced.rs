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
}

pub(super) fn updates(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Neue Versionen");
    check(ui, k, &mut app.auto_update, "Beim Start nach Updates suchen (einmal täglich)", None);
    Row::new("Installierte Version:").show(ui, k, |ui| {
        ui.label(env!("CARGO_PKG_VERSION"));
        #[cfg(not(target_arch = "wasm32"))]
        {
            ui.add_space(12.0);
            if ui.button(tr("Jetzt nach Updates suchen")).clicked() {
                app.run("help.update");
            }
        }
    });
}

pub(super) fn shortcuts(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Eigene Tastenkürzel");
    hint(ui, k, "Tasten aufnehmen, Befehl wählen, „Hinzufügen“ klicken.");
    app.custom_keys_ui(ui);
    for (group, keys) in crate::app::settings::SHORTCUT_GROUPS {
        band(ui, k, group);
        egui::Grid::new(("opt_keys", group)).striped(true).num_columns(2).min_col_width((ui.available_width() - 16.0) / 2.0).spacing(vec2(16.0, 6.0)).show(ui, |ui| {
            for (key, what) in *keys {
                ui.add(egui::Label::new(RichText::new(crate::app::keys(key)).family(draw::ui_bold())).wrap());
                ui.add(egui::Label::new(crate::app::settings::shortcut_text(what)).wrap());
                ui.end_row();
            }
        });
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
            if ui.button(tr("Einstellungen exportieren …")).clicked() {
                app.export_settings();
            }
            if ui.button(tr("Einstellungen importieren …")).clicked() {
                app.pick_settings();
            }
        });
        if !app.settings_note.is_empty() {
            ui.label(crate::i18n::tr_dyn(&app.settings_note));
        }
    }
    band(ui, k, "Einstellungen zurücksetzen");
    hint(ui, k, "Erhalten bleiben Ihre Mindmaps, die zuletzt geöffneten Dateien, Ihr Name für Kommentare und eigene Tastenkürzel.");
    if ui.button(tr("Alle Einstellungen auf Standard")).clicked() {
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
