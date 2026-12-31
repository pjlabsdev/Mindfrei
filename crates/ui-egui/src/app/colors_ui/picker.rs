//! Fenster „Farben“: Farbfeld (Sättigung × Helligkeit) mit Farbtonleiste, Zahlenfelder für HSB
//! und RGB, Hex-Wert, bisherige und neue Farbe, eigene Farben mit Namen.

use super::menu::{design_row, plain, tiles, STANDARD};
use super::*;
use crate::app::dialog::{Dialog, Role};

const FIELD: Vec2 = vec2(236.0, 200.0);
const NAME_ID: &str = "pj_color_name";

/// RGB → Farbton, Sättigung, Helligkeit (je 0–1), auf den Bildschirmwerten wie in Bildbearbeitungen.
pub(super) fn rgb_to_hsv(rgb: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = rgb.map(|v| v as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    [h, if max == 0.0 { 0.0 } else { d / max }, max]
}

pub(super) fn hsv_to_rgb([h, s, v]: [f32; 3]) -> [u8; 3] {
    let f = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round().clamp(0.0, 255.0) as u8
    };
    [f(5.0), f(3.0), f(1.0)]
}

fn col([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub(in crate::app) struct ColorDlg {
    target: ColorTarget,
    old: Option<Color32>,
    pub(super) rgb: [u8; 3],
    /// bleibt bei Grau und Schwarz stehen, wo RGB keinen Farbton mehr kennt
    pub(super) hsv: [f32; 3],
    /// Text im Hex-Feld (darf beim Tippen unvollständig sein)
    hex: String,
    pub(super) name: String,
    /// angeklickte eigene Farbe
    pub(super) sel: Option<String>,
    msg: Option<String>,
}

impl ColorDlg {
    pub(super) fn new(target: ColorTarget, old: Option<Color32>) -> Self {
        let c = old.unwrap_or(Color32::from_rgb(0x2f, 0x6d, 0xb5));
        let rgb = [c.r(), c.g(), c.b()];
        ColorDlg { target, old, rgb, hsv: rgb_to_hsv(rgb), hex: to_hex(c), name: String::new(), sel: None, msg: None }
    }

    pub(in crate::app) fn for_cells(&self) -> bool {
        self.target == ColorTarget::Cells
    }

    pub(in crate::app) fn for_details(&self) -> bool {
        matches!(self.target, ColorTarget::Details)
    }

    pub(super) fn set_rgb(&mut self, rgb: [u8; 3]) {
        let [h, s, v] = rgb_to_hsv(rgb);
        // Grau hat keinen Farbton, Schwarz keine Sättigung: die letzten behalten
        self.hsv = [if s == 0.0 { self.hsv[0] } else { h }, if v == 0.0 { self.hsv[1] } else { s }, v];
        self.rgb = rgb;
        self.hex = to_hex(col(rgb));
    }

    fn set_hsv(&mut self, hsv: [f32; 3]) {
        self.hsv = hsv.map(|v| v.clamp(0.0, 1.0));
        self.rgb = hsv_to_rgb(self.hsv);
        self.hex = to_hex(col(self.rgb));
    }

    fn set_hex(&mut self, hex: &str) {
        if let Some(c) = parse_hex(hex) {
            self.set_rgb([c.r(), c.g(), c.b()]);
        }
    }

    /// Feld Sättigung (waagrecht) × Helligkeit (senkrecht) und Leiste für den Farbton.
    fn field(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (r, mut resp) = ui.allocate_exact_size(FIELD, Sense::click_and_drag());
            if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() || resp.clicked()) {
                self.set_hsv([self.hsv[0], (p.x - r.left()) / r.width(), 1.0 - (p.y - r.top()) / r.height()]);
                resp.mark_changed();
            }
            resp.widget_info(|| egui::WidgetInfo::slider(true, f64::from(self.hsv[1] * 100.0), tr("Sättigung und Helligkeit")));
            let h = self.hsv[0];
            const N: u32 = 24;
            let mut m = egui::Mesh::default();
            for y in 0..=N {
                for x in 0..=N {
                    let (fx, fy) = (x as f32 / N as f32, y as f32 / N as f32);
                    m.colored_vertex(pos2(r.left() + fx * r.width(), r.top() + fy * r.height()), col(hsv_to_rgb([h, fx, 1.0 - fy])));
                    if x < N && y < N {
                        let i = y * (N + 1) + x;
                        m.add_triangle(i, i + 1, i + N + 1);
                        m.add_triangle(i + 1, i + N + 2, i + N + 1);
                    }
                }
            }
            ui.painter().add(egui::Shape::mesh(m));
            let at = pos2(r.left() + self.hsv[1] * r.width(), r.top() + (1.0 - self.hsv[2]) * r.height());
            let p = ui.painter().with_clip_rect(r.expand(7.0));
            p.circle_stroke(at, 6.0, Stroke::new(3.0, Color32::from_black_alpha(160)));
            p.circle_stroke(at, 6.0, Stroke::new(1.5, Color32::WHITE));

            let (r, mut resp) = ui.allocate_exact_size(vec2(20.0, FIELD.y), Sense::click_and_drag());
            if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() || resp.clicked()) {
                // unten endet die Leiste knapp vor 360° (= 0°), damit der Griff nicht nach oben springt
                let h = ((p.y - r.top()) / r.height()).clamp(0.0, 0.9999);
                self.set_hsv([h, self.hsv[1], self.hsv[2]]);
                resp.mark_changed();
            }
            resp.widget_info(|| egui::WidgetInfo::slider(true, f64::from(self.hsv[0] * 360.0), tr("Farbton")));
            let mut m = egui::Mesh::default();
            for i in 0..=36u32 {
                let f = i as f32 / 36.0;
                let c = col(hsv_to_rgb([f, 1.0, 1.0]));
                let y = r.top() + f * r.height();
                m.colored_vertex(pos2(r.left(), y), c);
                m.colored_vertex(pos2(r.right(), y), c);
                if i > 0 {
                    let k = 2 * i;
                    m.add_triangle(k - 2, k - 1, k);
                    m.add_triangle(k - 1, k + 1, k);
                }
            }
            ui.painter().add(egui::Shape::mesh(m));
            let y = r.top() + self.hsv[0] * r.height();
            let bar = Rect::from_center_size(pos2(r.center().x, y), vec2(r.width() + 6.0, 6.0));
            ui.painter().rect_stroke(bar, 2.0, Stroke::new(3.0, Color32::from_black_alpha(160)), egui::StrokeKind::Middle);
            ui.painter().rect_stroke(bar, 2.0, Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Middle);
        });
    }

    /// Knopf für die Pipette; wahr, wenn er gedrückt wurde.
    fn values(&mut self, ui: &mut Ui) -> bool {
        ui.vertical(|ui| {
            self.numbers(ui);
            ui.add_space(6.0);
            ui.button(tr("Pipette")).tip(tr("Eine Farbe von irgendwo auf dem Bildschirm übernehmen")).clicked()
        })
        .inner
    }

    /// Neue und bisherige Farbe übereinander, daneben die Zahlenfelder.
    fn numbers(&mut self, ui: &mut Ui) {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(64.0, 56.0), Sense::click());
                let (top, bottom) = r.split_top_bottom_at_fraction(0.5);
                let p = ui.painter();
                p.rect_filled(top, 0.0, col(self.rgb));
                p.rect_filled(bottom, 0.0, self.old.unwrap_or(ui.visuals().extreme_bg_color));
                p.rect_stroke(r, 0.0, Stroke::new(1.0, ui.visuals().weak_text_color()), egui::StrokeKind::Outside);
                if let (true, Some(o)) = (resp.clicked(), self.old) {
                    self.set_rgb([o.r(), o.g(), o.b()]);
                }
                resp.tip_icon(tr("Oben die neue, unten die bisherige Farbe. Ein Klick stellt die bisherige wieder her."));
                ui.vertical(|ui| {
                    ui.add_space(6.0);
                    ui.label(tr("Neu"));
                    ui.add_space(6.0);
                    ui.label(tr("Bisher"));
                });
            });
            ui.add_space(6.0);
            egui::Grid::new("pj_color_values").num_columns(4).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
                let hsv_parts = [("Farbton", 360.0, "°"), ("Sättigung", 100.0, " %"), ("Helligkeit", 100.0, " %")];
                for (i, (name, max, unit)) in hsv_parts.into_iter().enumerate() {
                    ui.label(tr(name));
                    let mut v = (self.hsv[i] * max).round();
                    let moved = crate::app::syslook::arrow_keys(ui, &mut v, 1.0, 0.0..=max as f64);
                    if crate::app::syslook::typed(ui, &mut v, |v| egui::DragValue::new(v).range(0.0..=max).max_decimals(0).suffix(unit)).changed() || moved {
                        let mut h = self.hsv;
                        h[i] = v / max;
                        self.set_hsv(h);
                    }
                    ui.label(tr(["Rot", "Grün", "Blau"][i]));
                    let mut c = self.rgb;
                    let moved = crate::app::syslook::arrow_keys(ui, &mut c[i], 1.0, 0.0..=255.0);
                    if crate::app::syslook::typed(ui, &mut c[i], |v| egui::DragValue::new(v).range(0..=255)).changed() || moved {
                        self.set_rgb(c);
                    }
                    ui.end_row();
                }
            });
            // nicht im Raster: dort bekäme das Feld nur die Breite der Zahlenfelder
            ui.add_space(6.0);
            crate::app::syslook::field_row(ui, |ui| {
                ui.label(tr("Hex"));
                let r = ui.add(egui::TextEdit::singleline(&mut self.hex).desired_width(72.0).char_limit(7));
                if r.changed() {
                    let typed = self.hex.clone();
                    self.set_hex(&typed);
                    // das Getippte stehen lassen, nicht mitten in der Eingabe umschreiben
                    self.hex = typed;
                } else if !r.has_focus() {
                    self.hex = to_hex(col(self.rgb));
                }
            });
        });
    }

    fn quick(&mut self, ui: &mut Ui, label: &str, list: &[String]) {
        ui.label(RichText::new(tr(label)).small().weak());
        let cur = to_hex(col(self.rgb));
        if let Some(c) = tiles(ui, &plain(list), Some(&cur)) {
            self.set_hex(&c);
        }
    }

    /// Eigene Farben: anklicken übernimmt, darunter speichern, umbenennen, löschen.
    fn own(&mut self, app: &mut Mindfrei, ui: &mut Ui) {
        let list = app.own_colors(ui.ctx());
        ui.label(crate::app::dialog::lead(ui, tr("Eigene Farben")));
        if list.is_empty() {
            crate::app::dialog::hint(ui, tr("Noch keine. Farbe einstellen, benennen und speichern: Sie steht dann in jeder Farbauswahl."));
        } else {
            egui::ScrollArea::vertical().id_salt("pj_color_own").max_height(84.0).auto_shrink([false, true]).follow(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    for c in &list {
                        if chip(ui, c, self.sel.as_ref() == Some(&c.name)).clicked() {
                            self.set_hex(&c.color);
                            self.sel = Some(c.name.clone());
                            self.name = c.name.clone();
                            self.msg = None;
                        }
                    }
                });
            });
        }
        ui.add_space(4.0);
        crate::app::syslook::field_row(ui, |ui| {
            ui.label(tr("Name"));
            let hint = free_name(&list);
            let r = ui.add(egui::TextEdit::singleline(&mut self.name).id(egui::Id::unique(NAME_ID)).hint_text(hint.as_str()).desired_width(170.0).char_limit(colors::MAX_NAME));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let name = if self.name.trim().is_empty() { hint } else { self.name.trim().to_string() };
            let color = to_hex(col(self.rgb));
            let known = list.iter().find(|c| c.name.to_lowercase() == name.to_lowercase());
            let (label, tip) = match known {
                Some(_) => ("Ersetzen", "Die Farbe mit diesem Namen durch die eingestellte ersetzen"),
                None => ("Speichern", "Eingestellte Farbe unter diesem Namen als Vorlage speichern"),
            };
            let can = known.is_none_or(|c| c.color != color);
            // Eingabetaste legt nur Neues an; Ersetzen braucht den Klick
            if ui.button_if(gate(can, "Diese Farbe ist unter dem Namen schon gespeichert"), label).tip(tr(tip)).clicked() || (enter && known.is_none()) {
                let r = app.color_cmd("color.save", json!({"name": name, "color": color, "replace": known.is_some()}));
                self.done(r, Some(name.clone()));
            }
            if let Some(sel) = self.sel.clone() {
                if ui.button_if(gate(name != sel, "Zuerst einen neuen Namen eingeben"), "Umbenennen").clicked() {
                    let r = app.color_cmd("color.rename", json!({"name": sel, "to": name}));
                    self.done(r, Some(name.clone()));
                }
                if ui.button(tr("Löschen")).clicked() {
                    // Farbe und Name bleiben stehen: „Speichern“ holt sie zurück
                    let r = app.color_cmd("color.delete", json!({"name": sel}));
                    self.done(r, None);
                }
            }
        });
        if let Some(m) = &self.msg {
            ui.colored_label(ui.visuals().warn_fg_color, m);
        }
    }

    fn done(&mut self, r: Result<Json, String>, sel: Option<String>) {
        match r {
            Ok(v) => {
                self.msg = None;
                self.sel = sel.map(|s| v["name"].as_str().map_or(s, str::to_string));
                if let Some(s) = &self.sel {
                    self.name = s.clone();
                }
            }
            Err(e) => self.msg = Some(tr_dyn(&e)),
        }
    }
}

