//! „Felder des Schriftkopfs“: alle Felder als Tabelle mit Vorschau, Schaltflächen rechts
//! (wie „Benutzerdefinierte Eigenschaften“ in Word). Änderungen gelten erst mit OK.

use crate::app::syslook::SysUi as _;
use super::super::dialog::{hint, Dialog, Role};
use super::office::{menu_row, reserve, table_header, Lead};
use super::*;
use crate::page::{TbSpan, TitleBlock, HEADER_FIELDS, TB_ROWS_MAX, TITLE_BLOCK_MAX};
use egui::{RichText, Ui};

/// Breiten für ein Feld (Zwölftel des Kastens).
pub(in crate::app) const SPANS: [(u8, &str); 7] = [(2, "Ein Sechstel"), (3, "Ein Viertel"), (4, "Ein Drittel"), (6, "Halbe Breite"), (8, "Zwei Drittel"), (9, "Drei Viertel"), (12, "Ganze Breite")];

#[derive(Clone)]
struct Row {
    /// Bezeichnung in der Sprache der Oberfläche
    label: String,
    value: String,
    span: u8,
    big: bool,
    /// Höhe in Zeilen
    rows: u8,
}

pub(in crate::app) struct FieldsDlg {
    rows: Vec<Row>,
    sel: Option<usize>,
    /// eigene Aufteilung (sonst automatisch)
    custom: bool,
    orig: TitleBlock,
}

const COLS: [(&str, f32); 6] = [("Nr.", 38.0), ("Bezeichnung", 164.0), ("Inhalt", 196.0), ("Breite", 134.0), ("Zeilen", 62.0), ("Groß", 50.0)];

fn span_name(s: u8) -> String {
    SPANS.iter().find(|x| x.0 == s).map_or_else(|| format!("{s}/12"), |x| tr(x.1).to_string())
}

impl FieldsDlg {
    pub(in crate::app) fn new(tb: &TitleBlock, sel: Option<usize>) -> Self {
        let rows = tb.fields.iter().zip(tb.spans()).map(|((l, v), sp)| Row { label: tr_dyn(l), value: v.clone(), span: sp.span, big: sp.big, rows: sp.rows }).collect::<Vec<_>>();
        FieldsDlg { sel: sel.filter(|&i| i < rows.len()).or(if rows.is_empty() { None } else { Some(0) }), rows, custom: tb.custom_layout(), orig: tb.clone() }
    }

    /// Felder mit den ursprünglichen (deutschen) Bezeichnungen, wo sie unverändert sind.
    fn fields(&self) -> Vec<(String, String)> {
        self.rows
            .iter()
            .map(|r| match self.orig.fields.iter().find(|(ol, _)| tr_dyn(ol) == r.label) {
                Some((ol, _)) => (ol.clone(), r.value.clone()),
                None => (r.label.clone(), r.value.clone()),
            })
            .collect()
    }

    fn title_block(&self) -> TitleBlock {
        let mut t = self.orig.clone();
        t.fields = self.fields();
        t.layout = if self.custom { self.rows.iter().map(|r| TbSpan::new(r.span, r.big).tall(r.rows)).collect() } else { Vec::new() };
        t.on = true;
        t
    }

    /// Weicht der Entwurf vom Schriftkopf der Map ab?
    pub(in crate::app) fn changed(&self) -> bool {
        self.fields() != self.orig.fields || self.custom != self.orig.custom_layout() || (self.custom && self.title_block().layout != self.orig.layout)
    }

    #[cfg(test)]
    pub(in crate::app) fn set_value(&mut self, i: usize, value: &str) {
        self.rows[i].value = value.into();
    }

    /// Automatische Aufteilung: Breiten neu berechnen.
    fn auto_layout(&mut self) {
        self.custom = false;
        let t = self.title_block();
        for (r, sp) in self.rows.iter_mut().zip(t.spans()) {
            r.span = sp.span;
            r.big = sp.big;
            r.rows = sp.rows;
        }
    }

