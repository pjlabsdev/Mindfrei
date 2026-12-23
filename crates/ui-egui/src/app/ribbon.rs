//! Menüband im Stil von Microsoft Office.
//!
//! Aufbau nach dem Vorbild von GridCraft (github.com/storytold/gridcraft, MIT/Apache-2.0):
//! Registerzeile mit Akzent-Unterstrich, darunter eine abgerundete Karte mit Gruppen aus
//! großen und kleinen Schaltflächen und dem Gruppennamen am unteren Rand.

use super::icons::{self, Icon};
use super::draw;
use super::colors_ui::{ColorTarget, MenuOpts};
use crate::model::{LineStyle, Shape};
use super::keytips;
use super::*;
use egui::{Align, Layout, RichText, Ui};

mod bar;
mod buttons_map;
mod buttons_picture;
mod buttons_text;
mod tabs;
mod tab_start;
mod tab_insert;
mod tab_design;
mod page_buttons;
mod title_block;
mod tab_page;
mod tab_grid;
mod galleries;
mod layout_gallery;
mod tab_view;
mod controls;
mod tab_line;
mod tab_picture;
mod tab_review;
mod font_picker;
mod style_gallery;
pub use bar::*;
pub(in crate::app) use buttons_map::*;
pub(in crate::app) use buttons_picture::*;
pub(in crate::app) use buttons_text::*;
pub(in crate::app) use tab_line::{line_color_button, line_shape_button, line_width_button, LINE_DASHES, LINE_SHAPES, LINE_WIDTHS};
use tabs::*;
use tab_start::*;
pub use tab_insert::*;
use tab_design::*;
use page_buttons::*;
pub(in crate::app) use page_buttons::{band_button, scale_picker};
use title_block::*;
pub(in crate::app) use title_block::{all_templates_menu, frame_button};
pub(in crate::app) use tab_page::{behaviour_button, color_button, margins_button, size_button};
pub(in crate::app) use page_buttons::{orientation_button, page_number_button, scale_button};
pub(in crate::app) use tab_picture::style_picture;
use tab_page::*;
use tab_grid::*;
pub(in crate::app) use tab_grid::{grid_anchor_button, grid_color_button, grid_major_button, MAJORS};
pub(in crate::app) use tab_page::{mm_field, mm_text};
use tab_line::*;
use tab_picture::*;
pub(crate) use galleries::*;
pub use layout_gallery::*;
pub use tab_view::*;
use tab_review::*;
use controls::*;
pub(in crate::app) use style_gallery::*;
pub use font_picker::*;

/// Ob die Oberfläche gerade dunkel ist (pro Bild gesetzt).
pub static UI_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Format enthält das Aussehen der ganzen Map (Design, Text, Seite, Seitenhintergrund); das Aussehen
/// der ausgewählten Punkte steht im Kontext-Register Punktformat.
pub const TABS: [&str; 8] = ["Start", "Einfügen", "Format", "Gestalten", "Überprüfen", "Ansicht", "Folien", "Hilfe"];

/// Kontext-Register „Schriftkopf“: steht hinter den festen Registern, nur solange der
/// Schriftkopf gewählt ist (wie die Kopf- und Fußzeilentools in Office).
pub const TB_TAB: usize = TABS.len();

/// Kontext-Register „Punktformat“: Astfarbe, Markierung, Form und Symbole der ausgewählten
/// Punkte (wie „Formformat“ in PowerPoint, solange eine Form ausgewählt ist).
pub const PT_TAB: usize = TABS.len() + 1;