/// Erster freier Name „Farbe 1“, „Farbe 2“ …
pub(super) fn free_name(list: &[SavedColor]) -> String {
    (1..=list.len() + 1).map(|n| trf("Farbe {}", &[&n])).find(|n| !list.iter().any(|c| c.name.to_lowercase() == n.to_lowercase())).unwrap_or_default()
}

/// Eigene Farbe mit Namen.
fn chip(ui: &mut Ui, c: &SavedColor, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(148.0, 24.0), Sense::click());
    let k = ribbon::Tok::palette(ui.visuals().dark_mode);
    ribbon::paint_fill(ui, rect, 4.0, &resp, &k, on, true);
    let sq = Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(16.0, 16.0));
    let p = ui.painter();
    p.rect_filled(sq, 2.0, parse_hex(&c.color).unwrap_or(Color32::GRAY));
    p.rect_stroke(sq, 2.0, Stroke::new(1.0, k.input_border), egui::StrokeKind::Outside);
    let mut job = egui::text::LayoutJob::simple_singleline(c.name.clone(), FontId::proportional(12.5), k.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 32.0);
    let g = p.layout_job(job);
    p.galley(pos2(rect.left() + 26.0, rect.center().y - g.size().y / 2.0), g, k.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &c.name));
    resp.tip_icon(format!("{} ({})", c.name, c.color))
}

