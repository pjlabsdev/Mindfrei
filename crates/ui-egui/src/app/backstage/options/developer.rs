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
        Some("Schreibt in eine Logdatei, welche Schaltfläche und welches Tastenkürzel wann gedrückt wurde, was dadurch ausgelöst wurde, was nicht und warum, dazu alle Fehlermeldungen und Abstürze, die Dauer der großen Schritte (Anordnung, Linien, Zeichnen, Öffnen, Speichern, Export), Arbeiten im Hintergrund und den Speicherverbrauch."),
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
    hint(ui, k, "Das Protokoll bleibt auf diesem Rechner, bis Sie es selbst per E-Mail senden.");

    band(ui, k, "Protokoll");
    if rows::button(ui, "Protokoll anzeigen").clicked() {
        app.run("dev.log");
    }
    #[cfg(not(target_arch = "wasm32"))]
    log_files(app, ui, k);
}

/// Zahl und Größe der Logdateien, wann gelesen und welche gerade geschrieben wird
#[cfg(not(target_arch = "wasm32"))]
type Size = (f64, Option<PathBuf>, (usize, u64));

#[cfg(not(target_arch = "wasm32"))]
fn log_files(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let Some(dir) = crate::app::devmode::folder(&app.beh.dev) else { return };
    let current = devlog::path();
    // den Ordner nicht in jedem Bild lesen, aber sofort, wenn eine neue Logdatei beginnt
    let key = egui::Id::unique("pj_log_size");
    let now = ui.input(|i| i.time);
    let known = ui.data(|d| d.get_temp::<Size>(key)).filter(|c| (0.0..2.0).contains(&(now - c.0)) && c.1 == current);
    let (count, bytes) = known.map_or_else(
        || {
            let size = devlog::folder_size(&dir);
            ui.data_mut(|d| d.insert_temp::<Size>(key, (now, current.clone(), size)));
            size
        },
        |c| c.2,
    );
    let shown = current.clone().unwrap_or_else(|| dir.clone()).display().to_string();
    let info = "Je Start entsteht hier eine Datei. Ein anderer Ordner gilt sofort, vorhandene Protokolle bleiben im bisherigen.";
    Row::new(if current.is_some() { "Logdatei:" } else { "Ordner:" }).info(info).show(ui, k, |ui| {
        ui.scope(|ui| {
            ui.set_max_width(rows::FIELD_W);
            ui.add(egui::Label::new(RichText::new(&shown).color(k.text)).truncate()).tip(shown.clone());
        });
    });
    Row::new("").show(ui, k, |ui| {
        let mut chosen = app.beh.dev.dir.clone();
        if ui.button(tr("Durchsuchen …")).clicked() {
            if let Some(d) = native::FileDlg::new().set_directory(Some(dir.clone())).pick_folder() {
                chosen = Some(d);
            }
        }
        if ui.button_if(gate(chosen.is_some(), "Es gilt schon der übliche Ordner"), "Zurücksetzen").clicked() {
            chosen = None;
        }
        if chosen != app.beh.dev.dir {
            app.beh.dev.dir = chosen;
            ui.data_mut(|d| d.remove::<Size>(key));
        }
    });
    Row::new("Gespeicherte Protokolle:").info("Mindfrei behält die 20 neuesten.").show(ui, k, |ui| {
        let size = info::size_text(bytes);
        ui.label(if count == 1 { trf("1 Datei, {}", &[&size]) } else { trf("{} Dateien, {}", &[&count, &size]) });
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
        let mail = ui.button_if(gate(count > 0, "Es gibt noch kein Protokoll"), "Protokolle per E-Mail senden");
        if mail.tip(trf("Packt alle Protokolle in eine Zip-Datei und öffnet damit eine fertige E-Mail an {}", &[&crate::app::mail::TO])).clicked() {
            app.run("dev.mail");
        }
        if ui.button_if(gate(count > usize::from(current.is_some()), "Es gibt keine alten Protokolle"), "Alte Protokolle löschen").clicked() {
            devlog::clear_old(&dir, current.as_deref());
            ui.data_mut(|d| d.remove::<Size>(key));
        }
    });
    if let Some(e) = devlog::trouble() {
        ui.colored_label(ui.visuals().error_fg_color, trf("Die Logdatei lässt sich nicht schreiben: {}", &[&e]));
    }
}