/// Kontext-Register „Bildformat“: Bildbearbeitung, solange ein Punkt mit Bild ausgewählt ist.
pub const IM_TAB: usize = TABS.len() + 2;
/// Kontext-Register „Tabellenentwurf“ und „Tabellenlayout“: solange eine Tabelle ausgewählt ist.
pub const TD_TAB: usize = TABS.len() + 4;
pub const TL_TAB: usize = TABS.len() + 5;
/// Kontext-Register „Linienformat“: solange eine Beziehung ausgewählt ist.
pub const LN_TAB: usize = TABS.len() + 6;
/// Kontext-Register „Raster“: öffnet sich beim Einschalten des Rasters und über „Raster einstellen“.
pub const GR_TAB: usize = TABS.len() + 7;
/// Register „Ansicht“
pub const VIEW_TAB: usize = 5;

/// Name eines Registers, auch der Kontext-Register (deutscher Schlüssel).
#[cfg(test)]
pub fn tab_label(tab: usize) -> &'static str {
    match tab {
        TB_TAB => "Schriftkopf",
        PT_TAB => "Punktformat",
        IM_TAB => "Bildformat",
        TD_TAB => "Tabellenentwurf",
        TL_TAB => "Tabellenlayout",
        PP_TAB => "Papierformat",
        LN_TAB => "Linienformat",
        GR_TAB => "Raster",
        _ => TABS.get(tab).copied().unwrap_or("?"),
    }
}

/// Kontext-Register „Papierformat“: Papier, Ränder, Farbe und Hilfslinien. Öffnet sich
/// über Format › Papier und bleibt, bis man es schließt oder einen Punkt anklickt.
pub const PP_TAB: usize = TABS.len() + 3;

const TAB_ROW: f32 = 34.0;
const CARD: f32 = 104.0;
/// Abstand zwischen Registerzeile und Menüband-Karte
const CARD_GAP: f32 = 6.0;
/// einfarbiger Rand rund um die Karte (links, rechts und unten gleich breit)
const RIM: f32 = 8.0;
const BIG_H: f32 = 70.0;
const SMALL_H: f32 = 23.0;

/// Farben der Bedienoberfläche – die Palette von GridCraft (MIT/Apache-2.0), hell und dunkel,
/// mit Türkis statt Grün als Akzent.
#[derive(Clone, Copy)]
pub struct Tok {
    pub dark: bool,
    pub window: Color32,
    pub card: Color32,
    pub border: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub separator: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub disabled: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub input_bg: Color32,
    pub input_border: Color32,
    pub menu_bg: Color32,
}

impl Tok {
    /// Farben der Oberfläche – hell oder dunkel nach der Einstellung „Dunkelmodus“,
    /// unabhängig vom Farbthema der Map.
    pub fn of(_t: &Theme) -> Self {
        // auf Papier immer hell
        Self::palette(!super::output::on_paper() && UI_DARK.load(std::sync::atomic::Ordering::Relaxed))
    }
    pub fn palette(dark: bool) -> Self {
        let p = |l: u32, d: u32| {
            let v = if dark { d } else { l };
            Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
        };
        let (accent, accent_soft, on_accent) = super::accent::derived(dark).unwrap_or((p(0x00838A, 0x4FD1C5), p(0xDDF4F3, 0x1D3D3B), p(0xFFFFFF, 0x062523)));
        Tok {
            dark,
            window: p(0xF3F3F3, 0x292929),
            card: p(0xFFFFFF, 0x333333),
            border: p(0xE3E3E3, 0x404040),
            hover: p(0xEBEBEB, 0x424242),
            pressed: p(0xDDDDDD, 0x4D4D4D),
            separator: p(0xE0E0E0, 0x484848),
            text: p(0x242424, 0xEEEEEE),
            dim: p(0x616161, 0xB0B0B0),
            disabled: p(0xB0B0B0, 0x707070),
            accent,
            accent_soft,
            on_accent,
            input_bg: p(0xFFFFFF, 0x1F1F1F),
            input_border: p(0xD1D1D1, 0x505050),
            menu_bg: p(0xFFFFFF, 0x303030),
        }
    }
}

// ---------- Bausteine ----------