    /// Gibt zurück, ob der Dialog offen bleibt.
    pub(super) fn window(&mut self, app: &mut Mindfrei, ctx: &egui::Context) -> bool {
        let k = ribbon::Tok::of(app.theme());
        let mut auto = false;
        let r = Dialog::new(tr("Felder des Schriftkopfs")).width(790.0).button_if("Automatisch anordnen", Role::Aside, gate(self.custom, "Die Felder sind schon automatisch angeordnet")).button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            ui.set_max_width(790.0);
            hint(ui, tr("Bezeichnung, Inhalt, Breite in der Zeile und Größe jedes Felds. Felder stehen nebeneinander, bis 12 Zwölftel voll sind. Ein Klick in die Vorschau wählt ein Feld."));
            ui.add_space(6.0);
            let tb = self.title_block();
            if let Some(i) = preview(ui, &k, &tb, self.sel) {
                self.sel = Some(i);
            }
            ui.add_space(10.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(COLS.iter().map(|c| c.1).sum());
                    table_header(ui, &k, &COLS.map(|(t, w)| (tr(t), w)));
                    // volle Breite: sonst liegt der Rollbalken über den Kästchen der letzten Spalte
                    egui::ScrollArea::vertical().id_salt("pj_tb_fields").max_height(250.0).auto_shrink([false, true]).follow(ui, |ui| {
                        let left = ui.max_rect().left();
                        // jede Zelle beginnt unter ihrer Überschrift
                        let cell = |ui: &mut Ui, col: usize| ui.add_space(left + COLS[..col].iter().map(|c| c.1).sum::<f32>() + 8.0 - ui.cursor().left());
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (i, row) in self.rows.iter_mut().enumerate() {
                            let bg = reserve(ui);
                            let resp = ui.horizontal(|ui| {
                                ui.set_height(30.0);
                                ui.spacing_mut().item_spacing.x = 0.0;
                                cell(ui, 0);
                                ui.add_sized([22.0, 22.0], egui::Label::new(RichText::new((i + 1).to_string()).color(k.dim)));
                                cell(ui, 1);
                                let a = ui.add(egui::TextEdit::singleline(&mut row.label).desired_width(148.0)).accessible_name(tr("Bezeichnung"));
                                cell(ui, 2);
                                let b = ui.add(egui::TextEdit::singleline(&mut row.value).desired_width(180.0).hint_text(if i == 0 { "{titel}" } else { "" })).accessible_name(tr_dyn(&row.label));
                                if a.has_focus() || b.has_focus() {
                                    self.sel = Some(i);
                                }
                                let before = (row.span, row.rows);
                                cell(ui, 3);
                                crate::app::syslook::combo(("pj_tb_span", i)).width(118.0).selected_text(span_name(row.span)).show_ui(ui, |ui| {
                                    for (s, _) in SPANS {
                                        ui.selectable_value(&mut row.span, s, span_name(s));
                                    }
                                }).response.accessible_name(tr("Breite"));
                                cell(ui, 4);
                                crate::app::syslook::combo(("pj_tb_rows", i)).width(48.0).selected_text(row.rows.to_string()).show_ui(ui, |ui| {
                                    for r in 1..=TB_ROWS_MAX {
                                        ui.selectable_value(&mut row.rows, r, r.to_string());
                                    }
                                }).response.accessible_name(tr("Zeilen"));
                                if (row.span, row.rows) != before {
                                    self.custom = true;
                                    self.sel = Some(i);
                                }
                                cell(ui, 5);
                                if ui.sys_checkbox(&mut row.big, "").tip(tr("Groß setzen")).changed() {
                                    self.custom = true;
                                    self.sel = Some(i);
                                }
                            });
                            let rect = Rect::from_min_size(resp.response.rect.min, vec2(COLS.iter().map(|c| c.1).sum(), 30.0));
                            // nur Klicks auf diese Ebene (nicht auf ein Menü darüber)
                            if ui.rect_contains_pointer(rect) && ui.input(|inp| inp.pointer.primary_clicked()) {
                                self.sel = Some(i);
                            }
                            let fill = if self.sel == Some(i) {
                                k.accent_soft
                            } else if i % 2 == 1 {
                                if k.dark {
                                    Color32::from_white_alpha(8)
                                } else {
                                    Color32::from_gray(248)
                                }
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().set(bg, egui::Shape::rect_filled(rect, 0.0, fill));
                            ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, k.separator));
                        }
                    });
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    let n = self.rows.len();
                    let btn = |ui: &mut Ui, text: &str, g: Gate| ui.add_gated(g, text, egui::Button::new(tr(text)).min_size(vec2(130.0, 26.0))).clicked();
                    let some = gate(self.sel.is_some(), gates::NO_FIELD);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    if btn(ui, "Hinzufügen", gate(n < TITLE_BLOCK_MAX, gates::FIELDS_FULL)) {
                        let at = self.sel.map_or(n, |i| i + 1);
                        self.rows.insert(at, Row { label: tr("Feld").to_string(), value: String::new(), span: 4, big: false, rows: 1 });
                        self.sel = Some(at);
                        if !self.custom {
                            self.auto_layout();
                        }
                    }
                    if btn(ui, "Entfernen", some.clone().and(n > 1, gates::LAST_FIELD)) {
                        if let Some(i) = self.sel {
                            self.rows.remove(i);
                            self.sel = Some(i.min(self.rows.len() - 1));
                            if !self.custom {
                                self.auto_layout();
                            }
                        }
                    }
                    ui.add_space(6.0);
                    if btn(ui, "Nach oben", some.clone().and(self.sel.is_some_and(|i| i > 0), gates::FIELD_FIRST)) {
                        if let Some(i) = self.sel {
                            self.rows.swap(i, i - 1);
                            self.sel = Some(i - 1);
                        }
                    }
                    if btn(ui, "Nach unten", some.clone().and(self.sel.is_some_and(|i| i + 1 < n), gates::FIELD_LAST)) {
                        if let Some(i) = self.sel {
                            self.rows.swap(i, i + 1);
                            self.sel = Some(i + 1);
                        }
                    }
                    ui.add_space(6.0);
                    let ph = ui.gated(some, "Platzhalter", |ui| crate::app::syslook::pane_menu(ui, tr("Platzhalter"))).inner;
                    crate::app::syslook::popup(&ph).show(|ui| {
                        ui.set_min_width(300.0);
                        for (f, tip) in HEADER_FIELDS {
                            if menu_row(ui, &k, Lead::None, tr(tip), f, false, true).clicked() {
                                if let Some(r) = self.sel.and_then(|i| self.rows.get_mut(i)) {
                                    r.value.push_str(f);
                                }
                            }
                        }
                    });
                });
            });
        });
        if r.is("Automatisch anordnen") {
            auto = true;
        }
        if auto {
            self.auto_layout();
        }
        if r.is("OK") {
            let fields = self.fields();
            let json: Vec<serde_json::Value> = fields.iter().zip(&self.rows).map(|((l, v), r)| if self.custom { json!([l, v, r.span, r.big, r.rows]) } else { json!([l, v]) }).collect();
            if self.changed() {
                app.tb_edit = None;
                let mut q = json!({"fields": json, "on": true});
                if !self.custom {
                    q["autoLayout"] = json!(true);
                }
                app.set_paper(json!({ "titleBlock": q }));
            }
            app.tb_sel = self.sel;
            return false;
        }
        !r.cancel
    }
}

