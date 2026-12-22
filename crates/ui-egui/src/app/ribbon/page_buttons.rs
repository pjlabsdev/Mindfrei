//! Knöpfe für Papier, Seite, Kopfzeile und Ausrichtung.

use crate::app::syslook::SysUi as _;
use super::*;

/// Papierformat der Arbeitsfläche: öffnet das Kontext-Register „Papierformat“.
pub(super) fn paper_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let ps = app.page_setup();
    let (bw, bh) = app.last_layout.as_ref().map_or((400.0, 250.0), |l| (l.bounds.w, l.bounds.h));
    let short = ps.short_label(bw, bh);
    let label = format!("{}\n{}", crate::i18n::tr("Papier"), crate::i18n::tr_dyn(&short));
    if big(ui, k, Icon::Paper, &label, "Alle Einstellungen des Papiers im eigenen Register: Größe, Ausrichtung, Ränder, Farbe, Maßstab, Hilfslinien und Raster", app.page_tools, true).clicked() {
        app.open_page_tools();
    }
}

/// Liste der Papiergrößen mit Häkchen vor der jetzigen.
pub(super) fn paper_list(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup) {
    use crate::app::sheet_ui::office::{band, menu_row, Lead};
    use crate::page::PAPERS;
    let mut pick: Option<&str> = None;
    if menu_row(ui, k, Lead::None, crate::i18n::tr("Unbegrenzt (ohne Blatt)"), "", !ps.canvas, true).clicked() {
        pick = Some("none");
    }
    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
        for (title, f) in [("DIN A", (|id: &str| id.starts_with('A') && id.len() == 2) as fn(&str) -> bool), ("DIN B", |id: &str| id.starts_with('B') && id.len() == 2), ("US und ANSI", |id: &str| id.len() > 2)] {
            band(ui, k, crate::i18n::tr(title));
            for p in PAPERS.iter().filter(|p| f(p.id)) {
                if menu_row(ui, k, Lead::None, p.label, "", ps.canvas && ps.paper == p.id, true).clicked() {
                    pick = Some(p.id);
                }
            }
        }
        band(ui, k, crate::i18n::tr("Eigenes Format"));
        let own = format!("{} × {} mm", ps.custom.0, ps.custom.1);
        if menu_row(ui, k, Lead::None, crate::i18n::tr("Breite und Höhe frei wählen"), &own, ps.canvas && ps.paper == "custom", true).clicked() {
            pick = Some("custom");
        }
    });
    if let Some(p) = pick {
        app.run(&format!("paper.{p}"));
        ui.close();
    }
}

/// Fixieren, neu ausrichten und Verhalten des Blatts.
pub(super) fn sheet_behaviour(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup) {
    let mut fixed = ps.fixed;
    let can = ps.canvas && !ps.fit_one;
    if ui.add_enabled(can, crate::app::syslook::Check::new(&mut fixed, crate::i18n::tr("Blatt fixieren"))).tip(crate::i18n::tr("Zweige verschieben das Blatt nicht mit")).changed() {
        app.run("paper.fix");
    }
    if can && ps.fixed {
        ui.label(RichText::new(crate::i18n::tr("Wenn die Map über das Blatt hinausragt")).small().color(k.dim));
        for (o, id, name) in crate::page::Overflow::ALL {
            if ui.sys_radio(ps.overflow == o, crate::i18n::tr(name)).clicked() {
                app.exec("style.paper", serde_json::json!({"overflow": id}));
            }
        }
        ui.label(RichText::new(crate::i18n::tr("Bei anderem Papier, anderer Ausrichtung oder anderem Maßstab")).small().color(k.dim));
        for (o, id, name) in crate::page::OnChange::ALL {
            if ui.sys_radio(ps.on_change == o, crate::i18n::tr(name)).clicked() {
                app.exec("style.paper", serde_json::json!({"onChange": id}));
            }
        }
    }
    if ui.add_enabled(can && ps.fixed, egui::Button::new(crate::i18n::tr("Blatt neu an der Map ausrichten"))).clicked() {
        app.run("paper.realign");
    }
}

/// Ausrichtung und Maßstab des Blatts im Register Format.
pub(super) fn page_extras(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let ps = app.page_setup();
    column(ui, |ui| {
        orientation_button(app, ui, k);
        scale_button(app, ui, k, &ps);
    });
}

/// Druckmaßstab: übliche Verhältnisse, eigener Wert, auf ein Blatt verkleinern.
pub(super) fn scale_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup) {
    let label = if ps.fit_one { crate::i18n::tr("Maßstab: 1 Blatt").to_string() } else { crate::i18n::trf("Maßstab {}", &[&crate::page::scale_ratio(ps.scale_pct / 100.0)]) };
    let sb = small_menu(ui, k, Icon::Zoom100, &label, "Druckmaßstab: 1:1 = Schrift so groß wie eingestellt, 1:2 = halb so groß, 2:1 = doppelt so groß (braucht mehr Seiten)", false, true);
    crate::app::syslook::popup(&sb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(200.0);
        for (f, name) in crate::page::SCALES {
            let v = f * 100.0;
            if ui.selectable_label(!ps.fit_one && (ps.scale_pct - v).abs() < 0.5, name).clicked() {
                app.exec("style.paper", serde_json::json!({"scale": v}));
                app.fit_next = true;
            }
        }
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Eigener:"));
            if let Some(v) = scale_picker(ui, "pj_ribbon_scale", ps.scale_pct) {
                app.exec("style.paper", serde_json::json!({"scale": v}));
                app.fit_next = true;
            }
        });
        ui.separator();
        if ui.selectable_label(ps.fit_one, crate::i18n::tr("Auf ein Blatt verkleinern")).clicked() {
            app.exec("style.paper", serde_json::json!({"fitOne": !ps.fit_one}));
            app.fit_next = true;
        }
    });
}