/// Hintergrund einer Schaltfläche wie in Office: Hover blendet in ~80 ms ein, beim Drücken
/// wird es kurz dunkler, beim Loslassen klingt es wieder ab. `on` = eingerastet.
pub fn button_fill(ui: &Ui, resp: &egui::Response, k: &Tok, on: bool, enabled: bool) -> Color32 {
    let ctx = ui.ctx();
    let hov = motion::flag(ctx, resp.id.with("pj_hover"), enabled && (resp.hovered() || resp.has_focus()), motion::QUICK);
    let prs = motion::flag(ctx, resp.id.with("pj_press"), enabled && resp.is_pointer_button_down_on(), 0.06);
    let set = motion::flag(ctx, resp.id.with("pj_set"), on, motion::QUICK);
    let base = lerp_c(Color32::TRANSPARENT, k.pressed, set);
    let hover = lerp_c(k.hover, mix_c(k.pressed, k.text, 0.06), set);
    let press = mix_c(k.pressed, k.text, 0.08);
    let c = lerp_c(base, hover, hov);
    lerp_c(c, press, prs)
}

fn lerp_c(a: Color32, b: Color32, t: f32) -> Color32 {
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

pub(super) fn mix_c(a: Color32, b: Color32, t: f32) -> Color32 {
    lerp_c(a, b, t)
}

/// Zeichnet den animierten Hintergrund, wenn er nicht durchsichtig ist.
pub fn paint_fill(ui: &Ui, rect: Rect, radius: f32, resp: &egui::Response, k: &Tok, on: bool, enabled: bool) {
    let c = button_fill(ui, resp, k, on, enabled);
    if c.a() > 0 {
        ui.painter().rect_filled(rect, radius, c);
    }
}

/// Kantenlänge der Symbole: das Raster der Symboldateien (20 Einheiten) geht damit bei einfacher und
/// doppelter Auflösung genau in Bildpunkten auf, Linien bleiben scharf (bei 16 pt lagen sie dazwischen).
pub(super) const ICON_SMALL: f32 = 20.0;
/// Große Symbole: bei doppelter Auflösung genau 3 Bildpunkte je Einheit
const ICON_BIG: f32 = 30.0;

/// Große Schaltfläche: Icon oben, Beschriftung (ein- oder zweizeilig) darunter.
pub(super) fn big(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str, on: bool, gate: impl Into<Gate>) -> egui::Response {
    big_with(ui, k, icon, label, tip, (on, gate.into()), false)
}

/// Große Schaltfläche, die ein Menü öffnet: Winkel rechts neben dem Symbol wie in Word.
pub(super) fn big_menu(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str, on: bool, gate: impl Into<Gate>) -> egui::Response {
    big_with(ui, k, icon, label, tip, (on, gate.into()), true)
}

fn big_with(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str, (on, gate): (bool, Gate), menu: bool) -> egui::Response {
    if let Some(r) = quick::solo(ui, k, tip, on, &gate) {
        return r;
    }
    let enabled = gate.open();
    let key = label;
    let (label, tip) = (crate::i18n::tr(label), crate::i18n::tr(tip));
    let font = FontId::proportional(12.5);
    let lines: Vec<&str> = label.split('\n').collect();
    let line_w: Vec<f32> = lines.iter().map(|l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), k.text).size().x).collect();
    let tw = line_w.iter().copied().fold(0.0f32, f32::max);
    let w = (tw + 14.0).max(54.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, BIG_H), sense);
    quick::note(ui, key, icon, rect);
    keytips::register(ui.ctx(), label, rect);
    paint_fill(ui, rect, 5.0, &resp, k, on, enabled);
    let p = ui.painter();
    let (c, a) = if enabled { (k.text, k.accent) } else { (k.disabled, k.disabled) };
    // mit Menü rückt das Symbol etwas nach links, der Winkel steht rechts daneben
    let at = pos2(rect.center().x - if menu { 6.0 } else { 0.0 }, rect.top() + 20.0);
    icons::paint(p, Rect::from_center_size(at, vec2(ICON_BIG, ICON_BIG)), icon, c, a);
    let mut y = rect.top() + 39.0;
    for l in &lines {
        p.text(pos2(rect.center().x, y), Align2::CENTER_TOP, *l, font.clone(), c);
        y += 14.0;
    }
    if menu {
        syslook::chevron(p, at + vec2(ICON_BIG / 2.0 + 7.0, 0.0), c);
    }
    syslook::explain(resp, &gate, syslook::button_name(label, tip), tip, false)
}

