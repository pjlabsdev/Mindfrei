//! Farbmenü (Raster wie in Word) und das Farbrad am Ende einer Reihe von Farbfeldern.

use super::*;

/// Kantenlänge eines Felds und Abstand
const TILE: f32 = 18.0;
const GAP: f32 = 4.0;
const COLS: usize = 10;

/// Standardfarben: kräftige Grundfarben unabhängig vom Design
pub(super) const STANDARD: [&str; COLS] = ["#c00000", "#ff0000", "#ffc000", "#ffff00", "#92d050", "#00b050", "#00b0f0", "#0070c0", "#002060", "#7030a0"];

/// Was das Farbmenü außer Farben anbietet.
#[derive(Clone, Copy, Default)]
pub(in crate::app) struct MenuOpts {
    /// Beschriftung für „Farbe aus dem Design“ (deutscher Schlüssel)
    pub auto: Option<&'static str>,
    pub none: bool,
}

/// Quadratisches Farbfeld; `tip` ist schon übersetzt.
pub(super) fn tile(ui: &mut Ui, c: Color32, selected: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(TILE, TILE), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 2.0, c);
    let line = if selected || resp.hovered() { Stroke::new(2.0, ui.visuals().selection.stroke.color) } else { Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.5)) };
    p.rect_stroke(rect, 2.0, line, egui::StrokeKind::Outside);
    resp.on_hover_text(tip)
}

/// Reihe von Farbfeldern (Farbe, Hinweis); gibt die angeklickte Farbe zurück.
pub(super) fn tiles(ui: &mut Ui, list: &[(String, String)], current: Option<&str>) -> Option<String> {
    let mut hit = None;
    for row in list.chunks(COLS) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (hex, tip) in row {
                let c = parse_hex(hex).unwrap_or(Color32::GRAY);
                if tile(ui, c, same_color(current, hex), tip).clicked() {
                    hit = Some(hex.clone());
                }
            }
        });
    }
    hit
}

pub(super) fn plain(list: &[String]) -> Vec<(String, String)> {
    list.iter().map(|c| (c.clone(), c.clone())).collect()
}

/// `f` > 0 heller (Richtung Weiß), `f` < 0 dunkler (Richtung Schwarz).
fn shade(c: Color32, f: f32) -> Color32 {
    let to = if f > 0.0 { 255.0 } else { 0.0 };
    let m = |x: u8| (x as f32 + (to - x as f32) * f.abs()).round() as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

/// Papier, Text und die ersten acht Astfarben des Designs.
pub(super) fn design_row(t: &Theme) -> Vec<Color32> {
    let mut v = vec![t.background, t.text];
    v.extend(t.branches.iter().copied().cycle().take(COLS - 2));
    v
}

fn head(ui: &mut Ui, text: &str) {
    ui.add_space(3.0);
    ui.label(RichText::new(tr(text)).small().weak());
}

/// Rundes Feld mit Farbkreis: „Weitere Farben …“ am Ende einer Reihe. Ist gerade eine Farbe
/// gewählt, die in der Reihe fehlt, steht sie in der Mitte (`own`).
pub(in crate::app) fn wheel(ui: &mut Ui, own: Option<Color32>) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    let c = rect.center();
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, Color32::WHITE);
    const N: u32 = 24;
    for i in 0..=N {
        let a = i as f32 / N as f32;
        let [r, g, b] = picker::hsv_to_rgb([a, 1.0, 0.95]);
        mesh.colored_vertex(c + 8.0 * egui::Vec2::angled(a * std::f32::consts::TAU), Color32::from_rgb(r, g, b));
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    let p = ui.painter();
    p.add(egui::Shape::mesh(mesh));
    let line = ui.visuals().selection.stroke.color;
    if let Some(own) = own {
        p.circle(c, 5.0, own, Stroke::new(1.0, Color32::WHITE));
        p.circle_stroke(c, 10.0, Stroke::new(2.0, line));
    } else if resp.hovered() {
        p.circle_stroke(c, 9.5, Stroke::new(1.0, line));
    }
    resp.on_hover_text(tr("Weitere Farben …"))
}