/// Kopfzeile im Register Einfügen › Kopf- und Fußzeile: links, Mitte, rechts.
pub(super) fn header_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup) {
    use crate::page::HEADER_FIELDS;
    let hb = small_menu(ui, k, Icon::Note, "Kopfzeile", "Kopfzeile auf jedem Blatt: links, Mitte, rechts – auch in Druck und PDF", ps.has_header(), true);
    crate::app::syslook::popup(&hb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(320.0);
        crate::app::syslook::menu_head(ui, crate::i18n::tr("Kopfzeile"));
        let id = egui::Id::unique("pj_header_edit");
        let mut h: [String; 3] = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| ps.header.clone());
        let mut commit = false;
        // Eingabefelder im Menü sichtbar umranden
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::new(1.0, k.accent);
        egui::Grid::new("pj_header_grid").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
            for (i, name) in ["Links", "Mitte", "Rechts"].iter().enumerate() {
                ui.label(crate::i18n::tr(name));
                let hint = ["{titel}", "{datum}", "Seite {seite} von {seiten}"][i];
                let r = ui.add(egui::TextEdit::singleline(&mut h[i]).hint_text(hint).desired_width(220.0));
                commit |= r.lost_focus();
                ui.end_row();
            }
        });
        ui.label(RichText::new(crate::i18n::tr("Platzhalter (anklicken fügt in „Rechts“ ein):")).small().color(k.dim));
        ui.horizontal_wrapped(|ui| {
            for (f, tip) in HEADER_FIELDS {
                if ui.small_button(*f).tip(crate::i18n::tr(tip)).clicked() {
                    h[2].push_str(f);
                    commit = true;
                }
            }
        });
        ui.separator();
        let mut preset: Option<[&str; 3]> = None;
        if ui.button(crate::i18n::tr("Titel · Datum · Seite x von y")).clicked() {
            preset = Some(["{titel}", "{datum}", "Seite {seite} von {seiten}"]);
        }
        if ui.button(crate::i18n::tr("Keine Kopfzeile")).clicked() {
            preset = Some(["", "", ""]);
        }
        if let Some(p) = preset {
            h = p.map(String::from);
            commit = true;
        }
        if commit && h != ps.header {
            app.exec("style.paper", serde_json::json!({"header": h.clone()}));
        }
        ui.data_mut(|d| d.insert_temp(id, h));
    });
    if !hb.contains_pointer() && !egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&hb)) {
        ui.data_mut(|d| d.remove::<[String; 3]>(egui::Id::unique("pj_header_edit")));
    }
}

/// Schriftkopf im Register Einfügen › Kopf- und Fußzeile: öffnet das Kontext-Register „Schriftkopf“.
pub(super) fn title_block_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup) {
    let on = ps.title_block.visible();
    let b = small(ui, k, Icon::Table, "Schriftkopf", "Schriftkopf mit Titel, Projekt, Ersteller, Datum, Version und Blatt – Vorlage, Ecke und Felder im eigenen Register „Schriftkopf“", on || app.tb_tools, true);
    if b.clicked() {
        app.open_title_block(None);
    }
}

/// Hoch, quer oder passend zur Map.
pub(super) fn orientation_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{Orientation, PageSetup};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let (icon, label) = match ps.orientation {
        Orientation::Portrait => (Icon::Portrait, "Hochformat"),
        Orientation::Landscape => (Icon::Landscape, "Querformat"),
        Orientation::Auto => (Icon::Fit, "Automatisch"),
    };
    let b = small_menu(ui, k, icon, label, "Ausrichtung des Blatts: hoch, quer oder automatisch nach Form der Map", false, true);
    crate::app::syslook::popup(&b).show(|ui| {
        for (o, id, name) in [(Orientation::Portrait, "portrait", "Hochformat"), (Orientation::Landscape, "landscape", "Querformat"), (Orientation::Auto, "auto", "Hoch/quer automatisch")] {
            if ui.selectable_label(ps.orientation == o, crate::i18n::tr(name)).clicked() {
                app.run(&format!("paper.{id}"));
            }
        }
    });
}

/// Eingabe eines Maßstabs als Verhältnis („1:2“, „2:1“, „1:2,5“); gibt den neuen Wert in Prozent
/// zurück, sobald das Feld verlassen oder mit der Eingabetaste bestätigt wird.
pub(in crate::app) fn scale_picker(ui: &mut Ui, salt: &str, pct: f32) -> Option<f32> {
    let id = egui::Id::unique(("pj_scale_picker", salt.to_string()));
    let current = crate::page::scale_ratio(pct / 100.0);
    let mut text: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| current.clone());
    let r = ui.add(egui::TextEdit::singleline(&mut text).id(id).desired_width(70.0)).tip(crate::i18n::tr("Verhältnis wie auf Zeichnungen, z. B. 1:2 oder 2:1"));
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    if !r.lost_focus() || text.trim() == current {
        return None;
    }
    crate::page::parse_scale(&text).map(|f| (f * 100.0).clamp(10.0, 400.0)).filter(|v| (v - pct).abs() > 0.01)
}
