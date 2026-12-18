//! Eigenschaftsfenster, solange die Schriftkopf-Werkzeuge offen sind: gewähltes Feld,
//! alle Felder, Vorlage, Lage und Zeichnungsrahmen – wie die Formatieren-Leiste in Office.

use crate::app::sheet_ui::SPANS;
use crate::i18n::{tr, tr_dyn};
use crate::page::{Corner, FrameKind, PageSetup, TbPages, HEADER_FIELDS, TITLE_BLOCK_MAX};
use super::*;
use egui::RichText;

/// Feld des Schriftkopfs direkt im Dokument ändern (wie die übrigen Felder des Eigenschaftsfensters:
/// sofort gespeichert, ein Rückgängig-Schritt je Eingabe über `panel_snap`).
fn set_field(app: &mut Mindfrei, i: usize, label: Option<String>, value: Option<String>) {
    let mut ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let Some(f) = ps.title_block.fields.get_mut(i) else { return };
    let clean = |s: String| s.chars().filter(|c| *c != '\n' && !c.is_control()).take(200).collect::<String>();
    if let Some(l) = label {
        f.0 = clean(l);
    }
    if let Some(v) = value {
        f.1 = v.chars().filter(|c| *c == '\n' || !c.is_control()).take(400).collect();
    }
    app.s.map.style.page = Some(ps.encode());
}

fn section(ui: &mut egui::Ui, k: &ribbon::Tok, text: &str) {
    ui.add_space(10.0);
    ui.separator();
    ui.label(RichText::new(tr(text)).strong().color(k.text));
    ui.add_space(2.0);
}