impl Mindfrei {
    /// Raster mit allen schnell erreichbaren Farben; gibt die Wahl zurück.
    pub(in crate::app) fn color_grid(&mut self, ui: &mut Ui, current: Option<&str>, opts: MenuOpts) -> Option<Pick> {
        let mut pick = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = GAP;
            if let Some(l) = opts.auto {
                if ui.selectable_label(current.is_none(), tr(l)).clicked() {
                    pick = Some(Pick::Auto);
                }
            }
            if opts.none && ui.selectable_label(theme::is_no_color(current), tr("Keine Farbe")).clicked() {
                pick = Some(Pick::NoColor);
            }
            head(ui, "Designfarben");
            let row = design_row(self.theme());
            for f in [0.0, 0.8, 0.6, 0.4, -0.25, -0.5] {
                let r: Vec<String> = row.iter().map(|&c| to_hex(shade(c, f))).collect();
                if let Some(c) = tiles(ui, &plain(&r), current) {
                    pick = Some(Pick::Color(c));
                }
            }
            head(ui, "Standardfarben");
            if let Some(c) = tiles(ui, &plain(&STANDARD.map(String::from)), current) {
                pick = Some(Pick::Color(c));
            }
            if !self.recent_colors.is_empty() {
                head(ui, "Zuletzt verwendet");
                if let Some(c) = tiles(ui, &plain(&self.recent_colors), current) {
                    pick = Some(Pick::Color(c));
                }
            }
            let own = self.own_colors(ui.ctx());
            if !own.is_empty() {
                head(ui, "Eigene Farben");
                let list: Vec<(String, String)> = own.into_iter().map(|c| (c.color.clone(), format!("{} ({})", c.name, c.color))).collect();
                // viele eigene Farben: rollen statt das Menü aus dem Fenster wachsen zu lassen
                egui::ScrollArea::vertical().id_salt("pj_own_colors").max_height(6.0 * (TILE + GAP)).show(ui, |ui| {
                    if let Some(c) = tiles(ui, &list, current) {
                        pick = Some(Pick::Color(c));
                    }
                });
            }
            ui.add_space(2.0);
            if ui.button(tr("Weitere Farben …")).clicked() {
                pick = Some(Pick::More);
            }
        });
        pick
    }

    /// Farbrad mit Farbmenü darunter, für Reihen von Farbfeldern. `quick` sind die Farben der
    /// Reihe: eine andere gewählte Farbe zeigt das Rad in der Mitte.
    pub(in crate::app) fn color_wheel(&mut self, ui: &mut Ui, target: ColorTarget, current: Option<&str>, quick: &[&str], opts: MenuOpts) {
        let own = current.filter(|c| !quick.iter().any(|q| q.eq_ignore_ascii_case(c))).and_then(parse_hex);
        let r = wheel(ui, own);
        egui::Popup::menu(&r).show(|ui| self.color_menu(ui, target, current, opts));
    }

    /// Farbrad für die Farbe des Hauptasts `branch`.
    pub(in crate::app) fn branch_wheel(&mut self, ui: &mut Ui, branch: NodeId) {
        let cur = self.s.map.nodes[branch].color.clone();
        let quick: Vec<String> = self.theme().branches.iter().map(|&c| to_hex(c)).collect();
        let quick: Vec<&str> = quick.iter().map(String::as_str).collect();
        self.color_wheel(ui, ColorTarget::Exec("format.branchColor", "color", json!({"id": branch})), cur.as_deref(), &quick, MenuOpts { auto: Some("Automatisch"), none: true });
    }

    /// Wie [`Self::color_wheel`], öffnet aber gleich das Fenster (in Menüs, die sich beim
    /// Öffnen eines zweiten Menüs schließen würden).
    pub(in crate::app) fn color_wheel_window(&mut self, ui: &mut Ui, target: ColorTarget, current: Option<&str>, quick: &[&str]) {
        let own = current.filter(|c| !quick.iter().any(|q| q.eq_ignore_ascii_case(c))).and_then(parse_hex);
        if wheel(ui, own).clicked() {
            self.open_colors(target, current);
            ui.close();
        }
    }
}
