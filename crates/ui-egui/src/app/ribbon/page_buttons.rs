//! Knöpfe für Papier, Seite, Kopfzeile und Ausrichtung.

use crate::app::band_draft::BandDraft;
use crate::app::syslook::SysUi as _;
use super::*;

#[cfg(test)]
mod tests;

/// Papierformat der Arbeitsfläche: öffnet das Kontext-Register „Papierformat“.
pub(super) fn paper_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let ps = app.page_setup();
    let (bw, bh) = app.last_layout.as_ref().map_or((400.0, 250.0), |l| (l.bounds.w, l.bounds.h));
    let short = ps.short_label(bw, bh);
    let label = format!("{}\n{}", crate::i18n::tr("Papier"), crate::i18n::tr_dyn(&short));
    if big(ui, k, Icon::Paper, &label, "Alle Einstellungen des Papiers im eigenen Register: Größe, Ausrichtung, Ränder, Farbe, Maßstab und Hilfslinien", app.page_tools, true).clicked() {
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
    egui::ScrollArea::vertical().max_height(420.0).follow(ui, |ui| {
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
    let g = app.gate("paper.fix");
    let can = g.open();
    if ui.add_gated(g, "Blatt fixieren", crate::app::syslook::Check::new(&mut fixed, crate::i18n::tr("Blatt fixieren"))).tip(crate::i18n::tr("Zweige verschieben das Blatt nicht mit")).changed() {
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
    if ui.button_if(app.gate("paper.realign"), "Blatt neu an der Map ausrichten").clicked() {
        app.run("paper.realign");
    }
}

/// Ausrichtung und Maßstab des Blatts im Register Layout.
pub(super) fn page_extras(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let ps = app.page_setup();
    column(ui, |ui| {
        orientation_button(app, ui, k);
        scale_button(app, ui, k, &ps);
    });
}

/// Druckmaßstab: übliche Verhältnisse, eigener Wert, auf ein Blatt verkleinern.
pub(in crate::app) fn scale_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup) {
    let fit = ps.fit_one || ps.fit_width;
    let label = if ps.fit_width { crate::i18n::tr("Maßstab: Breite").to_string() } else if ps.fit_one { crate::i18n::tr("Maßstab: 1 Blatt").to_string() } else { crate::i18n::trf("Maßstab {}", &[&shown_ratio(&crate::page::scale_ratio(ps.scale_pct / 100.0))]) };
    let sb = small_menu(ui, k, Icon::Zoom100, &label, "Druckmaßstab: 1:1 = Schrift so groß wie eingestellt, 1:2 = halb so groß, 2:1 = doppelt so groß (braucht mehr Seiten)", false, true);
    crate::app::syslook::popup(&sb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(200.0);
        for (f, name) in crate::page::SCALES {
            let v = f * 100.0;
            if ui.selectable_label(!fit && (ps.scale_pct - v).abs() < 0.5, shown_ratio(name)).clicked() {
                app.exec("style.paper", serde_json::json!({"scale": v}));
                app.fit_next = true;
            }
        }
        crate::app::syslook::field_row(ui, |ui| {
            ui.add_space(12.0);
            ui.label(crate::i18n::tr("Eigener:"));
            if let Some(v) = crate::app::syslook::menu_fields(ui, |ui| scale_picker(ui, "pj_ribbon_scale", (!fit).then_some(ps.scale_pct))) {
                app.exec("style.paper", serde_json::json!({"scale": v}));
                app.fit_next = true;
            }
        });
        ui.separator();
        for (on, key, name) in [(ps.fit_one, "fitOne", "Auf eine Seite einpassen"), (ps.fit_width, "fitWidth", "Auf Seitenbreite einpassen")] {
            if ui.selectable_label(on, crate::i18n::tr(name)).clicked() {
                app.exec("style.paper", serde_json::json!({key: !on}));
                app.fit_next = true;
            }
        }
    });
}

/// Kopf- oder Fußzeile im Register Einfügen › Kopf- und Fußzeile: links, Mitte, rechts.
pub(in crate::app) fn band_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup, footer: bool) {
    use crate::page::HEADER_FIELDS;
    let (title, now) = if footer { ("Fußzeile", &ps.footer) } else { ("Kopfzeile", &ps.header) };
    let hb = if footer {
        small_menu(ui, k, Icon::FooterLine, title, "Fußzeile auf jedem Blatt: links, Mitte, rechts – auch in Druck und PDF", ps.has_footer(), true)
    } else {
        small_menu(ui, k, Icon::HeaderLine, title, "Kopfzeile auf jedem Blatt: links, Mitte, rechts – auch in Druck und PDF", ps.has_header(), true)
    };
    let popup = egui::Popup::default_response_id(&hb);
    crate::app::syslook::popup(&hb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(320.0);
        crate::app::syslook::menu_head(ui, crate::i18n::tr(title));
        if app.band_draft.as_ref().is_some_and(|d| d.footer != footer) {
            app.commit_band();
        }
        let mut h = app.band_draft.as_ref().map_or_else(|| now.clone(), |d| d.text.clone());
        let mut commit = false;
        let last = popup.with("pj_band_field");
        crate::app::syslook::menu_body(ui, |ui| {
            egui::Grid::new("pj_header_grid").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
                for (i, name) in ["Links", "Mitte", "Rechts"].iter().enumerate() {
                    ui.label(crate::i18n::tr(name));
                    let hint = ["{titel}", "{datum}", crate::i18n::tr("Seite {seite} von {seiten}")][i];
                    let r = crate::app::syslook::menu_fields(ui, |ui| ui.add(egui::TextEdit::singleline(&mut h[i]).hint_text(hint).desired_width(220.0)));
                    commit |= r.lost_focus();
                    // wie in Word steht die Schreibmarke gleich in der Zeile, hinter dem, was dort schon steht
                    if i == 0 && dialog::just_opened(ui, &r) {
                        dialog::insert_at_cursor(ui.ctx(), r.id, &mut h[0], "");
                    }
                    if r.has_focus() {
                        ui.data_mut(|d| d.insert_temp(last, (i, r.id)));
                    }
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new(crate::i18n::tr("Platzhalter (anklicken fügt in das zuletzt gewählte Feld ein):")).small().color(k.dim));
            ui.horizontal_wrapped(|ui| {
                for (f, tip) in HEADER_FIELDS {
                    if crate::app::syslook::menu_fields(ui, |ui| ui.button(*f)).tip(crate::i18n::tr(tip)).clicked() {
                        // wie in Word an der Stelle, an der zuletzt geschrieben wurde
                        if let Some((i, id)) = ui.data(|d| d.get_temp::<(usize, egui::Id)>(last)) {
                            dialog::insert_at_cursor(ui.ctx(), id, &mut h[i], f);
                            commit = true;
                        }
                    }
                }
            });
        });
        ui.separator();
        let mut preset: Option<[&str; 3]> = None;
        if ui.button(crate::i18n::tr("Titel · Datum · Seite x von y")).clicked() {
            preset = Some(["{titel}", "{datum}", crate::i18n::tr("Seite {seite} von {seiten}")]);
        }
        if ui.button(crate::i18n::tr(if footer { "Keine Fußzeile" } else { "Keine Kopfzeile" })).clicked() {
            preset = Some(["", "", ""]);
        }
        if let Some(p) = preset {
            h = p.map(String::from);
            commit = true;
        }
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        app.band_draft = (!esc && h != *now).then_some(BandDraft { footer, text: h, popup });
        if commit {
            app.commit_band();
        }
    });
}