impl Mindfrei {
    /// Farbe der Pipette ins offene Fenster.
    pub(in crate::app) fn color_from_screen(&mut self, rgb: [u8; 3]) {
        if let Some(d) = &mut self.color_dlg {
            d.set_rgb(rgb);
        }
    }

    pub(in crate::app) fn color_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.color_dlg.take() else { return };
        // Tabelle nicht mehr ausgewählt oder Fenster dahinter zu: nichts mehr zu färben
        if d.for_cells() && self.table_target().is_none() || d.for_details() && self.details.is_none() {
            return;
        }
        let mut dlg = Dialog::new(tr("Farben")).id("farben").width(520.0).button("OK", Role::Default).button("Abbrechen", Role::Cancel);
        if d.for_details() {
            dlg = dlg.above();
        }
        // im Namensfeld speichert die Eingabetaste die Vorlage, statt das Fenster zu schließen
        if ctx.memory(|m| m.has_focus(egui::Id::unique(NAME_ID))) {
            dlg = dlg.no_enter();
        }
        let r = dlg.show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                d.field(ui);
                ui.add_space(8.0);
                if d.values(ui) {
                    self.pick_from_screen(d.target.clone(), true);
                }
            });
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    let row: Vec<String> = design_row(self.theme()).into_iter().map(to_hex).collect();
                    d.quick(ui, "Designfarben", &row);
                    d.quick(ui, "Standardfarben", &STANDARD.map(String::from));
                });
                ui.add_space(24.0);
                if !self.recent_colors.is_empty() {
                    ui.vertical(|ui| d.quick(ui, "Zuletzt verwendet", &self.recent_colors));
                }
            });
            ui.add_space(6.0);
            ui.separator();
            d.own(self, ui);
        });
        if r.is("OK") {
            let hex = to_hex(col(d.rgb));
            self.remember_color(&hex);
            self.apply_color(d.target, Some(&hex));
        } else if !r.cancel {
            self.color_dlg = Some(d);
        }
    }
}