/// Kasten in voller Breite mit Bezeichnungen und Inhalten; gibt das angeklickte Feld zurück.
fn preview(ui: &mut Ui, k: &ribbon::Tok, tb: &TitleBlock, sel: Option<usize>) -> Option<usize> {
    let wpt = tb.box_mm() * crate::page::MM_TO_PT;
    let (_, hpt) = tb.size_in(wpt);
    let w = ui.available_width().min(790.0);
    let s = w / wpt.max(1.0);
    let h = (hpt * s).clamp(30.0, 170.0);
    let sy = h / hpt.max(1.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, Color32::WHITE);
    let ink = Color32::from_gray(40);
    let (_, cells) = tb.cells_in((0.0, 0.0, wpt, hpt));
    let mut hit = None;
    for c in &cells {
        let r = Rect::from_min_size(rect.min + vec2(c.x * s, c.y * sy), vec2(c.w * s, c.h * sy));
        if sel == Some(c.field) {
            p.rect_filled(r.shrink(1.0), 0.0, Color32::from_rgb(0xDE, 0xEC, 0xF9));
        }
        p.rect_stroke(r, 0.0, Stroke::new(0.8, Color32::from_gray(150)), StrokeKind::Middle);
        let (l, v) = &tb.fields[c.field];
        let clip = p.with_clip_rect(r.shrink(2.0));
        clip.text(r.left_top() + vec2(4.0, 3.0), Align2::LEFT_TOP, tr_dyn(l), FontId::proportional(9.5), Color32::from_gray(110));
        clip.text(pos2(r.left() + 4.0, r.bottom() - 4.0), Align2::LEFT_BOTTOM, v, FontId::proportional(if c.big { 15.0 } else { 11.5 }), ink);
        if resp.clicked() && resp.interact_pointer_pos().is_some_and(|q| r.contains(q)) {
            hit = Some(c.field);
        }
    }
    p.rect_stroke(rect, 0.0, Stroke::new(1.5, ink), StrokeKind::Middle);
    if let Some(i) = sel.filter(|&i| cells.iter().any(|c| c.field == i)) {
        for c in cells.iter().filter(|c| c.field == i) {
            let r = Rect::from_min_size(rect.min + vec2(c.x * s, c.y * sy), vec2(c.w * s, c.h * sy));
            p.rect_stroke(r, 0.0, Stroke::new(2.0, k.accent), StrokeKind::Inside);
        }
    }
    hit
}