/// Schmaler Pfeil neben einer kleinen Schaltfläche; öffnet deren Menü (wie der geteilte Knopf in Word).
pub(super) fn menu_arrow(ui: &mut Ui, k: &Tok, tip: &str, gate: impl Into<Gate>) -> egui::Response {
    let gate = gate.into();
    let on = gate.open();
    let (r, resp) = ui.allocate_exact_size(vec2(14.0, 24.0), if on { Sense::click() } else { Sense::hover() });
    paint_fill(ui, r, 4.0, &resp, k, false, on);
    syslook::chevron(ui.painter(), r.center() + vec2(0.0, 0.5), if on { k.text } else { k.disabled });
    let tip = crate::i18n::tr(tip);
    syslook::explain(resp, &gate, syslook::button_name("", tip), tip, true)
}

/// Kleine Schaltfläche: Icon links, Beschriftung rechts.
pub(super) fn small(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str, on: bool, gate: impl Into<Gate>) -> egui::Response {
    small_with(ui, k, icon, label, tip, (on, gate.into()), false)
}

/// Kleine Schaltfläche, die ein Menü öffnet: mit Winkel am Ende wie in Word.
pub(super) fn small_menu(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str, on: bool, gate: impl Into<Gate>) -> egui::Response {
    small_with(ui, k, icon, label, tip, (on, gate.into()), true)
}

fn small_with(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str, (on, gate): (bool, Gate), menu: bool) -> egui::Response {
    if let Some(r) = quick::solo(ui, k, tip, on, &gate) {
        return r;
    }
    let enabled = gate.open();
    let key = label;
    let (label, tip) = (crate::i18n::tr(label), crate::i18n::tr(tip));
    let font = FontId::proportional(12.5);
    let tw = if label.is_empty() { 0.0 } else { ui.painter().layout_no_wrap(label.to_string(), font.clone(), k.text).size().x + 6.0 };
    // reine Symbole schmaler (24 px wie in Office), damit neben den Winkeln Platz bleibt
    let (icon_w, arrow) = match (label.is_empty(), menu) {
        (true, false) => (24.0, 0.0),
        (true, true) => (24.0, 8.0),
        (false, false) => (26.0, 0.0),
        (false, true) => (26.0, 12.0),
    };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(icon_w + tw + arrow, SMALL_H), sense);
    quick::note(ui, key, icon, rect);
    if !label.is_empty() {
        keytips::register(ui.ctx(), label, rect);
    }
    paint_fill(ui, rect, 4.0, &resp, k, on, enabled);
    let p = ui.painter();
    let (c, a) = if enabled { (k.text, k.accent) } else { (k.disabled, k.disabled) };
    icons::paint(p, Rect::from_center_size(pos2(rect.left() + icon_w / 2.0, rect.center().y), vec2(ICON_SMALL, ICON_SMALL)), icon, c, a);
    if !label.is_empty() {
        p.text(pos2(rect.left() + 27.0, rect.center().y), Align2::LEFT_CENTER, label, font, c);
    }
    if menu {
        syslook::chevron(p, pos2(rect.right() - if label.is_empty() { 6.0 } else { 8.0 }, rect.center().y + 0.5), c);
    }
    syslook::explain(resp, &gate, syslook::button_name(label, tip), tip, label.is_empty())
}