/// „Seite 1 von 3“ in allen Sprachen der Oberfläche: So steht es in Kopf- und Fußzeilen.
const PAGE_OF: [&str; 4] = ["Seite {seite} von {seiten}", "Page {seite} of {seiten}", "Página {seite} de {seiten}", "Page {seite} sur {seiten}"];

/// Seitenzahl wie in Word: oben oder unten, links, Mitte oder rechts.
pub(in crate::app) fn page_number_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup) {
    let on = ps.header.iter().chain(&ps.footer).any(|t| t.contains("{seite}"));
    let b = small_menu(ui, k, Icon::PageNumber, "Seitenzahl", "Seitenzahl auf jedem Blatt, oben oder unten – auch in Druck und PDF", on, true);
    crate::app::syslook::popup(&b).show(|ui| {
        let id = egui::Id::unique("pj_page_total");
        let mut total = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| ps.header.iter().chain(&ps.footer).any(|t| t.contains("{seiten}")));
        for (footer, title, slots) in [(false, "Seitenanfang", &ps.header), (true, "Seitenende", &ps.footer)] {
            crate::app::syslook::menu_head(ui, crate::i18n::tr(title));
            for (i, name) in ["Links", "Mitte", "Rechts"].iter().enumerate() {
                if ui.selectable_label(slots[i].contains("{seite}"), crate::i18n::tr(name)).clicked() {
                    let p = app.page_number_params(Some((footer, i)), total);
                    app.exec("style.paper", p);
                }
            }
        }
        ui.separator();
        let r = ui.horizontal(|ui| {
            ui.add_space(8.0);
            let r = ui.sys_checkbox(&mut total, crate::i18n::tr("Mit Gesamtzahl (Seite 1 von 3)"));
            ui.add_space(8.0);
            r
        });
        if r.inner.changed() {
            ui.data_mut(|d| d.insert_temp(id, total));
        }
        if ui.button_if(app.gate("paper.pageNumberNone"), "Seitenzahlen entfernen").clicked() {
            app.run("paper.pageNumberNone");
        }
    });
}