impl Mindfrei {
    pub(super) fn title_block_inspector(&mut self, ui: &mut egui::Ui) {
        let k = ribbon::Tok::of(self.theme());
        let ps = self.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
        let tb = ps.title_block.clone();
        let n = tb.fields.len();
        let sel = self.tb_sel.filter(|&i| i < n);
        let spans = tb.spans();
        ui.add_space(6.0);
        ui.heading(tr("Schriftkopf"));
        // Vorlage, die zur Map passt
        let dir = mindfrei_core::sheet::library_dir();
        let current = mindfrei_core::sheet::all_templates(dir.as_deref()).into_iter().find(|t| t.matches(&ps));
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Vorlage")).color(k.dim));
            ui.label(current.as_ref().map_or_else(|| tr("Eigene Aufteilung").to_string(), crate::app::sheet_ui::template_name));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(tr("Vorlagen …")).on_hover_text(tr("Vorlagen ansehen, anwenden, umbenennen, löschen, als Standard festlegen, importieren und exportieren")).clicked() {
                    self.commit_tb_edit();
                    self.open_sheet_manager(None);
                }
            });
        });

        // gewähltes Feld
        section(ui, &k, "Gewähltes Feld");
        match sel {
            None => {
                ui.label(RichText::new(tr("Auf ein Feld im Schriftkopf klicken, um es hier zu bearbeiten.")).small().color(k.dim));
            }
            Some(i) => {
                let (label, value) = tb.fields[i].clone();
                ui.label(tr("Bezeichnung"));
                let shown = tr_dyn(&label);
                let mut l = shown.clone();
                let r = ui.add(egui::TextEdit::singleline(&mut l).desired_width(f32::INFINITY));
                self.panel_snap(&r);
                if r.changed() {
                    self.tb_edit = None;
                    // unverändert übersetzte Bezeichnung behält den Schlüssel
                    set_field(self, i, Some(if l == shown { label.clone() } else { l }), None);
                }
                ui.horizontal(|ui| {
                    ui.label(tr("Inhalt"));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button(RichText::new(tr("Platzhalter ▾")).small(), |ui| {
                            crate::app::syslook::menu_style(ui);
                            for (f, tip) in HEADER_FIELDS {
                                if ui.button(format!("{}   {f}", tr(tip))).clicked() {
                                    self.tb_edit = None;
                                    self.exec("style.paper", json!({"titleBlock": {"set": {"index": i, "value": format!("{value}{f}")}}}));
                                    ui.close();
                                }
                            }
                        });
                    });
                });
                let mut v = value.clone();
                let r = ui.add(egui::TextEdit::multiline(&mut v).desired_rows(2).desired_width(f32::INFINITY).hint_text(if i == 0 { "{titel}" } else { "" }));
                self.panel_snap(&r);
                if r.changed() {
                    self.tb_edit = None;
                    set_field(self, i, None, Some(v));
                }
                let cur = spans.get(i).copied().unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(tr("Breite"));
                    let name = SPANS.iter().find(|s| s.0 == cur.span).map_or_else(|| format!("{}/12", cur.span), |s| tr(s.1).to_string());
                    egui::ComboBox::from_id_salt("pj_tb_insp_span").selected_text(name).show_ui(ui, |ui| {
                        for (s, label) in SPANS {
                            if ui.selectable_label(cur.span == s, tr(label)).clicked() && cur.span != s {
                                self.exec("style.paper", json!({"titleBlock": {"set": {"index": i, "span": s}}}));
                            }
                        }
                    });
                    let mut big = cur.big;
                    if ui.sys_checkbox(&mut big, tr("Groß")).on_hover_text(tr("Gewähltes Feld groß setzen (z. B. Titel, Zeichnungsnummer); die Zeile wird höher")).changed() {
                        self.exec("style.paper", json!({"titleBlock": {"set": {"index": i, "big": big}}}));
                    }
                });
                ui.horizontal(|ui| {
                    if ui.add_enabled(i > 0, egui::Button::new(tr("Nach vorne"))).clicked() {
                        self.exec("style.paper", json!({"titleBlock": {"move": {"from": i, "to": i - 1}}}));
                        self.tb_sel = Some(i - 1);
                    }
                    if ui.add_enabled(i + 1 < n, egui::Button::new(tr("Nach hinten"))).clicked() {
                        self.exec("style.paper", json!({"titleBlock": {"move": {"from": i, "to": i + 1}}}));
                        self.tb_sel = Some(i + 1);
                    }
                    if ui.add_enabled(n > 1, egui::Button::new(tr("Entfernen"))).clicked() {
                        self.tb_edit = None;
                        self.exec("style.paper", json!({"titleBlock": {"remove": i}}));
                        self.tb_sel = Some(i.min(n.saturating_sub(2)));
                    }
                });
            }
        }

        // alle Felder als Liste zum Auswählen
        section(ui, &k, "Felder");
        for (i, (l, v)) in tb.fields.iter().enumerate() {
            let picked = ui
                .horizontal(|ui| {
                    let r = ui.selectable_label(sel == Some(i), tr_dyn(l));
                    // Inhalt grau daneben (Platzhalter wie {datum} bleiben, wie sie sind)
                    let v = ui.add(egui::Label::new(RichText::new(v.as_str()).color(k.dim)).truncate().sense(egui::Sense::click()));
                    r.clicked() || v.clicked()
                })
                .inner;
            if picked {
                self.commit_tb_edit();
                self.tb_sel = Some(i);
            }
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(n < TITLE_BLOCK_MAX, egui::Button::new(tr("Feld hinzufügen"))).clicked() {
                self.commit_tb_edit();
                let at = sel.map_or(n, |i| i + 1);
                if self.exec("style.paper", json!({"titleBlock": {"add": [tr("Feld").to_string(), ""], "at": at}})).is_some() {
                    self.tb_sel = Some(at);
                }
            }
            if ui.button(tr("Alle Felder …")).clicked() {
                self.open_fields_dialog();
            }
        });

        // Lage und Größe
        section(ui, &k, "Position");
        egui::Grid::new("pj_tb_insp_pos").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
            ui.label(tr("Ecke"));
            let cname = Corner::ALL.iter().find(|c| c.0 == tb.corner).map_or("", |c| c.2);
            egui::ComboBox::from_id_salt("pj_tb_insp_corner").selected_text(tr(cname)).show_ui(ui, |ui| {
                for (c, id, name) in Corner::ALL {
                    if ui.selectable_label(tb.corner == c, tr(name)).clicked() && tb.corner != c {
                        self.exec("style.paper", json!({"titleBlock": {"corner": id}}));
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Blätter"));
            let pname = TbPages::ALL.iter().find(|c| c.0 == tb.pages).map_or("", |c| c.2);
            egui::ComboBox::from_id_salt("pj_tb_insp_pages").selected_text(tr(pname)).show_ui(ui, |ui| {
                for (pg, id, name) in TbPages::ALL {
                    if ui.selectable_label(tb.pages == pg, tr(name)).clicked() && tb.pages != pg {
                        self.exec("style.paper", json!({"titleBlock": {"pages": id}}));
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Breite"));
            let mut w = tb.width_mm;
            let r = ui.add(egui::DragValue::new(&mut w).range(60.0..=400.0).speed(1.0).suffix(" mm"));
            // live übernehmen, ein Rückgängig-Schritt je Ziehen oder Eingabe
            self.panel_snap(&r);
            if r.changed() && (w - tb.width_mm).abs() > 0.01 {
                let mut p = ps.clone();
                p.title_block.width_mm = w.clamp(60.0, 400.0);
                self.s.map.style.page = Some(p.encode());
            }
            ui.end_row();
        });

        // Zeichnungsrahmen
        section(ui, &k, "Zeichnungsrahmen");
        egui::ComboBox::from_id_salt("pj_tb_insp_frame").selected_text(tr(ps.frame.kind.name())).show_ui(ui, |ui| {
            for (kind, id, name) in FrameKind::ALL {
                if ui.selectable_label(ps.frame.kind == kind, tr(name)).clicked() && ps.frame.kind != kind {
                    self.exec("style.paper", json!({"frame": id}));
                }
            }
        });
        let mut filing = ps.frame.filing;
        if ui.add_enabled_ui(ps.frame.on(), |ui| ui.sys_checkbox(&mut filing, tr("Heftrand"))).inner.on_hover_text(tr("Linker Rand 20 mm zum Abheften (sonst 10 mm)")).changed() {
            self.exec("style.paper", json!({"frame": {"filing": filing}}));
        }
        let mut zones = ps.frame.zones;
        if ui.add_enabled_ui(ps.frame.kind == FrameKind::Norm, |ui| ui.sys_checkbox(&mut zones, tr("Feldeinteilung"))).inner.changed() {
            self.exec("style.paper", json!({"frame": {"zones": zones}}));
        }
        ui.add_space(10.0);
        ui.separator();
        if ui.button(tr("Schriftkopf schließen")).on_hover_text(tr("Zurück zur Map (Esc oder Klick neben den Schriftkopf)")).clicked() {
            self.close_title_block();
        }
    }
}