/// Kontrollkästchen im Menüband (wie Lineal oder Gitternetzlinien im Register Ansicht von Word):
/// so hoch wie eine kleine Schaltfläche, gibt `true` zurück, wenn es umgeschaltet wurde.
pub(super) fn check(ui: &mut Ui, label: &str, tip: &str, on: bool) -> bool {
    check_if(ui, label, tip, on, true)
}

/// Wie `check`, aber ausgegraut, solange die Einstellung nicht gilt (z. B. Heftrand ohne Rahmen).
pub(super) fn check_if(ui: &mut Ui, label: &str, tip: &str, on: bool, gate: impl Into<Gate>) -> bool {
    let gate = gate.into();
    let key = label;
    let (label, tip) = (crate::i18n::tr(label), keys(tip));
    let mut v = on;
    let resp = ui
        .allocate_ui_with_layout(vec2(0.0, SMALL_H), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_height(SMALL_H);
            ui.add_space(4.0);
            ui.add_enabled_ui(gate.open(), |ui| ui.add(syslook::Check::new(&mut v, label).grey())).inner
        })
        .inner;
    keytips::register(ui.ctx(), label, resp.rect);
    quick::note(ui, key, Icon::Settings, resp.rect);
    syslook::explain(resp, &gate, syslook::button_name(label, ""), &tip, false).changed()
}

/// Welche Gruppen eines Registers gerade gezeichnet werden: alle, nur die vorderen (Zeile im
/// Menüband) oder ein Bereich der hinteren (Liste „Weitere“). Breiten aus dem letzten Bild.
#[derive(Default)]
struct Flow {
    n: usize,
    from: usize,
    to: usize,
    widths: Vec<f32>,
}

thread_local! {
    static FLOW: std::cell::RefCell<Flow> = std::cell::RefCell::new(Flow { to: usize::MAX, ..Default::default() });
}

