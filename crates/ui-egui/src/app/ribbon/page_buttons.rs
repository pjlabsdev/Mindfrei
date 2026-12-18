//! Knöpfe für Papier, Seite, Kopfzeile und Ausrichtung.

use crate::app::syslook::SysUi as _;
use super::*;

/// Papierformat der Arbeitsfläche: Blatt in der Ansicht, gilt auch für Drucken und PDF.
pub(super) fn paper_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{Orientation, PageSetup, PAPERS};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let (bw, bh) = app.last_layout.as_ref().map_or((400.0, 250.0), |l| (l.bounds.w, l.bounds.h));
    let short = ps.short_label(bw, bh);
    let label = format!("{}\n{}", crate::i18n::tr("Papier"), crate::i18n::tr_dyn(&short));
    let btn = big(ui, k, Icon::Paper, &label, "Papierformat der Arbeitsfläche (A4, A3, Letter, hoch oder quer, unbegrenzt) – gilt auch für Drucken und PDF", ps.canvas, true);
    egui::Popup::menu(&btn).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(250.0);
        let mut pick: Option<String> = None;
        if ui.selectable_label(!ps.canvas, crate::i18n::tr("Unbegrenzt (ohne Blatt)")).clicked() {
            pick = Some("none".into());
        }
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for (title, f) in [("DIN A", (|id: &str| id.starts_with('A') && id.len() == 2) as fn(&str) -> bool), ("DIN B", |id: &str| id.starts_with('B') && id.len() == 2), ("US und ANSI", |id: &str| id.len() > 2)] {
                ui.add_space(4.0);
                ui.label(RichText::new(crate::i18n::tr(title)).small().color(k.dim));
                for p in PAPERS.iter().filter(|p| f(p.id)) {
                    if ui.selectable_label(ps.canvas && ps.paper == p.id, p.label).clicked() {
                        pick = Some(p.id.to_string());
                    }
                }
            }
            ui.add_space(4.0);
            if ui.selectable_label(ps.canvas && ps.paper == "custom", crate::i18n::tr("Frei wählbar …")).clicked() {
                pick = Some("custom".into());
            }
        });
        if ps.paper == "custom" && ps.canvas {
            let (mut w, mut h) = ps.custom;
            ui.horizontal(|ui| {
                let a = ui.add(egui::DragValue::new(&mut w).range(20.0..=5000.0).suffix(" mm"));
                ui.label("×");
                let b = ui.add(egui::DragValue::new(&mut h).range(20.0..=5000.0).suffix(" mm"));
                if (a.drag_stopped() || a.lost_focus() || b.drag_stopped() || b.lost_focus()) && (w, h) != ps.custom {
                    app.exec("style.paper", serde_json::json!({"width": w, "height": h}));
                    app.fit_next = true;
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Ausrichtung"));
            for (o, id, name) in [(Orientation::Auto, "auto", "Automatisch"), (Orientation::Portrait, "portrait", "Hoch"), (Orientation::Landscape, "landscape", "Quer")] {
                if ui.sys_radio(ps.orientation == o, crate::i18n::tr(name)).clicked() {
                    app.run(&format!("paper.{id}"));
                }
            }
        });
        let mut m = ps.margin_mm;
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Rand"));
            let r = ui.add(crate::app::syslook::Slider::new(&mut m, 0.0..=40.0).suffix(" mm").fixed_decimals(0));
            if (r.drag_stopped() || (r.changed() && !r.dragged())) && (m - ps.margin_mm).abs() > 0.1 {
                app.exec("style.paper", serde_json::json!({"margin": m}));
            }
        });
        ui.separator();
        let mut fixed = ps.fixed;
        let can = ps.canvas && !ps.fit_one;
        if ui.add_enabled(can, crate::app::syslook::Check::new(&mut fixed, crate::i18n::tr("Blatt fixieren"))).on_hover_text(crate::i18n::tr("Zweige verschieben das Blatt nicht mit")).changed() {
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
        ui.label(RichText::new(crate::i18n::tr("Drucken und PDF nutzen dasselbe Blatt.")).small().color(k.dim));
        if let Some(p) = pick {
            app.run(&format!("paper.{p}"));
        }
    });
}

/// Maßstab und Kopfzeile des Blatts.
pub(super) fn page_extras(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::PageSetup;
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    column(ui, |ui| {
        orientation_button(app, ui, k);
        let label = if ps.fit_one { crate::i18n::tr("Maßstab: 1 Blatt").to_string() } else { crate::i18n::trf("Maßstab {}", &[&crate::page::scale_ratio(ps.scale_pct / 100.0)]) };
        let sb = small(ui, k, Icon::Zoom100, &label, "Druckmaßstab: 1:1 = Schrift so groß wie eingestellt, 1:2 = halb so groß, 2:1 = doppelt so groß (braucht mehr Seiten)", false, true);
        egui::Popup::menu(&sb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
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
    });
}

/// Kopfzeile im Register Einfügen › Kopf- und Fußzeile: links, Mitte, rechts.
pub(super) fn header_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup) {
    use crate::page::HEADER_FIELDS;
    let hb = small(ui, k, Icon::Note, "Kopfzeile", "Kopfzeile auf jedem Blatt: links, Mitte, rechts – auch in Druck und PDF", ps.has_header(), true);
    egui::Popup::menu(&hb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(320.0);
        ui.label(RichText::new(crate::i18n::tr("Kopfzeile")).strong());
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
                if ui.small_button(*f).on_hover_text(crate::i18n::tr(tip)).clicked() {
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
    let b = small(ui, k, icon, label, "Ausrichtung des Blatts: hoch, quer oder automatisch nach Form der Map", false, true);
    egui::Popup::menu(&b).show(|ui| {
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
    let r = ui.add(egui::TextEdit::singleline(&mut text).id(id).desired_width(70.0)).on_hover_text(crate::i18n::tr("Verhältnis wie auf Zeichnungen, z. B. 1:2 oder 2:1"));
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
