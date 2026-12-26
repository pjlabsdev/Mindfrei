//! Farbmenü (Raster wie in Word) und das Farbrad am Ende einer Reihe von Farbfeldern.

use super::*;
use crate::app::icons::Icon;
use crate::app::syslook::{color_choice, icon_item};

/// Kantenlänge eines Felds und Abstand
const TILE: f32 = 16.0;
const GAP: f32 = 5.0;
const COLS: usize = 10;
const INSET: f32 = 6.0;
thread_local! {
    /// Farbe unter dem Zeiger, für die Vorschau an der Map
    static OVER: std::cell::RefCell<Option<Pick>> = const { std::cell::RefCell::new(None) };
}

/// Wahl, über der im zuletzt gezeichneten Farbmenü der Zeiger steht.
pub(super) fn color_over() -> Option<Pick> {
    OVER.take()
}

const GRID_W: f32 = COLS as f32 * (TILE + GAP) - GAP + 2.0 * INSET;

/// Standardfarben: kräftige Grundfarben unabhängig vom Design
pub(super) const STANDARD: [&str; COLS] = ["#c00000", "#ff0000", "#ffc000", "#ffff00", "#92d050", "#00b050", "#00b0f0", "#0070c0", "#002060", "#7030a0"];

/// Was das Farbmenü außer Farben anbietet.
#[derive(Clone, Copy, Default)]
pub(in crate::app) struct MenuOpts {
    /// Beschriftung für „Farbe aus dem Design“ (deutscher Schlüssel)
    pub auto: Option<&'static str>,
    pub none: bool,
    /// Farben der Seite: dazu Papiertöne und „Fülleffekte …“
    pub page: bool,
}

/// Helle Papiertöne, dazu Schwarz und Nachtblau
const PAPER: [(&str, &str); COLS] = [
    ("#ffffff", "Weiß"),
    ("#fffdf5", "Naturweiß"),
    ("#fdf6e3", "Creme"),
    ("#f6f1e8", "Sand"),
    ("#fff9c4", "Hellgelb"),
    ("#fdeaea", "Rosé"),
    ("#eef6f8", "Hellblau"),
    ("#edf7ed", "Hellgrün"),
    ("#1e1f22", "Schwarz"),
    ("#0d1b2a", "Nachtblau"),
];

/// Quadratisches Farbfeld wie in Word: dünner grauer Rand, unter dem Zeiger und gewählt orange
/// umrandet. `tip` ist schon übersetzt.
pub(super) fn tile(ui: &mut Ui, c: Color32, selected: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(TILE, TILE), Sense::click());
    let inside = egui::StrokeKind::Inside;
    let p = ui.painter();
    p.rect(rect, 0.0, c, Stroke::new(1.0, Color32::from_gray(if ui.visuals().dark_mode { 96 } else { 200 })), inside);
    if selected || resp.hovered() {
        p.rect_stroke(rect, 0.0, Stroke::new(1.5, if selected { Color32::from_rgb(0xe8, 0x59, 0x1a) } else { Color32::from_rgb(0xf2, 0x94, 0x36) }), inside);
        p.rect_stroke(rect.shrink(1.5), 0.0, Stroke::new(1.0, Color32::from_rgb(0xff, 0xe8, 0xc2)), inside);
    }
    resp.tip_icon(tip)
}

/// Reihe von Farbfeldern (Farbe, Hinweis); gibt die angeklickte Farbe zurück.
pub(super) fn tiles(ui: &mut Ui, list: &[(String, String)], current: Option<&str>) -> Option<String> {
    let mut hit = None;
    for row in list.chunks(COLS) {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), TILE), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            ui.set_height(TILE);
            for (hex, tip) in row {
                let c = parse_hex(hex).unwrap_or(Color32::GRAY);
                let r = tile(ui, c, same_color(current, hex), tip);
                if r.hovered() {
                    OVER.set(Some(Pick::Color(hex.clone())));
                }
                if r.clicked() {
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

/// Graues Band mit der Überschrift eines Abschnitts.
fn head(ui: &mut Ui, text: &str) {
    ui.add_space(2.0);
    let (r, _) = ui.allocate_exact_size(vec2(GRID_W, 20.0), Sense::hover());
    let k = ribbon::Tok::palette(ui.visuals().dark_mode);
    ui.painter().rect_filled(r, 2.0, if k.dark { Color32::from_gray(58) } else { Color32::from_gray(238) });
    ui.painter().text(r.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, tr(text), egui::FontId::new(12.0, draw::ui_bold()), k.text);
    ui.add_space(2.0);
}

/// Felder eingerückt unter das Band setzen.
fn inset<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(INSET);
        ui.vertical(add).inner
    })
    .inner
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
    resp.tip_icon(tr("Weitere Farben …"))
}

