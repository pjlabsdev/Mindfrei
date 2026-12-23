//! Seite „Entwickler“: Entwicklermodus und sein Protokoll.

use super::rows::check;
use super::*;
use crate::app::devmode::Detail;
use crate::devlog;
use crate::i18n::{tr, trf};

pub(super) fn developer(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Entwicklermodus");
    check(
        ui,
        k,
        &mut app.beh.dev.on,
        "Entwicklermodus einschalten",
        Some("Schreibt in eine Logdatei, welche Schaltfläche und welches Tastenkürzel wann gedrückt wurde, was dadurch ausgelöst wurde, was nicht und warum, dazu alle Fehlermeldungen und Abstürze."),
    );
    let on = app.beh.dev.on;
    Row::new("Umfang:")
        .info("„Alles“ enthält auch Abfragen, Zwischenschritte und Meldungen der verwendeten Bibliotheken. „Nur Probleme“ enthält Fehler und alles, was nicht ausgelöst wurde.")
        .under(on)
        .select(ui, k, &mut app.beh.dev.detail, &[(Detail::All, "Alles"), (Detail::Normal, "Bedienung und Befehle"), (Detail::Problems, "Nur Probleme")]);
    ui.gated(gate(on, "Dafür zuerst den Entwicklermodus einschalten"), "Texte aus Mindmaps mitschreiben", |ui| {
        ui.horizontal(|ui| {
            ui.add_space(24.0);
            check(ui, k, &mut app.beh.dev.content, "Texte aus Mindmaps mitschreiben", Some("Aus: Statt der Texte steht nur ihre Länge im Protokoll. Dateinamen stehen immer darin, Kennwörter nie."));
        });
    });
    hint(ui, k, "Das Protokoll bleibt auf diesem Rechner. Mindfrei verschickt es nicht.");

    band(ui, k, "Protokoll");
    if ui.button(tr("Protokoll anzeigen")).clicked() {
        app.run("dev.log");
    }
    #[cfg(not(target_arch = "wasm32"))]
    log_files(app, ui, k);
}

#[cfg(not(target_arch = "wasm32"))]
fn log_files(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Some(dir) = crate::app::devmode::folder() else { return };
    // den Ordner nicht in jedem Bild lesen
    let key = egui::Id::unique("pj_log_size");
    let now = ui.input(|i| i.time);
    let (count, bytes) = match ui.data(|d| d.get_temp::<(f64, usize, u64)>(key)).filter(|c| (0.0..2.0).contains(&(now - c.0))) {
        Some((_, n, b)) => (n, b),
        None => {
            let (n, b) = devlog::folder_size(&dir);
            ui.data_mut(|d| d.insert_temp(key, (now, n, b)));
            (n, b)
        }
    };
    let current = devlog::path();
    let shown = current.clone().unwrap_or_else(|| dir.clone()).display().to_string();
    Row::new(if current.is_some() { "Logdatei:" } else { "Ordner:" }).show(ui, k, |ui| {
        ui.scope(|ui| {
            ui.set_max_width(rows::FIELD_W);
            ui.add(egui::Label::new(RichText::new(&shown).color(k.text)).truncate()).tip(shown.clone());
        });
    });
    Row::new("Gespeicherte Protokolle:").info("Je Start entsteht eine Datei. Mindfrei behält die 20 neuesten.").show(ui, k, |ui| {
        ui.label(trf("{} Dateien, {} MB", &[&count, &format!("{:.1}", bytes as f64 / 1_048_576.0)]));
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button_if(gate(current.is_some(), crate::app::devmode::LOG_OFF), "Logdatei öffnen").clicked() {
            if let Some(p) = &current {
                app.open_outside(p);
            }
        }
        if ui.button_if(gate(count > 0, "Es gibt noch kein Protokoll"), "Ordner öffnen").clicked() {
            app.open_outside(&dir);
        }
        if ui.button_if(gate(count > usize::from(current.is_some()), "Es gibt keine alten Protokolle"), "Alte Protokolle löschen").clicked() {
            devlog::clear_old(&dir, current.as_deref());
            ui.data_mut(|d| d.remove::<(f64, usize, u64)>(key));
        }
    });
    if let Some(e) = devlog::trouble() {
        ui.colored_label(ui.visuals().error_fg_color, trf("Die Logdatei lässt sich nicht schreiben: {}", &[&e]));
    }
}
