//! Seiten „Rechtschreibung“, „Schriften“ und „Sprache“.

use super::rows::{check, FIELD_W};
use super::*;
use crate::app::ribbon::font_picker;
use crate::app::syslook::{self, Gated as _};
use crate::i18n::{tr, trf};
use mindfrei_core::spell::lang_name;

pub(super) fn spelling(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Beim Schreiben prüfen");
    check(ui, k, &mut app.spell_check, "Falsch geschriebene Wörter rot unterstreichen", None);
    let dicts = mindfrei_core::spell::available();
    Row::new("Wörterbuch:").show(ui, k, |ui| {
        let auto = trf("Automatisch ({})", &[&lang_name(&app.spell_lang())]);
        let shown = app.spell_lang.as_deref().map_or_else(|| auto.clone(), lang_name);
        syslook::combo("spell_lang").width(FIELD_W).truncate().selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut app.spell_lang, None, auto);
            for d in &dicts {
                ui.selectable_value(&mut app.spell_lang, Some(d.lang.clone()), lang_name(&d.lang));
            }
        });
    });
    ui.add_space(4.0);
    if dicts.is_empty() {
        hint(ui, k, "Kein Wörterbuch gefunden. Mindfrei nutzt Hunspell-Wörterbücher des Systems (Linux: Paket hunspell-de-de) oder von LibreOffice; eigener Ordner über MINDFREI_DICT_PATH.");
    } else {
        hint(ui, k, "Mindfrei nutzt installierte Hunspell-Wörterbücher, etwa von LibreOffice, auf dem Mac sonst die Rechtschreibprüfung des Systems. Eigene Wörter (Hinzufügen) gelten für alle Dateien.");
    }

    band(ui, k, "AutoKorrektur");
    check(ui, k, &mut app.beh.auto_symbols, "Zeichenfolgen durch Symbole ersetzen", Some("Beim Schreiben wird (c) zu ©, --> zu → und ... zu …. ⌘Z gleich danach stellt das Getippte wieder her."));
    check(ui, k, &mut app.beh.auto_capitals, "Zwei Großbuchstaben am Wortanfang korrigieren", Some("Aus „ZWei“ wird „Zwei“. Abkürzungen wie „PCs“ und „MBit“ bleiben."));
    check(ui, k, &mut app.beh.auto_quotes, "Gerade Anführungszeichen durch typografische ersetzen", Some("Beim Schreiben wird \"so\" zu „so“ und geht's zu geht’s. Welche Zeichen es sind, richtet sich nach der Sprache des Wörterbuchs."));
    super::autocorrect::entries(app, ui, k);
}

pub(super) fn language(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Sprache der Oberfläche");
    let all = crate::i18n::languages();
    let name = |code: &str| all.iter().find(|l| l.code == code).map_or("English", |l| l.name);
    let system = format!("{} ({})", tr("Wie das System"), name(crate::i18n::system_code()));
    let mut choice = app.language.clone();
    Row::new("Anzeigesprache:").show(ui, k, |ui| {
        let shown = choice.as_deref().map_or(system.as_str(), name).to_string();
        syslook::combo("opt_language").width(FIELD_W).truncate().selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut choice, None, &system);
            for l in all {
                ui.selectable_value(&mut choice, Some(l.code.to_string()), l.name);
            }
        });
    });
    if choice != app.language {
        app.language = choice;
        crate::i18n::set(app.language.as_deref());
    }
    ui.add_space(4.0);
    hint(ui, k, "Wird sofort übernommen.");
}

pub(super) fn fonts(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    band(ui, k, "Oberfläche");
    let office = Mindfrei::system_ui_font_available().map_or_else(|| tr("hier nicht vorhanden").to_string(), |n| crate::i18n::tr_dyn(n).to_string());
    let (before, office) = (app.ui_font.is_some(), trf("Wie Office ({})", &[&office]));
    let mut own = before;
    Row::new("Schrift der Oberfläche:")
        .info("Menüband, Menüs und Dialoge; die Map behält ihre eigene Schrift. Wird sofort übernommen.")
        .select(ui, k, &mut own, &[(false, &office), (true, "Mitgelieferte Schrift")]);
    if own != before {
        app.set_ui_font(own.then(|| crate::fonts::DEFAULT.to_string()));
    }
    let cur = app.ui_font.clone().unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
    if let Some(Some(c)) = Row::new("Mitgelieferte Schrift:").under(own).show(ui, k, |ui| font_picker(ui, "opt_ui_font_pick", &cur, false, false, false)) {
        app.set_ui_font(Some(c));
    }

    band(ui, k, "Neue Maps");
    let own = mindfrei_core::standard::load();
    let cur = app.new_map_font().unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
    if let Some(c) = Row::new("Standardschrift neuer Maps:").show(ui, k, |ui| font_picker(ui, "opt_default_font", &cur, false, false, true)) {
        // ein eigenes Standarddesign bringt seine Schrift mit: dann zählt auch die Wahl der üblichen
        app.default_font = c.filter(|c| own.design.is_some() || c != crate::fonts::DEFAULT);
    }
    let mut run = None;
    for (label, about, id, on, has, none) in [
        ("Design neuer Maps:", "Festlegen im Register Layout mit „Als Standard“. Es gilt für leere neue Maps, vorhandene bleiben.", "style.defaultReset", own.design.is_some(), "Eigenes Design", "Ab Werk"),
        ("Format neuer Punkte:", "Festlegen mit Rechtsklick auf einen Punkt, „Als Standardformat festlegen“. Es gilt für neue Punkte in dieser und in neuen Maps, vorhandene bleiben.", "format.defaultReset", own.topic.is_some(), "Eigenes Punktformat", "Wie das Design"),
    ] {
        Row::new(label).info(about).show(ui, k, |ui| {
            if ui.button_if(app.gate(id), tr("Zurücksetzen")).clicked() {
                run = Some(id);
            }
            ui.label(tr(if on { has } else { none }));
        });
    }
    if let Some(id) = run {
        app.run(id);
    }

    band(ui, k, "Mitgelieferte Schriften ansehen");
    if !find::collecting(ui) {
        font_samples(ui, k);
    }
}

/// Alle mitgelieferten Schriften mit einem Beispielsatz, in einer umrandeten Liste.
fn font_samples(ui: &mut Ui, k: &Tok) {
    egui::Frame::new().fill(k.input_bg).stroke(Stroke::new(1.0, k.input_border)).inner_margin(10.0).show(ui, |ui| {
        egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).follow(ui, |ui| {
            let mut group = "";
            for (name, g, _, _) in crate::fonts::FONTS {
                if *g != group {
                    if !group.is_empty() {
                        ui.add_space(8.0);
                    }
                    group = g;
                    ui.label(RichText::new(tr(g)).size(12.0).family(draw::ui_bold()).color(k.dim));
                }
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(170.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_width(170.0);
                        ui.label(*name);
                    });
                    let sample = RichText::new(tr("Schriftbeispiel: Die Mindmap ordnet Gedanken.")).size(16.0).family(egui::FontFamily::Name((*name).into()));
                    ui.add(egui::Label::new(sample).truncate());
                });
            }
        });
    });
}