impl Mindfrei {
    /// Raster mit allen schnell erreichbaren Farben; gibt die Wahl zurück.
    pub(in crate::app) fn color_grid(&mut self, ui: &mut Ui, current: Option<&str>, opts: MenuOpts) -> Option<Pick> {
        let mut pick = None;
        OVER.set(None);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = GAP;
            if let Some(l) = opts.auto {
                let r = color_choice(ui, None, l, current.is_none());
                if r.hovered() {
                    OVER.set(Some(Pick::Auto));
                }
                if r.clicked() {
                    pick = Some(Pick::Auto);
                }
            }
            head(ui, "Designfarben");
            let row = design_row(self.theme());
            let shades = |f: f32| plain(&row.iter().map(|&c| to_hex(shade(c, f))).collect::<Vec<_>>());
            inset(ui, |ui| {
                let mut hit = tiles(ui, &shades(0.0), current);
                // die Abstufungen stehen wie in Word ohne Lücke untereinander
                ui.spacing_mut().item_spacing.y = 0.0;
                for f in [0.8, 0.6, 0.4, -0.25, -0.5] {
                    hit = tiles(ui, &shades(f), current).or(hit);
                }
                pick = hit.map(Pick::Color).or(pick.take());
            });
            let mut section = |ui: &mut Ui, title: &str, list: &[(String, String)]| {
                head(ui, title);
                if let Some(c) = inset(ui, |ui| tiles(ui, list, current)) {
                    pick = Some(Pick::Color(c));
                }
            };
            section(ui, "Standardfarben", &plain(&STANDARD.map(String::from)));
            if opts.page {
                section(ui, "Papiertöne", &PAPER.map(|(c, name)| (c.to_string(), tr(name).to_string())));
            }
            if !self.recent_colors.is_empty() {
                section(ui, "Zuletzt verwendet", &plain(&self.recent_colors));
            }
            let own = self.own_colors(ui.ctx());
            if !own.is_empty() {
                head(ui, "Eigene Farben");
                let list: Vec<(String, String)> = own.into_iter().map(|c| (c.color.clone(), format!("{} ({})", c.name, c.color))).collect();
                // viele eigene Farben: rollen statt das Menü aus dem Fenster wachsen zu lassen
                egui::ScrollArea::vertical().id_salt("pj_own_colors").max_height(6.0 * (TILE + GAP)).show(ui, |ui| {
                    if let Some(c) = inset(ui, |ui| tiles(ui, &list, current)) {
                        pick = Some(Pick::Color(c));
                    }
                });
            }
            ui.add_space(2.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            if opts.none {
                let r = color_choice(ui, Some(theme::NO_COLOR), "Keine Farbe", theme::is_no_color(current));
                let r = if opts.page { r.tip(tr("Durchsichtig: Bild-Export ohne Hintergrundfläche")) } else { r };
                if r.hovered() {
                    OVER.set(Some(Pick::NoColor));
                }
                if r.clicked() {
                    pick = Some(Pick::NoColor);
                }
            }
            if icon_item(ui, Icon::Eyedropper, "Pipette", true).tip(tr("Eine Farbe von irgendwo auf dem Bildschirm übernehmen")).clicked() {
                pick = Some(Pick::Dropper);
            }
            if icon_item(ui, Icon::MoreColors, "Weitere Farben …", true).clicked() {
                pick = Some(Pick::More);
            }
            if opts.page && icon_item(ui, Icon::FillEffects, "Fülleffekte …", true).clicked() {
                self.run("dialog.fillEffects");
                ui.close();
            }
        });
        pick
    }

    /// Farbrad mit Farbmenü darunter, für Reihen von Farbfeldern. `quick` sind die Farben der
    /// Reihe: eine andere gewählte Farbe zeigt das Rad in der Mitte.
    pub(in crate::app) fn color_wheel(&mut self, ui: &mut Ui, target: ColorTarget, current: Option<&str>, quick: &[&str], opts: MenuOpts) {
        let own = current.filter(|c| !quick.iter().any(|q| q.eq_ignore_ascii_case(c))).and_then(parse_hex);
        let r = wheel(ui, own);
        crate::app::syslook::popup(&r).show(|ui| self.color_menu(ui, target, current, opts));
    }

    /// Farbrad für die Farbe des Hauptasts `branch`.
    pub(in crate::app) fn branch_wheel(&mut self, ui: &mut Ui, branch: NodeId) {
        let cur = self.s.map.nodes[branch].color.clone();
        let quick: Vec<String> = self.branch_choices().into_iter().map(to_hex).collect();
        let quick: Vec<&str> = quick.iter().map(String::as_str).collect();
        self.color_wheel(ui, ColorTarget::Sel("format.branchColor", "color"), cur.as_deref(), &quick, MenuOpts { auto: Some("Automatisch"), none: true, ..Default::default() });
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