thread_local! {
    /// Gruppen, deren Inhalt in den Gruppennamen darunter ragt (für Tests).
    static TOO_TALL: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Namen der Gruppen, die seit dem letzten Aufruf zu hoch gezeichnet wurden.
#[cfg(test)]
pub fn take_too_tall() -> Vec<String> {
    TOO_TALL.with(|t| std::mem::take(&mut *t.borrow_mut()))
}

/// Gruppen `from..to` des Registers zeichnen, Breiten aller gezeichneten Gruppen merken.
fn with_flow<R>(widths: &[f32], from: usize, to: usize, f: impl FnOnce() -> R) -> (R, Vec<f32>) {
    FLOW.with(|fl| {
        let mut fl = fl.borrow_mut();
        *fl = Flow { n: 0, from, to, widths: widths.to_vec() };
    });
    let r = f();
    let w = FLOW.with(|fl| {
        let mut fl = fl.borrow_mut();
        let n = fl.n;
        fl.widths.resize(n, 0.0);
        std::mem::take(&mut fl.widths)
    });
    (r, w)
}

/// Eine Gruppe mit Namen am unteren Rand und Trennlinie rechts.
pub(super) fn group(ui: &mut Ui, k: &Tok, name: &str, add: impl FnOnce(&mut Ui)) {
    group_with(ui, k, name, None, add);
}

/// Wie `group`, mit dem kleinen Pfeil rechts unten (Startprogramm für das Dialogfeld in Office).
/// `tip` sagt, welches Fenster er öffnet; gibt `true` zurück, wenn er geklickt wurde.
pub(super) fn group_launch(ui: &mut Ui, k: &Tok, name: &str, tip: &str, add: impl FnOnce(&mut Ui)) -> bool {
    group_with(ui, k, name, Some(tip), add)
}

/// Seitenlänge der Klickfläche des kleinen Pfeils
const LAUNCH: f32 = 16.0;

fn group_with(ui: &mut Ui, k: &Tok, name: &str, launch: Option<&str>, add: impl FnOnce(&mut Ui)) -> bool {
    let idx = FLOW.with(|fl| {
        let mut fl = fl.borrow_mut();
        fl.n += 1;
        fl.n - 1
    });
    let (from, to) = FLOW.with(|fl| (fl.borrow().from, fl.borrow().to));
    if idx < from || idx >= to {
        return false;
    }
    let x0 = ui.cursor().min.x;
    let (key, name) = (name, crate::i18n::tr(name));
    let top = ui.cursor().min.y;
    let inner = ui.allocate_ui_with_layout(vec2(0.0, BIG_H + 2.0), Layout::left_to_right(Align::Min), |ui| {
        ui.set_min_height(BIG_H + 2.0);
        ui.spacing_mut().item_spacing = vec2(2.0, 1.0);
        add(ui);
    });
    let font = FontId::proportional(11.5);
    let lw = ui.painter().layout_no_wrap(name.to_string(), font.clone(), k.dim).size().x;
    let mut r = inner.response.rect;
    let label_y = top + BIG_H + 13.0;
    let galley = ui.painter().layout_no_wrap(name.to_string(), font.clone(), k.dim);
    // der Inhalt muss über dem Gruppennamen enden
    if r.bottom() > label_y - galley.size().y / 2.0 - 1.0 {
        TOO_TALL.with(|t| t.borrow_mut().push(name.to_string()));
    }
    // der Name bleibt mittig, der Pfeil braucht rechts (und links gleich viel) Platz
    let need = lw + 8.0 + if launch.is_some() { 2.0 * LAUNCH } else { 0.0 };
    if r.width() < need {
        ui.add_space(need - r.width());
        r.max.x = r.min.x + need;
    }
    ui.painter().text(pos2(r.center().x, label_y), Align2::CENTER_CENTER, name, font, k.dim);
    let arrow = Rect::from_center_size(pos2(r.right() - LAUNCH / 2.0 + 3.0, label_y), vec2(LAUNCH, LAUNCH));
    if let Some(id) = launch.and_then(|_| quick::launched(key)) {
        quick::named(ui, id, arrow);
        if let Some(label) = crate::app::chrome::label_of(id) {
            keytips::register(ui.ctx(), crate::i18n::tr(label), arrow);
        }
    }
    let clicked = launch.is_some_and(|tip| launcher(ui, k, arrow, name, tip));
    ui.add_space(6.0);
    let x = ui.cursor().min.x;
    ui.painter().line_segment([pos2(x, top + 4.0), pos2(x, label_y + 6.0)], Stroke::new(1.0, k.border));
    ui.add_space(7.0);
    let w = ui.cursor().min.x - x0;
    FLOW.with(|fl| {
        let mut fl = fl.borrow_mut();
        if fl.widths.len() <= idx {
            fl.widths.resize(idx + 1, 0.0);
        }
        fl.widths[idx] = w;
    });
    clicked
}

/// Der kleine Pfeil: Winkel links oben, Pfeil nach rechts unten – wie in Word.
fn launcher(ui: &Ui, k: &Tok, r: Rect, group: &str, tip: &str) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(("launcher", group)), Sense::click());
    paint_fill(ui, r, 3.0, &resp, k, false, true);
    let c = if resp.hovered() { k.text } else { k.dim };
    let s = Stroke::new(1.0, c);
    let p = ui.painter();
    let o = r.center() - vec2(4.0, 4.0);
    p.line_segment([o, o + vec2(5.0, 0.0)], s);
    p.line_segment([o, o + vec2(0.0, 5.0)], s);
    p.line_segment([o + vec2(3.0, 3.0), o + vec2(8.0, 8.0)], s);
    p.line_segment([o + vec2(8.0, 4.0), o + vec2(8.0, 8.0)], s);
    p.line_segment([o + vec2(4.0, 8.0), o + vec2(8.0, 8.0)], s);
    resp.on_hover_text(crate::i18n::tr(tip)).clicked()
}

/// Spalte aus bis zu drei kleinen Schaltflächen.
pub(super) fn column(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(0.0, BIG_H), Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        add(ui);
    });
}