impl Mindfrei {
    /// Kopf- und Fußzeile mit der Seitenzahl an der Stelle `at` (Fußzeile?, Spalte); an allen
    /// anderen Stellen verschwindet sie, eigener Text dort bleibt.
    pub(in crate::app) fn page_number_params(&self, at: Option<(bool, usize)>, total: bool) -> serde_json::Value {
        let ps = self.page_setup();
        let (mut header, mut footer) = (ps.header, ps.footer);
        for slot in header.iter_mut().chain(footer.iter_mut()) {
            for part in PAGE_OF.iter().chain(&["{seite} / {seiten}", "{seite}"]) {
                *slot = slot.replace(part, "").trim().to_string();
            }
        }
        if let Some((foot, i)) = at {
            let number = if total { crate::i18n::tr("Seite {seite} von {seiten}") } else { "{seite}" };
            let slot = &mut if foot { &mut footer } else { &mut header }[i];
            *slot = if slot.is_empty() { number.into() } else { format!("{slot} {number}") };
        }
        serde_json::json!({"header": header, "footer": footer})
    }
}

/// Schriftkopf im Register Einfügen › Kopf- und Fußzeile: öffnet das Kontext-Register „Schriftkopf“.
pub(super) fn title_block_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup) {
    let on = ps.canvas && ps.title_block.visible();
    let b = big(ui, k, Icon::Frame, "Schrift-\nkopf", "Schriftkopf mit Titel, Projekt, Ersteller, Datum, Version und Blatt – Vorlage, Ecke und Felder im eigenen Register „Schriftkopf“", on || app.tb_tools, true);
    if b.clicked() {
        app.insert_title_block();
    }
}

/// Hoch, quer oder passend zur Map.
pub(in crate::app) fn orientation_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{Orientation, PageSetup};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let icon = match ps.orientation {
        Orientation::Portrait => Icon::Portrait,
        Orientation::Landscape => Icon::Landscape,
        Orientation::Auto => Icon::AutoOrient,
    };
    // wie in Word heißt der Knopf „Ausrichtung“; was gilt, zeigen Symbol und Menü
    let b = small_menu(ui, k, icon, crate::i18n::trc("Anordnung", "Ausrichtung"), "Ausrichtung des Blatts: hoch, quer oder automatisch nach Form der Map", false, true);
    crate::app::syslook::popup(&b).show(|ui| {
        for (o, id, name) in [(Orientation::Portrait, "portrait", "Hochformat"), (Orientation::Landscape, "landscape", "Querformat"), (Orientation::Auto, "auto", "Hoch/quer automatisch")] {
            if ui.selectable_label(ps.orientation == o, crate::i18n::tr(name)).clicked() {
                app.run(&format!("paper.{id}"));
            }
        }
    });
}

/// Verhältnis in der Schreibweise der Sprache: „1:2,5“, auf Englisch „1:2.5“.
fn shown_ratio(ratio: &str) -> String {
    crate::i18n::localized(ratio.replace(',', "."))
}

/// Eingabe eines Maßstabs als Verhältnis („1:2“, „2:1“, „1:2,5“); gibt den neuen Wert in Prozent
/// zurück, sobald das Feld verlassen oder mit der Eingabetaste bestätigt wird. `pct`: `None`, wenn
/// eingepasst wird; dann ist das Feld leer.
pub(in crate::app) fn scale_picker(ui: &mut Ui, salt: &str, pct: Option<f32>) -> Option<f32> {
    let id = egui::Id::unique(("pj_scale_picker", salt.to_string()));
    let current = pct.map(|p| shown_ratio(&crate::page::scale_ratio(p / 100.0))).unwrap_or_default();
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
    crate::page::parse_scale(&text).map(|f| (f * 100.0).clamp(10.0, 400.0)).filter(|v| pct.is_none_or(|p| (v - p).abs() > 0.01))
}
