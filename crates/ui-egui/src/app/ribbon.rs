//! Menüband im Stil von Microsoft Office.
//!
//! Aufbau nach dem Vorbild von GridCraft (github.com/storytold/gridcraft, MIT/Apache-2.0):
//! Registerzeile mit Akzent-Unterstrich, darunter eine abgerundete Karte mit Gruppen aus
//! großen und kleinen Schaltflächen und dem Gruppennamen am unteren Rand.

use super::icons::{self, Icon};
use super::draw;
use crate::model::{LineStyle, Shape};
use super::keytips;
use super::*;
use egui::{Align, Layout, RichText, Ui};

/// Ob die Oberfläche gerade dunkel ist (pro Bild gesetzt).
pub static UI_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub const TABS: [&str; 7] = ["Start", "Einfügen", "Format", "Gestalten", "Design", "Ansicht", "Hilfe"];

/// Kontext-Register „Schriftkopf“: steht hinter den festen Registern, nur solange der
/// Schriftkopf gewählt ist (wie die Kopf- und Fußzeilentools in Office).
pub const TB_TAB: usize = TABS.len();

const TAB_ROW: f32 = 34.0;
const CARD: f32 = 104.0;
const BIG_H: f32 = 70.0;
const SMALL_H: f32 = 23.0;

/// Farben der Bedienoberfläche – die Palette von GridCraft (MIT/Apache-2.0), hell und dunkel,
/// mit blauer Akzentfarbe für die Bedienelemente.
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
        Self::palette(UI_DARK.load(std::sync::atomic::Ordering::Relaxed))
    }
    pub fn palette(dark: bool) -> Self {
        let p = |l: u32, d: u32| {
            let v = if dark { d } else { l };
            Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
        };
        Tok {
            dark,
            window: p(0xF3F5F8, 0x202020),
            card: p(0xFFFFFF, 0x2D2D2D),
            border: p(0xE0E0E0, 0x454545),
            hover: p(0xEBEBEB, 0x424242),
            pressed: p(0xDDDDDD, 0x4D4D4D),
            separator: p(0xE0E0E0, 0x484848),
            text: p(0x242424, 0xEEEEEE),
            dim: p(0x616161, 0xB0B0B0),
            disabled: p(0x929292, 0x858585),
            accent: p(0x0F6CBD, 0x75B6E7),
            accent_soft: p(0xEBF3FC, 0x0C3B5E),
            on_accent: p(0xFFFFFF, 0x061724),
            input_bg: p(0xFFFFFF, 0x1F1F1F),
            input_border: p(0xC5C5C5, 0x646464),
            menu_bg: p(0xFFFFFF, 0x303030),
        }
    }
}

// ---------- Bausteine ----------

/// Hintergrund einer Schaltfläche wie in Office: Hover blendet in ~80 ms ein, beim Drücken
/// wird es kurz dunkler, beim Loslassen klingt es wieder ab. `on` = eingerastet.
pub fn button_fill(ui: &Ui, resp: &egui::Response, k: &Tok, on: bool, enabled: bool) -> Color32 {
    let ctx = ui.ctx();
    let hov = ctx.animate_bool_with_time(resp.id.with("pj_hover"), enabled && (resp.hovered() || resp.has_focus()), 0.08);
    let prs = ctx.animate_bool_with_time(resp.id.with("pj_press"), enabled && resp.is_pointer_button_down_on(), 0.06);
    let base = if on { k.accent_soft } else { Color32::TRANSPARENT };
    let hover = if on { mix_c(k.accent_soft, k.accent, 0.15) } else { k.hover };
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

fn mix_c(a: Color32, b: Color32, t: f32) -> Color32 {
    lerp_c(a, b, t)
}

/// Zeichnet den animierten Hintergrund, wenn er nicht durchsichtig ist.
pub fn paint_fill(ui: &Ui, rect: Rect, radius: f32, resp: &egui::Response, k: &Tok, on: bool, enabled: bool) {
    let c = button_fill(ui, resp, k, on, enabled);
    if c.a() > 0 {
        ui.painter().rect_filled(rect, radius, c);
    }
    if enabled && (on || resp.has_focus()) {
        let width = if resp.has_focus() { 2.0 } else { 1.0 };
        ui.painter().rect_stroke(rect, radius, Stroke::new(width, k.accent), StrokeKind::Inside);
    }
}

/// Große Schaltfläche: Icon oben, Beschriftung (ein- oder zweizeilig) darunter.
fn big(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str, on: bool, enabled: bool) -> egui::Response {
    let source = label;
    let (label, tip) = (crate::i18n::tr(label), crate::i18n::tr(tip));
    let font = FontId::proportional(12.5);
    let lines: Vec<&str> = label.split('\n').collect();
    let tw = lines
        .iter()
        .map(|l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), k.text).size().x)
        .fold(0.0f32, f32::max);
    let w = (tw + 14.0).max(54.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, BIG_H), sense);
    if ui.is_rect_visible(rect) {
        keytips::register(ui.ctx(), source, rect);
    }
    paint_fill(ui, rect, 5.0, &resp, k, on, enabled);
    let p = ui.painter();

    let (c, a) = if enabled { (k.text, k.accent) } else { (k.disabled, k.disabled) };
    icons::paint(p, Rect::from_center_size(pos2(rect.center().x, rect.top() + 20.0), vec2(28.0, 28.0)), icon, c, a);
    let mut y = rect.top() + 39.0;
    for l in &lines {
        p.text(pos2(rect.center().x, y), Align2::CENTER_TOP, *l, font.clone(), c);
        y += 14.0;
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, if label.is_empty() { tip } else { label }));
    resp.on_hover_text(tip)
}

/// Kleine Schaltfläche: Icon links, Beschriftung rechts.
pub(super) fn small(ui: &mut Ui, k: &Tok, icon: Icon, label: &str, tip: &str, on: bool, enabled: bool) -> egui::Response {
    let source = label;
    let (label, tip) = (crate::i18n::tr(label), crate::i18n::tr(tip));
    let font = FontId::proportional(12.5);
    let tw = if label.is_empty() { 0.0 } else { ui.painter().layout_no_wrap(label.to_string(), font.clone(), k.text).size().x + 8.0 };
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0 + tw, SMALL_H), sense);
    if !label.is_empty() && ui.is_rect_visible(rect) {
        keytips::register(ui.ctx(), source, rect);
    }
    paint_fill(ui, rect, 4.0, &resp, k, on, enabled);
    let p = ui.painter();
    let (c, a) = if enabled { (k.text, k.accent) } else { (k.disabled, k.disabled) };
    icons::paint(p, Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(16.0, 16.0)), icon, c, a);
    if !label.is_empty() {
        p.text(pos2(rect.left() + 27.0, rect.center().y), Align2::LEFT_CENTER, label, font, c);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, if label.is_empty() { tip } else { label }));
    resp.on_hover_text(tip)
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
fn group(ui: &mut Ui, k: &Tok, name: &str, add: impl FnOnce(&mut Ui)) {
    let idx = FLOW.with(|fl| {
        let mut fl = fl.borrow_mut();
        fl.n += 1;
        fl.n - 1
    });
    let (from, to) = FLOW.with(|fl| (fl.borrow().from, fl.borrow().to));
    if idx < from || idx >= to {
        return;
    }
    let x0 = ui.cursor().min.x;
    let name = crate::i18n::tr(name);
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
    if r.width() < lw + 8.0 {
        ui.add_space(lw + 8.0 - r.width());
        r.max.x = r.min.x + lw + 8.0;
    }
    ui.painter().text(pos2(r.center().x, label_y), Align2::CENTER_CENTER, name, font, k.dim);
    ui.add_space(8.0);
    let x = ui.cursor().min.x;
    ui.painter().line_segment([pos2(x, top + 4.0), pos2(x, label_y + 6.0)], Stroke::new(1.0, k.border));
    ui.add_space(9.0);
    let w = ui.cursor().min.x - x0;
    FLOW.with(|fl| {
        let mut fl = fl.borrow_mut();
        if fl.widths.len() <= idx {
            fl.widths.resize(idx + 1, 0.0);
        }
        fl.widths[idx] = w;
    });
}

/// Spalte aus bis zu drei kleinen Schaltflächen.
fn column(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(0.0, BIG_H), Layout::top_down(Align::Min), |ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        add(ui);
        #[cfg(test)]
        assert!(ui.min_rect().height() <= BIG_H + 5.0, "Menübandspalte zu hoch: {}", ui.min_rect().height());
    });
}

// ---------- Menüband ----------

pub fn show(app: &mut Mindfrei, root: &mut Ui) {
    keytips::clear_rects(root.ctx());
    app.keytips.overflow = None;
    let k = Tok::of(app.theme());
    let h = if app.ribbon_collapsed { TAB_ROW + 8.0 } else { TAB_ROW + CARD + 12.0 };
    egui::Panel::top("ribbon")
        .exact_size(h)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(k.window).inner_margin(egui::Margin { left: 8, right: 8, top: 2, bottom: 6 }))
        .show(root, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let (tab_rects, file_rect) = tab_row(app, ui, &k);
            let ctx = ui.ctx().clone();
            if app.ribbon_collapsed {
                app.keytips.mouse_menu = None;
                app.keytips.more = false;
                keytips::paint(app, &ctx, &tab_rects, file_rect);
                return;
            }
            let card = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), CARD));
            ui.painter().rect_filled(card.translate(vec2(0.0, 1.5)), 8.0, Color32::from_black_alpha(16));
            ui.painter().rect_filled(card, 8.0, k.card);
            ui.painter().rect_stroke(card, 8.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
            let inner = card.shrink2(vec2(10.0, 6.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                // Kein Querscrollen: was nicht ins Fenster passt, kommt hinter „Weitere“.
                if app.ribbon_tab == TB_TAB && !app.tb_tools {
                    app.ribbon_tab = 2;
                }
                let tab = app.ribbon_tab;
                let key = egui::Id::unique(("pj_ribbon_widths", tab, crate::i18n::current().code));
                let widths: Vec<f32> = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_default();
                let cut = if widths.is_empty() { usize::MAX } else { overflow_cut(&widths, inner.width()) };
                let (_, mut measured) = with_flow(&widths, 0, cut, || {
                    ui.horizontal(|ui| draw_tab(app, ui, &k, tab));
                });
                if cut < widths.len() {
                    measured.resize(widths.len(), 0.0);
                    measured[cut..].copy_from_slice(&widths[cut..]);
                    let more = ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(inner.right() - MORE_W, inner.top()), inner.max)), |ui| {
                        big(ui, &k, Icon::Next, "Weitere", "Weitere Gruppen dieses Registers (Fenster zu schmal)", app.keytips.more || app.keytips.mouse_menu == Some(tab), true)
                    });
                    let max_w = (ui.ctx().content_rect().width() - 64.0).max(300.0);
                    app.keytips.overflow = Some(more.inner.rect);
                    // Ein eigener Öffnungszustand lässt das egui-Popup für die Untermenüs frei.
                    let mut open = app.keytips.more || app.keytips.mouse_menu == Some(tab);
                    if more.inner.clicked() {
                        open = !open;
                    }
                    let close = if egui::Popup::is_any_open(ui.ctx()) {
                        egui::PopupCloseBehavior::IgnoreClicks
                    } else {
                        egui::PopupCloseBehavior::CloseOnClickOutside
                    };
                    egui::Popup::menu(&more.inner).open_bool(&mut open).close_behavior(close)
                        .width(max_w + 20.0).gap(card.bottom() - more.inner.rect.bottom() + 4.0)
                        .frame(egui::Frame::popup(ui.style()).fill(k.card).stroke(Stroke::new(1.0, k.border)).corner_radius(8).inner_margin(9))
                        .show(|ui| {
                            // Auch bei geringer Fensterhöhe müssen die letzten Gruppen erreichbar sein.
                            egui::ScrollArea::both().max_width(max_w).max_height((ui.ctx().content_rect().height() - 210.0).max(CARD)).show(ui, |ui| {
                                // die übrigen Gruppen in Zeilen, so breit wie das Fenster
                                let mut start = cut;
                                while start < widths.len() {
                                    let mut end = start + 1;
                                    let mut used = measured[start];
                                    while end < widths.len() && used + measured[end] <= max_w {
                                        used += measured[end];
                                        end += 1;
                                    }
                                    let (_, got) = with_flow(&measured, start, end, || {
                                        // Die Gruppennamen werden unter den Schaltflächen gemalt.
                                        ui.allocate_ui_with_layout(vec2(used, CARD - 6.0), Layout::left_to_right(Align::Min), |ui| {
                                            ui.set_min_height(CARD - 6.0);
                                            draw_tab(app, ui, &k, tab);
                                        });
                                    });
                                    let e = end.min(got.len());
                                    if start < e {
                                        measured[start..e].copy_from_slice(&got[start..e]);
                                    }
                                    start = end;
                                }
                            });
                        });
                    app.keytips.mouse_menu = (open && !app.keytips.more).then_some(tab);
                }
                if measured != widths {
                    ui.ctx().data_mut(|d| d.insert_temp(key, measured));
                    if widths.is_empty() {
                        ui.ctx().request_discard("Menüband ausmessen");
                    }
                    ui.ctx().request_repaint();
                }
            });
            if app.keytips.overflow.is_none() {
                app.keytips.mouse_menu = None;
                app.keytips.more = false;
            }
            keytips::paint(app, &ctx, &tab_rects, file_rect);
        });
}

/// Breite der Schaltfläche „Weitere“ am rechten Rand.
pub const MORE_W: f32 = 66.0;

/// Wie viele Gruppen in die Zeile passen; der Rest kommt hinter „Weitere“.
pub fn overflow_cut(widths: &[f32], avail: f32) -> usize {
    let total: f32 = widths.iter().sum();
    if total <= avail {
        return widths.len();
    }
    let mut x = 0.0;
    for (i, w) in widths.iter().enumerate() {
        if x + w > avail - MORE_W {
            return i;
        }
        x += w;
    }
    widths.len()
}

fn draw_tab(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, tab: usize) {
    match tab {
        0 => tab_start(app, ui, k),
        1 => tab_insert(app, ui, k),
        2 => tab_format(app, ui, k),
        3 => tab_design(app, ui, k),
        4 => tab_style(app, ui, k),
        5 => tab_view(app, ui, k),
        6 => tab_help(app, ui, k),
        _ => tab_title_block(app, ui, k),
    }
}

/// Breite jeder Gruppe eines Registers, wie im letzten Bild gemessen (für Tests).
#[cfg(test)]
pub fn group_widths(ctx: &egui::Context, tab: usize) -> Vec<f32> {
    ctx.data(|d| d.get_temp(egui::Id::unique(("pj_ribbon_widths", tab, crate::i18n::current().code)))).unwrap_or_default()
}

fn tab_row(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) -> (Vec<(usize, Rect)>, Option<Rect>) {
    let mut tab_rects = Vec::new();
    let mut file_rect = None;
    let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), TAB_ROW));
    ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(4.0);
            file_rect = Some(file_menu(app, ui, k));

            // Für jedes Register die breitere Schrift reservieren. Beim Wechsel
            // bleiben alle Klickziele stehen und rechts bleibt Platz für die Suche.
            let widths = TABS.map(|name| {
                let name = crate::i18n::trc("Register", name);
                [family(true), FontFamily::Proportional].into_iter().map(|font| {
                    ui.painter().layout_no_wrap(name.into(), FontId::new(13.5, font), k.text).size().x
                }).fold(0.0, f32::max)
            });
            let reserved = if app.tb_tools {
                let name = crate::i18n::tr("Schriftkopf");
                let w = ui.painter().layout_no_wrap(name.into(), FontId::new(13.5, family(true)), k.text).size().x;
                184.0 + w
            } else {
                240.0
            };
            let padding = ((ui.available_width() - widths.iter().sum::<f32>() - reserved) / TABS.len() as f32).clamp(6.0, 22.0);
            for (i, name) in TABS.iter().enumerate() {
                let name = &crate::i18n::trc("Register", name);
                let active = app.ribbon_tab == i;
                let font = FontId::new(13.5, if active { family(true) } else { FontFamily::Proportional });
                let tw = ui.painter().layout_no_wrap(name.to_string(), font.clone(), k.text).size().x;
                let (r, resp) = ui.allocate_exact_size(vec2(widths[i] + padding, 30.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, name));
                tab_rects.push((i, r));
                paint_fill(ui, r.shrink2(vec2(2.0, 4.0)), 5.0, &resp, k, false, true);
                ui.painter().text(r.center(), Align2::CENTER_CENTER, *name, font, if active { k.text } else { k.dim });
                if active && !app.ribbon_collapsed {
                    // Unterstrich gleitet zum neuen Register (wie in Office)
                    let ctx = ui.ctx().clone();
                    let x = ctx.animate_value_with_time(egui::Id::unique("pj_tab_ul_x"), r.center().x, 0.16);
                    let w = ctx.animate_value_with_time(egui::Id::unique("pj_tab_ul_w"), tw.max(20.0), 0.16);
                    let ul = Rect::from_center_size(pos2(x, r.bottom() - 3.0), vec2(w, 3.0));
                    ui.painter().rect_filled(ul, 1.5, k.accent);
                }
                if resp.double_clicked() {
                    app.run("view.ribbon");
                } else if resp.clicked() {
                    app.ribbon_tab = i;
                    app.ribbon_collapsed = false;
                }
            }

            if app.tb_tools {
                // Kontext-Register in Akzentfarbe
                ui.add_space(6.0);
                let name = crate::i18n::tr("Schriftkopf");
                let active = app.ribbon_tab == TB_TAB;
                let font = FontId::new(13.5, family(true));
                let tw = ui.painter().layout_no_wrap(name.to_string(), font.clone(), k.accent).size().x;
                let (r, resp) = ui.allocate_exact_size(vec2(tw + 26.0, 30.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, name));
                tab_rects.push((TB_TAB, r));
                let bg = r.shrink2(vec2(1.0, 3.0));
                ui.painter().rect_filled(bg, 5.0, if resp.hovered() { mix_c(k.accent_soft, k.accent, 0.12) } else { k.accent_soft });
                ui.painter().text(r.center(), Align2::CENTER_CENTER, name, font, k.accent);
                if active && !app.ribbon_collapsed {
                    ui.painter().rect_filled(Rect::from_center_size(pos2(r.center().x, r.bottom() - 3.0), vec2(tw.clamp(20.0, 40.0), 3.0)), 1.5, k.accent);
                }
                let resp = resp.on_hover_text(crate::i18n::tr("Werkzeuge für den Schriftkopf: Vorlage, Lage und Felder"));
                if resp.double_clicked() {
                    app.run("view.ribbon");
                } else if resp.clicked() {
                    app.ribbon_tab = TB_TAB;
                    app.ribbon_collapsed = false;
                }
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(4.0);
                let (r, toggle) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                paint_fill(ui, r, 4.0, &toggle, k, false, true);
                let dy = if app.ribbon_collapsed { 2.0 } else { -2.0 };
                let c = r.center();
                ui.painter().add(egui::Shape::line(vec![c + vec2(-4.5, -dy), c + vec2(0.0, dy), c + vec2(4.5, -dy)], Stroke::new(1.5, k.text)));
                let tip = crate::i18n::tr("Menüband minimieren/anzeigen");
                toggle.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
                if toggle.on_hover_text(tip).clicked() {
                    app.run("view.ribbon");
                }
                if !app.search.is_empty() {
                    let count = app.hits.len();
                    let compact = ui.available_width() < 280.0;
                    let label = if compact { count.to_string() } else { match count { 0 => crate::i18n::tr("keine Treffer").into(), 1 => crate::i18n::tr("1 Treffer").into(), n => crate::i18n::trf("{} Treffer", &[&n]) } };
                    ui.label(RichText::new(label).size(12.0).color(k.dim));
                }
                let r = ui.add(
                    egui::TextEdit::singleline(&mut app.search)
                        .id_salt("ribbon_search")
                        .hint_text(keys("Suchen (⌘F)"))
                        .desired_width(210.0)
                        .margin(vec2(8.0, 4.0)),
                );
                if app.focus_search {
                    r.request_focus();
                    app.focus_search = false;
                }
                if r.changed() {
                    app.run_search();
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    app.next_hit();
                    r.request_focus();
                }
            });
        });
    });
    ui.advance_cursor_after_rect(row);
    (tab_rects, file_rect)
}

fn file_menu(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) -> Rect {
    let font = FontId::new(13.5, family(true));
    let tw = ui.painter().layout_no_wrap(crate::i18n::tr("Datei").into(), font.clone(), k.accent).size().x;
    let (r, resp) = ui.allocate_exact_size(vec2(tw + 24.0, 28.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::i18n::tr("Datei")));
    paint_fill(ui, r.shrink2(vec2(2.0, 2.0)), 5.0, &resp, k, false, true);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, crate::i18n::tr("Datei"), font, k.accent);
    if resp.on_hover_text(crate::i18n::tr("Neu, Öffnen, Speichern, Exportieren")).clicked() {
        app.commit_edit();
        app.backstage = Some(super::backstage::Page::Home);
    }
    ui.add_space(6.0);
    r
}

// ---------- Register ----------

fn tab_start(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let is_root = app.s.sel == app.s.map.root;
    group(ui, k, "Zwischenablage", |ui| {
        if big(ui, k, Icon::Paste, "Einfügen", &keys("Einfügen (⌘V): Punkte oder Text als Gliederung"), false, true).clicked() {
            app.run("edit.paste");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Cut, "Ausschneiden", &keys("Ausschneiden (⌘X)"), false, !is_root).clicked() {
                app.run("edit.cut");
            }
            if small(ui, k, Icon::Copy, "Kopieren", &keys("Kopieren (⌘C) – auch als Text für andere Programme"), false, true).clicked() {
                app.run("edit.copy");
            }
            if small(ui, k, Icon::Duplicate, "Duplizieren", &keys("Duplizieren (⌘D)"), false, !is_root).clicked() {
                app.run("edit.duplicate");
            }
        });
    });
    group(ui, k, "Punkte", |ui| {
        if big(ui, k, Icon::Child, "Unterpunkt", "Unterpunkt anlegen (Tab)", false, true).clicked() {
            app.add_child();
        }
        if big(ui, k, Icon::Sibling, "Nachbar-\npunkt", "Nachbarpunkt anlegen (Enter)", false, true).clicked() {
            app.add_sibling();
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Edit, "Bearbeiten", "Text ändern (F2)", false, true).clicked() {
                app.start_edit(app.s.sel, false, None);
            }
            if small(ui, k, Icon::Delete, "Löschen", "Punkt mit Unterpunkten löschen (Entf)", false, !is_root).clicked() {
                app.delete_selected();
            }
            if small(ui, k, Icon::MainBranch, "Hauptast", "Neuen Hauptast am zentralen Thema anlegen", false, true).clicked() {
                app.commit_edit();
                app.s.sel = app.s.map.root;
                app.add_child();
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Sibling, "Thema davor", "Nachbarpunkt vor dem ausgewählten anlegen", false, !is_root).clicked() {
                app.run("node.before");
            }
            if small(ui, k, Icon::Child, "Elternthema", "Neuen Punkt zwischen dem ausgewählten und seinem Elternpunkt einfügen", false, !is_root).clicked() {
                app.run("node.parent");
            }
            if small(ui, k, Icon::Floating, "Alles auswählen", &keys("Alle sichtbaren Punkte auswählen (⌘A)"), false, true).clicked() {
                app.run("edit.selectAll");
            }
        });
    });
    group(ui, k, "Verlauf", |ui| {
        if big(ui, k, Icon::Undo, "Rück-\ngängig", &keys("Rückgängig (⌘Z)"), false, !app.s.undo.is_empty()).clicked() {
            app.undo();
        }
        if big(ui, k, Icon::Redo, "Wieder-\nholen", &keys("Wiederholen (⇧⌘Z)"), false, !app.s.redo.is_empty()).clicked() {
            app.redo();
        }
    });
    group(ui, k, "Anordnen", |ui| {
        let has_kids = !app.s.map.nodes[app.s.sel].children.is_empty() && !is_root;
        column(ui, |ui| {
            if small(ui, k, Icon::Up, "Nach oben", &keys("Punkt nach oben verschieben (⌘↑)"), false, !is_root).clicked() {
                app.run("node.up");
            }
            if small(ui, k, Icon::Down, "Nach unten", &keys("Punkt nach unten verschieben (⌘↓)"), false, !is_root).clicked() {
                app.run("node.down");
            }
            let folded = app.s.map.nodes[app.s.sel].folded;
            let label = if folded { "Ausklappen" } else { "Einklappen" };
            if small(ui, k, Icon::Fold, label, "Unterpunkte ein- oder ausblenden (Leertaste)", folded, has_kids).clicked() {
                app.toggle_fold(app.s.sel);
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Sort, "Sortieren A–Z", "Unterpunkte alphabetisch sortieren", false, !app.s.map.nodes[app.s.sel].children.is_empty()).clicked() {
                app.exec("node.sortChildren", serde_json::json!({}));
            }
            if small(ui, k, Icon::CollapseAll, "Alle einklappen", "Alle Äste der Map einklappen", false, true).clicked() {
                app.set_fold_all(true);
            }
            if small(ui, k, Icon::ExpandAll, "Alle ausklappen", "Alle Äste der Map ausklappen", false, true).clicked() {
                app.set_fold_all(false);
            }
        });
    });
    group(ui, k, "Suchen", |ui| {
        if big(ui, k, Icon::Search, "Suchen", &keys("Im Text suchen (⌘F)"), false, true).clicked() {
            app.focus_search = true;
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Next, "Nächster Treffer", "Zum nächsten Treffer springen (Enter im Suchfeld)", false, !app.hits.is_empty()).clicked() {
                app.next_hit();
            }
            if small(ui, k, Icon::Replace, "Ersetzen", &keys("Suchen und Ersetzen (⌘H)"), app.replace.is_some(), true).clicked() {
                app.run("find.replace");
            }
            if small(ui, k, Icon::Command, "Befehl suchen", "Jeden Befehl über seinen Namen finden und ausführen (Alt+Q)", app.palette.is_some(), true).clicked() {
                app.run("find.command");
            }
        });
    });
}

fn marker_row(app: &mut Mindfrei, ui: &mut Ui) {
    let id = app.s.sel;
    for (name, col) in MARKERS {
        let current = app.s.map.nodes[id].background.as_deref() == col;
        if swatch_value(ui, col, current, &crate::i18n::trf("Markierung {}", &[&crate::i18n::tr(name)])).clicked() {
            app.exec_sel("format.marker", serde_json::json!({"color": col}));
        }
    }
}

fn tab_insert(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let is_root = app.s.sel == app.s.map.root;
    let has_kids = !app.s.map.nodes[app.s.sel].children.is_empty();
    group(ui, k, "Thema", |ui| {
        if big(ui, k, Icon::Child, "Unterpunkt", "Unterpunkt anlegen (Tab)", false, true).clicked() {
            app.add_child();
        }
        if big(ui, k, Icon::Sibling, "Nachbar-\npunkt", "Nachbarpunkt anlegen (Enter)", false, true).clicked() {
            app.add_sibling();
        }
        column(ui, |ui| {
            if small(ui, k, Icon::MainBranch, "Hauptast", "Neuen Hauptast am zentralen Thema anlegen", false, true).clicked() {
                app.run("node.main");
            }
            if small(ui, k, Icon::Floating, "Freies Thema", "Thema ohne Verbindung (auch: Doppelklick ins Leere)", false, true).clicked() {
                app.run("node.floating");
            }
            let free = app.s.map.nodes[app.s.sel].free.is_some();
            if small(ui, k, Icon::Child, if free { "Anhängen" } else { "Lösen" }, "Freies Thema wieder anhängen oder Hauptast lösen", free, !is_root).clicked() {
                app.run(if free { "node.attach" } else { "node.detach" });
            }
        });
    });
    group(ui, k, "Verbinden", |ui| {
        if big(ui, k, Icon::Relation, "Beziehung", "Pfeil zu einem anderen Punkt: danach den Zielpunkt anklicken", app.link_from.is_some(), true).clicked() {
            app.run("arrow.start");
        }
        let b = app.s.map.nodes[app.s.sel].boundary.is_some();
        if big(ui, k, Icon::Boundary, "Umrandung", "Rahmen um den Punkt und seine Unterpunkte", b, true).clicked() {
            app.run("node.boundary");
        }
        let sm = app.s.map.nodes[app.s.sel].summary.is_some();
        if big(ui, k, Icon::Summary, "Zusammen-\nfassung", "Klammer mit Zusammenfassung neben den Unterpunkten", sm, has_kids).clicked() {
            app.run("node.summary");
        }
    });
    group(ui, k, "Inhalt", |ui| {
        let n = &app.s.map.nodes[app.s.sel];
        let (has_note, has_link, has_task, has_tags) = (!n.note.is_empty(), n.link.is_some(), n.has_task(), !n.tags().is_empty());
        if big(ui, k, Icon::Note, "Notiz", "Notiz zum Punkt schreiben", has_note, true).clicked() {
            app.run("node.note");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Link, "Link", "Link oder Datei am Punkt hinterlegen", has_link, true).clicked() {
                app.run("node.link");
            }
            if small(ui, k, Icon::Task, "Aufgabe", "Start, Ende, Verantwortlich, Fortschritt", has_task, true).clicked() {
                app.run("node.taskEdit");
            }
            if small(ui, k, Icon::Tag, "Tags", "Schlagwörter am Punkt", has_tags, true).clicked() {
                app.run("node.tagsEdit");
            }
        });
        let n = app.s.map.nodes[app.s.sel].clone();
        if big(ui, k, Icon::Image, "Bild", "Bild in den Punkt einfügen (oder Datei auf den Punkt ziehen)", n.image.is_some(), true).clicked() {
            app.run("node.imagePick");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Comment, "Kommentar", "Kommentar mit Name und Datum", !n.comments().is_empty(), true).clicked() {
                app.run("node.commentEdit");
            }
            if small(ui, k, Icon::Callout, "Callout", "Sprechblase am Punkt", n.callout.is_some(), true).clicked() {
                app.run("node.callout");
            }
            if small(ui, k, Icon::LinkNode, "Link zu Punkt", "Interner Link: danach Zielpunkt anklicken", app.link_pick.is_some(), true).clicked() {
                app.run("node.linkPick");
            }
        });
    });
    group(ui, k, "Objekte", |ui| {
        let n = app.s.map.nodes[app.s.sel].clone();
        if big(ui, k, Icon::Formula, "Formel", "Formel in TeX-Schreibweise mit Vorschau, z. B. \\frac{a}{b}", n.formula.is_some(), true).clicked() {
            app.run("node.formulaEdit");
        }
        if big(ui, k, Icon::Table, "Tabelle", "Tabelle im Punkt anlegen oder bearbeiten", n.table.is_some(), true).clicked() {
            app.run("node.tableEdit");
        }
        let is_clip = n.image.as_deref().is_some_and(|i| i.starts_with("clip:"));
        let cb = big(ui, k, Icon::Clipart, "Clipart", "Eingebaute Bilder: Idee, Stern, Rakete, Team …", is_clip, true);
        egui::Popup::menu(&cb).show(|ui| {
            ui.label(RichText::new(crate::i18n::tr("Clipart")).size(11.5).color(k.dim));
            egui::Grid::new("clipart_grid").spacing(vec2(3.0, 3.0)).show(ui, |ui| {
                for (i, (name, label)) in crate::media::CLIPARTS.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                    let on = n.image.as_deref() == Some(&format!("clip:{name}"));
                    paint_fill(ui, r, 5.0, &resp, k, on, true);
                    draw::clipart(&mut draw::EguiPen { painter: ui.painter() }, r.shrink(5.0), name, k.accent, k.dark);
                    if resp.on_hover_text(crate::i18n::tr(label)).clicked() {
                        app.exec_sel("node.clipart", serde_json::json!({"name": name}));
                    }
                    if i % 6 == 5 {
                        ui.end_row();
                    }
                }
            });
            if is_clip && ui.button(crate::i18n::tr("Clipart entfernen")).clicked() {
                app.exec_sel("node.clipart", serde_json::json!({"name": null}));
            }
        });
        let linked = app.s.map.nodes.iter().any(|n| n.alive && n.image.as_deref().is_some_and(|i| !i.starts_with("data:") && !i.starts_with("clip:") && !i.contains("://")))
            || app.s.map.pages.iter().any(|p| p.map.nodes.iter().any(|n| n.alive && n.image.as_deref().is_some_and(|i| !i.starts_with("data:") && !i.starts_with("clip:") && !i.contains("://"))));
        if big(ui, k, Icon::Embed, "Bilder\neinbetten", "Verknüpfte Bilddateien in die Datei übernehmen, damit sie überall mitkommen", false, linked).clicked() {
            app.run("file.embedImages");
        }
    });
}

/// Format des ausgewählten Themas: Schrift, Farben, Markierung, Symbole.
fn tab_format(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let depth = app.s.map.depth(app.s.sel);
    group(ui, k, "Schrift", |ui| {
        let n = app.s.map.nodes[app.s.sel].clone();
        if big(ui, k, Icon::Brush, "Format\nübertragen", "Format übertragen: danach Zielpunkt anklicken", app.painter_from.is_some(), true).clicked() {
            app.run("format.painter");
        }
        column(ui, |ui| {
            // Zeile 1 wie im Menüband von GridCraft/Excel: Schriftart, Größe, größer, kleiner
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let map_font = app.s.map.style.font.clone();
                let shown = n.font.clone().or(map_font.clone()).unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
                if let Some(choice) = font_picker(ui, "pj_font_node", &shown, n.font.is_none(), true) {
                    app.exec_sel("node.font", serde_json::json!({"family": choice}));
                }
                let pt = crate::model::base_font_size(depth) * n.font_scale.unwrap_or(1.0);
                if let Some(v) = size_box(ui, pt) {
                    app.exec_sel("node.font", serde_json::json!({"size": v}));
                }
                if small(ui, k, Icon::FontBigger, "", "Markierte Punkte je eine Größe größer (Verhältnisse bleiben)", false, true).clicked() {
                    app.run("font.bigger");
                }
                if small(ui, k, Icon::FontSmaller, "", "Markierte Punkte je eine Größe kleiner (Verhältnisse bleiben)", false, true).clicked() {
                    app.run("font.smaller");
                }
            });
            // Zeile 2: fett, kursiv, unterstrichen, durchgestrichen, Hervorhebung, Textfarbe
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                if small(ui, k, Icon::Bold, "", &keys("Fett (⌘B)"), n.bold, depth >= 2).clicked() {
                    app.run("node.bold");
                }
                if small(ui, k, Icon::Italic, "", &keys("Kursiv (⌘I)"), n.italic, true).clicked() {
                    app.run("node.italic");
                }
                if small(ui, k, Icon::Underline, "", &keys("Unterstrichen (⌘U)"), n.underline, true).clicked() {
                    app.exec_sel("node.font", serde_json::json!({"underline": !n.underline}));
                }
                if small(ui, k, Icon::Strike, "", "Durchgestrichen", n.strike, true).clicked() {
                    app.exec_sel("node.font", serde_json::json!({"strike": !n.strike}));
                }
                ui.add_space(4.0);
                let hl = small(ui, k, Icon::Highlight, "", "Hervorhebung bzw. Füllung (auch „Keine Farbe“)", n.background.is_some(), true);
                egui::Popup::menu(&hl).show(|ui| {
                    ui.horizontal(|ui| marker_row(app, ui));
                });
                let tc = small(ui, k, Icon::TextColor, "", "Schriftfarbe", n.text_color.is_some(), true);
                egui::Popup::menu(&tc).show(|ui| {
                    ui.horizontal(|ui| {
                        for c in ["#242424", "#c42b1c", "#d08a1f", "#2f8f6b", "#00838a", "#2f6db5", "#8a5cc2", "#ffffff"] {
                            let col = crate::theme::parse_hex(c).unwrap_or(Color32::GRAY);
                            if swatch(ui, col, n.text_color.as_deref() == Some(c), c).clicked() {
                                app.exec_sel("node.font", serde_json::json!({"color": c}));
                            }
                        }
                    });
                    if ui.button(crate::i18n::tr("Automatisch")).clicked() {
                        app.exec_sel("node.font", serde_json::json!({"color": null}));
                    }
                });
            });
            // Zeile 3: Ausrichtung und Formatierung löschen
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for (icon, a, tip) in [(Icon::AlignLeft, "left", "Linksbündig"), (Icon::AlignCenter, "center", "Zentriert"), (Icon::AlignRight, "right", "Rechtsbündig")] {
                    let on = n.align.as_deref() == Some(a);
                    if small(ui, k, icon, "", tip, on, true).clicked() {
                        app.exec_sel("node.font", serde_json::json!({"align": if on { None } else { Some(a) }}));
                    }
                }
                ui.add_space(4.0);
                if small(ui, k, Icon::ClearFormat, "", "Formatierung löschen", false, true).clicked() {
                    app.exec_sel("format.clear", serde_json::json!({}));
                }
            });
        });
    });
    group(ui, k, "Astfarbe", |ui| {
        ui.add_enabled_ui(depth >= 1, |ui| {
            let branch = app.s.map.branch_of(app.s.sel).unwrap_or(app.s.sel);
            let palette = app.theme().branches.clone();
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(1.0, 3.0);
                for row in [&palette[..4], &palette[4..]] {
                    ui.horizontal(|ui| {
                        for &c in row {
                            let hex = to_hex(c);
                            let current = app.s.map.nodes[branch].color.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(&hex));
                            if swatch(ui, c, current, &hex).clicked() {
                                app.exec("format.branchColor", serde_json::json!({"color": hex}));
                            }
                        }
                    });
                }
                ui.horizontal(|ui| {
                    if swatch_none(ui, crate::theme::is_no_color(app.s.map.nodes[branch].color.as_deref()))
                        .on_hover_text(crate::i18n::tr("Neutrale Linien, Hauptthema ohne Füllung"))
                        .clicked()
                    {
                        app.exec("format.branchColor", serde_json::json!({"color": crate::theme::NO_COLOR}));
                    }
                    if small(ui, k, Icon::Marker, "Automatisch", "Farbe aus dem Thema verwenden", app.s.map.nodes[branch].color.is_none(), depth >= 1).clicked() {
                        app.exec("format.branchColor", serde_json::json!({"color": null}));
                    }
                });
            });
        });
    });
    group(ui, k, "Markierung", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 3.0);
            ui.horizontal(|ui| marker_row(app, ui));
            let bold = app.s.map.nodes[app.s.sel].bold;
            if small(ui, k, Icon::Bold, "Fett", "Text fett darstellen", bold, depth >= 2).clicked() {
                app.run("node.bold");
            }
        });
    });
    group(ui, k, "Symbole", |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(1.0, 2.0);
            for row in [0usize, 1, 2] {
                ui.horizontal(|ui| {
                    for (name, _) in mindfrei_core::model::ICON_GROUPS[row].icons.iter().take(6) {
                        icon_cell(app, ui, k, name);
                    }
                });
            }
        });
        column(ui, |ui| {
            let more = small(ui, k, Icon::Smiley, "Weitere", "Symbolbibliothek: Pfeile, Ampeln, Bewertungen, Zeichen und mehr", false, true);
            egui::Popup::menu(&more).frame(gallery_frame(ui, k)).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| icon_library(app, ui, k));
            if small(ui, k, Icon::Delete, "Entfernen", "Alle Symbole des Punkts entfernen", false, !app.s.map.nodes[app.s.sel].icons.is_empty()).clicked() {
                app.exec("node.clearIcons", serde_json::json!({}));
            }
        });
    });
    group(ui, k, "Seite", |ui| {
        paper_button(app, ui, k);
        page_extras(app, ui, k);
    });
}

/// Ein Symbol im Menüband; Klick schaltet es am ausgewählten Punkt um.
fn icon_cell(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, name: &str) {
    let (r, resp) = ui.allocate_exact_size(vec2(21.0, 21.0), Sense::click());
    let on = app.s.map.nodes[app.s.sel].icons.iter().any(|i| i == name);
    paint_fill(ui, r, 4.0, &resp, k, on, true);
    draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, name, r.center(), 15.0);
    #[cfg(test)]
    if ui.clip_rect().contains_rect(r) {
        ui.data_mut(|d| d.insert_temp(egui::Id::unique(("visible_icon", name)), r));
    }
    let label = icon_label(name);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
    if resp.on_hover_text(label).clicked() {
        app.exec("node.icon", serde_json::json!({"icon": name}));
    }
}

pub fn icon_label(name: &str) -> String {
    crate::i18n::tr_dyn(mindfrei_core::model::icon_label(name).unwrap_or(name))
}

fn gallery_frame(ui: &Ui, k: &Tok) -> egui::Frame {
    egui::Frame::popup(ui.style()).fill(k.card).stroke(Stroke::new(1.0, k.border)).corner_radius(8).inner_margin(10)
}

/// Breite für Karten, Abstände und eine feste Scrollleiste reservieren.
fn gallery_columns(width: f32, cell: f32, gap: f32, limit: usize) -> usize {
    (((width - 72.0 + gap) / (cell + gap)).floor() as usize).clamp(1, limit)
}

fn gallery_scroll(ui: &mut Ui, reserve: f32, max: f32) -> egui::ScrollArea {
    ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
    egui::ScrollArea::vertical().max_height((ui.ctx().content_rect().height() - reserve).clamp(90.0, max))
}

/// Die ganze Symbolbibliothek mit Suchfeld und an das Fenster angepassten Spalten.
pub fn icon_library(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let cols = gallery_columns(ui.ctx().content_rect().width(), 198.0, 18.0, 4);
    ui.set_width((cols as f32 * 216.0).max(340.0));
    let id = egui::Id::unique("icon_library_search");
    let mut q: String = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
    ui.horizontal(|ui| {
        ui.label(RichText::new(crate::i18n::tr("Symbolbibliothek")).strong());
        ui.add_space(12.0);
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
        ui.add(egui::TextEdit::singleline(&mut q).hint_text(crate::i18n::tr("Symbol suchen …")).desired_width(ui.available_width()));
    });
    ui.data_mut(|d| d.insert_temp(id, q.clone()));
    let q = q.trim().to_lowercase();
    let groups: Vec<(&str, Vec<&'static str>)> = mindfrei_core::model::ICON_GROUPS
        .iter()
        .filter_map(|g| {
            let title = crate::i18n::tr(g.title);
            let hit_group = q.is_empty() || title.to_lowercase().contains(&q);
            let names: Vec<&'static str> = g.icons.iter().map(|(n, _)| *n).filter(|n| hit_group || icon_label(n).to_lowercase().contains(&q)).collect();
            (!names.is_empty()).then_some((title, names))
        })
        .collect();
    if groups.is_empty() {
        ui.label(RichText::new(crate::i18n::tr("Kein Symbol gefunden")).color(k.dim));
        return;
    }
    ui.separator();
    gallery_scroll(ui, 110.0, 520.0).show(ui, |ui| {
        egui::Grid::new("icon_library").spacing(vec2(18.0, 4.0)).show(ui, |ui| {
            for (i, (title, names)) in groups.iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(198.0);
                    ui.label(RichText::new(*title).size(12.0).strong().color(k.text));
                    ui.horizontal_wrapped(|ui| {
                        ui.set_max_width(9.0 * 22.0);
                        ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
                        for name in names {
                            icon_cell(app, ui, k, name);
                        }
                    });
                });
                if (i + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
    });
}

fn tab_design(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Anordnung", |ui| {
        let cur = app.s.map.style.layout;
        for (kind, icon, label) in [(LayoutKind::Mindmap, Icon::LayoutMind, "Mindmap"), (LayoutKind::Logic, Icon::LayoutLogic, "Rechts"), (LayoutKind::OrgChart, Icon::LayoutOrg, "Organi-\ngramm")] {
            if big(ui, k, icon, label, kind.label(), cur == kind, true).clicked() {
                app.set_layout(kind);
            }
        }
        let gallery = layout_button(ui, k, cur);
        egui::Popup::menu(&gallery).frame(gallery_frame(ui, k)).show(|ui| {
            let cols = gallery_columns(ui.ctx().content_rect().width(), LAYOUT_W, 6.0, 6);
            ui.set_width(cols as f32 * (LAYOUT_W + 6.0) + 10.0);
            ui.label(RichText::new(crate::i18n::tr("Anordnungen")).strong());
            ui.separator();
            gallery_scroll(ui, 100.0, 600.0).show(ui, |ui| {
                egui::Grid::new("layouts").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                    for (i, kind) in LayoutKind::ALL.into_iter().enumerate() {
                        if layout_card(ui, k, kind, cur == kind).clicked() {
                            app.set_layout(kind);
                            ui.close();
                        }
                        if (i + 1) % cols == 0 {
                            ui.end_row();
                        }
                    }
                });
            });
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Balance, "Ausgleichen", "Hauptäste gleichmäßig auf beide Seiten verteilen", false, cur.two_sided()).clicked() {
                app.exec("layout.balance", serde_json::json!({}));
            }
            if small(ui, k, Icon::Floating, "Freie Lage", "Ziehen verschiebt Punkte frei, statt sie umzuhängen (sonst: Umschalt + Ziehen). Alt beim Loslassen hängt um.", app.free_move, true).clicked() {
                app.free_move = !app.free_move;
                app.status = if app.free_move { "Freie Lage: Punkte per Ziehen frei verschieben".into() } else { "Ziehen hängt Punkte um".into() };
            }
        });
        // höchstens drei kleine Schaltflächen je Spalte, sonst liegt die vierte auf dem Gruppennamen
        column(ui, |ui| {
            let any = app.s.map.nodes.iter().any(|n| n.alive && n.offset.is_some());
            if small(ui, k, Icon::Balance, "Lage zurücksetzen", "Freie Verschiebung des Punkts samt Unterpunkten aufheben (Umschalt: ganze Map)", false, any).clicked() {
                let all = ui.input(|i| i.modifiers.shift);
                app.exec("node.resetPosition", serde_json::json!({"all": all}));
            }
            let bent = app.s.map.nodes.iter().any(|n| n.alive && n.bend.is_some()) || app.s.map.arrows.iter().any(|a| a.bend.is_some());
            if small(ui, k, Icon::Balance, "Linienform zurücksetzen", "Von Hand gebogene Linien wieder automatisch führen (Umschalt: ganze Map). Biegen: Punkt oder Beziehung wählen und die runden Ziehpunkte ziehen.", false, bent).clicked() {
                let all = ui.input(|i| i.modifiers.shift);
                app.exec("line.reset", serde_json::json!({"all": all}));
            }
        });
    });
    group(ui, k, "Form", |ui| {
        let cur = app.s.map.style.shape;
        let shapes = [
            (Shape::Underline, Icon::ShapeUnderline),
            (Shape::Rounded, Icon::ShapeRounded),
            (Shape::Rect, Icon::ShapeRect),
            (Shape::Capsule, Icon::ShapeCapsule),
            (Shape::Plain, Icon::ShapePlain),
        ];
        for chunk in shapes.chunks(3) {
            column(ui, |ui| {
                for (sh, icon) in chunk {
                    if small(ui, k, *icon, sh.label(), "Form der Unterpunkte", cur == *sh, true).clicked() {
                        app.exec("style.set", serde_json::json!({"shape": sh.id()}));
                    }
                }
            });
        }
    });
    group(ui, k, "Linie", |ui| {
        let cur = app.s.map.style.line;
        let st = app.s.map.style.clone();
        let lines = [(LineStyle::Curve, Icon::LineCurve), (LineStyle::Taper, Icon::LineTaper), (LineStyle::Elbow, Icon::LineElbow), (LineStyle::Straight, Icon::LineStraight)];
        column(ui, |ui| {
            for (ls, icon) in &lines[..3] {
                if small(ui, k, *icon, ls.label(), "Linienführung", cur == *ls, true).clicked() {
                    app.exec("style.set", serde_json::json!({"line": ls.id()}));
                }
            }
        });
        column(ui, |ui| {
            let (ls, icon) = lines[3];
            if small(ui, k, icon, ls.label(), "Linienführung", cur == ls, true).clicked() {
                app.exec("style.set", serde_json::json!({"line": ls.id()}));
            }
            if small(ui, k, Icon::LineCurve, "Farbige Linien", "Linien in Astfarbe statt grau", st.colored_lines, true).clicked() {
                app.exec("style.set", serde_json::json!({"coloredLines": !st.colored_lines}));
            }
            if small(ui, k, Icon::Rainbow, "Regenbogen", "Jeder Hauptast in eigener Farbe", st.rainbow, true).clicked() {
                app.exec("style.set", serde_json::json!({"rainbow": !st.rainbow}));
            }
        });
    });
}

/// Farben der Map als Hintergrund, Mittelpunkt und erste fünf Äste.
fn theme_choice(ui: &mut Ui, k: &Tok, theme: &Theme, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(218.0, 27.0), Sense::click());
    let name = crate::i18n::tr(theme.name);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    if ui.is_rect_visible(rect) {
        paint_fill(ui, rect, 4.0, &resp, k, on, true);
        let p = ui.painter();
        let swatches = [theme.background, theme.root_fill].into_iter().chain(theme.branches.iter().copied().take(5));
        for (i, color) in swatches.enumerate() {
            let square = Rect::from_center_size(rect.left_center() + vec2(12.0 + 14.0 * i as f32, 0.0), vec2(13.0, 15.0));
            p.rect_filled(square, 1.0, color);
            p.rect_stroke(square, 1.0, Stroke::new(0.5, k.text.gamma_multiply(0.25)), StrokeKind::Inside);
        }
        p.text(rect.left_center() + vec2(110.0, 0.0), Align2::LEFT_CENTER, name, FontId::proportional(12.5), k.text);
    }
    resp.on_hover_text(name)
}

/// Aussehen der ganzen Map: Designvorlage, Text, Fläche, Arbeitsfläche.
fn tab_style(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Design", |ui| {
        let designs = crate::theme::designs();
        let cur = app.current_design();
        // die ersten vier direkt, alle in der Galerie
        for d in designs.iter().take(4) {
            if design_card(app, ui, k, d, cur.as_deref() == Some(d.name)).clicked() {
                app.exec("style.design", serde_json::json!({"name": d.name}));
            }
        }
        column(ui, |ui| {
            let all = small(ui, k, Icon::Rainbow, "Alle Designs", "Alle Designvorlagen zeigen", false, true);
            egui::Popup::menu(&all).frame(gallery_frame(ui, k)).show(|ui| {
                ui.set_width(424.0);
                ui.label(RichText::new(crate::i18n::tr("Designvorlagen")).strong());
                ui.separator();
                gallery_scroll(ui, 100.0, 560.0).show(ui, |ui| {
                    let mut groups: Vec<&str> = Vec::new();
                    for d in &designs {
                        if !groups.contains(&d.group) {
                            groups.push(d.group);
                        }
                    }
                    for g in groups {
                        ui.add_space(4.0);
                        ui.label(RichText::new(crate::i18n::tr(g)).size(12.0).strong().color(k.text));
                        egui::Grid::new(("designs", g)).spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                            for (i, d) in designs.iter().filter(|d| d.group == g).enumerate() {
                                if design_card(app, ui, k, d, cur.as_deref() == Some(d.name)).clicked() {
                                    app.exec("style.design", serde_json::json!({"name": d.name}));
                                }
                                if i % 5 == 4 {
                                    ui.end_row();
                                }
                            }
                        });
                    }
                });
            });
            let colors = small(ui, k, Icon::Marker, "Farben", "Nur das Farbthema wechseln", false, true);
            egui::Popup::menu(&colors).frame(gallery_frame(ui, k)).show(|ui| {
                ui.set_width(462.0);
                ui.label(RichText::new(crate::i18n::tr("Farben")).strong());
                ui.separator();
                let active = app.s.map.style.theme.as_deref();
                let mut choice = None;
                gallery_scroll(ui, 140.0, 480.0).show(ui, |ui| {
                    egui::Grid::new("theme_colors").spacing(vec2(6.0, 3.0)).show(ui, |ui| {
                        for (i, theme) in app.themes.iter().enumerate() {
                            if theme_choice(ui, k, theme, active == Some(theme.name)).clicked() {
                                choice = Some(Some(theme.name));
                            }
                            if i % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
                });
                ui.separator();
                if ui.selectable_label(active.is_none(), crate::i18n::tr("Automatisch (hell/dunkel wie die Arbeitsfläche)")).clicked() {
                    choice = Some(None);
                }
                if let Some(name) = choice {
                    if name != active {
                        app.exec("style.set", serde_json::json!({"theme": name}));
                    }
                    ui.close();
                }
            });
        });
    });
    group(ui, k, "Text", |ui| {
        let numbering = app.s.map.style.numbering;
        ui.vertical(|ui| {
            ui.set_width(160.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add(egui::Label::new(egui::RichText::new(crate::i18n::tr("Schrift der ganzen Map")).size(11.5).color(k.dim)).extend());
            let cur = app.s.map.style.font.clone().unwrap_or_else(|| crate::fonts::DEFAULT.to_string());
            if let Some(choice) = font_picker(ui, "pj_font_map", &cur, false, false) {
                let v = choice.filter(|c| c != crate::fonts::DEFAULT);
                app.exec("style.set", serde_json::json!({"font": v}));
            }
            if small(ui, k, Icon::Numbering, "Nummerierung", "Hauptäste und Unterpunkte nummerieren (1., 1.1 …)", numbering, true).clicked() {
                app.exec("style.set", serde_json::json!({"numbering": !numbering}));
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::FontBigger, "Alles größer", "Alle Punkte der Map je eine Schriftgröße größer – die Verhältnisse bleiben", false, true).clicked() {
                app.run("font.allBigger");
            }
            if small(ui, k, Icon::FontSmaller, "Alles kleiner", "Alle Punkte der Map je eine Schriftgröße kleiner – die Verhältnisse bleiben", false, true).clicked() {
                app.run("font.allSmaller");
            }
        });
    });
    group(ui, k, "Fläche", |ui| {
        let st = app.s.map.style.clone();
        column(ui, |ui| {
            for (v, label) in [(0.7f32, "Kompakt"), (1.0, "Normal"), (1.4, "Weit")] {
                if small(ui, k, Icon::Spacing, label, "Abstand zwischen den Punkten", (st.spacing - v).abs() < 0.05, true).clicked() {
                    app.run(&format!("style.spacing.{v}"));
                }
            }
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Grid, "Raster", "Punktraster im Hintergrund", st.grid, true).clicked() {
                app.run("style.grid");
            }
            let bgb = small(ui, k, Icon::Marker, "Hintergrund", "Eigene Hintergrundfarbe", st.background.is_some(), true);
            egui::Popup::menu(&bgb).show(|ui| {
                ui.horizontal(|ui| {
                    for c in ["#ffffff", "#f6f1e8", "#eef6f8", "#f2f5ee", "#fff8ef", "#fbf9ff", "#1e1f22", "#0d1b2a"] {
                        let col = crate::theme::parse_hex(c).unwrap_or(Color32::GRAY);
                        if swatch(ui, col, st.background.as_deref() == Some(c), c).clicked() {
                            app.exec("style.set", serde_json::json!({"background": c}));
                        }
                    }
                    if swatch_none(ui, crate::theme::is_no_color(st.background.as_deref()))
                        .on_hover_text(crate::i18n::tr("Durchsichtig: Bild-Export ohne Hintergrundfläche"))
                        .clicked()
                    {
                        app.exec("style.set", serde_json::json!({"background": crate::theme::NO_COLOR}));
                    }
                });
                if ui.button(crate::i18n::tr("Wie das Design")).clicked() {
                    app.exec("style.set", serde_json::json!({"background": null}));
                }
            });
            let wmb = small(ui, k, Icon::Strike, "Wasserzeichen", "Text schwach über die ganze Map, auch in Export und Druck", st.watermark.is_some(), true);
            egui::Popup::menu(&wmb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(220.0);
                for w in ["Entwurf", "Vertraulich", "Intern", "Muster"] {
                    if ui.selectable_label(st.watermark.as_deref() == Some(crate::i18n::tr(w)), crate::i18n::tr(w)).clicked() {
                        app.exec("style.set", serde_json::json!({"watermark": crate::i18n::tr(w)}));
                    }
                }
                let id = ui.make_persistent_id("pj_wm_text");
                let mut t = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| st.watermark.clone().unwrap_or_default());
                let r = ui.add(egui::TextEdit::singleline(&mut t).hint_text(crate::i18n::tr("Eigener Text …")));
                ui.data_mut(|d| d.insert_temp(id, t.clone()));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    app.exec("style.set", serde_json::json!({"watermark": t}));
                }
                if ui.button(crate::i18n::tr("Kein Wasserzeichen")).clicked() {
                    app.exec("style.set", serde_json::json!({"watermark": null}));
                    ui.data_mut(|d| d.remove::<String>(id));
                }
            });
        });
    });
    group(ui, k, "Arbeitsfläche", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::Print, "Papier hell", "Map hell wie gedruckt, auch bei dunkler Oberfläche", app.canvas_mode == CanvasMode::Light, true).clicked() {
                app.run("view.paperLight");
            }
            if small(ui, k, Icon::Moon, "Papier dunkel", "Map auf dunklem Grund", app.canvas_mode == CanvasMode::Dark, true).clicked() {
                app.run("view.paperDark");
            }
            if small(ui, k, Icon::Panel, "Wie die Oberfläche", "Arbeitsfläche folgt hell/dunkel der Oberfläche", app.canvas_mode == CanvasMode::FollowUi, true).clicked() {
                app.run("view.paperUi");
            }
        });
    });
}

/// Eine Zahl erst am Ende der Eingabe als einzelnen Befehl übernehmen.
fn finish_paper_number(app: &mut Mindfrei, ui: &Ui, id: egui::Id, finished: bool) {
    if !matches!(app.paper_draft, Some((owner, _)) if owner == id) {
        return;
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        app.paper_draft = None;
    } else if finished {
        app.commit_paper_draft();
    }
}

/// Papierformat der Arbeitsfläche: Blatt in der Ansicht, gilt auch für Drucken und PDF.
fn paper_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{Orientation, PageSetup, PAPERS};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let (bw, bh) = app.last_layout.as_ref().map_or((400.0, 250.0), |l| (l.bounds.w, l.bounds.h));
    let short = ps.short_label(bw, bh);
    let label = format!("{}\n{}", crate::i18n::tr("Papier"), crate::i18n::tr_dyn(&short));
    let btn = big(ui, k, Icon::Paper, &label, "Papierformat der Arbeitsfläche (A4, A3, Letter, hoch oder quer, unbegrenzt) – gilt auch für Drucken und PDF", ps.canvas, true);
    egui::Popup::menu(&btn).frame(gallery_frame(ui, k)).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let id = egui::Popup::default_response_id(&btn);
        ui.set_width(344.0);
        ui.label(RichText::new(crate::i18n::tr("Papierformat")).strong().color(k.text));
        ui.separator();
        let mut pick: Option<String> = None;
        if ui.selectable_label(!ps.canvas, crate::i18n::tr("Unbegrenzt (ohne Blatt)")).clicked() {
            pick = Some("none".into());
        }
        if ui.selectable_label(ps.canvas && ps.paper == "custom", crate::i18n::tr("Frei wählbar …")).clicked() {
            pick = Some("custom".into());
        }
        if ps.paper == "custom" && ps.canvas {
            let (mut w, mut h) = match &app.paper_draft {
                Some((owner, PaperDraft::Size(w, h))) if *owner == id => (*w, *h),
                _ => ps.custom,
            };
            ui.horizontal(|ui| {
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
                let a = ui.add_sized([108.0, 25.0], egui::DragValue::new(&mut w).range(20.0..=5000.0).suffix(" mm"));
                ui.label("×");
                let b = ui.add_sized([108.0, 25.0], egui::DragValue::new(&mut h).range(20.0..=5000.0).suffix(" mm"));
                if a.changed() || b.changed() {
                    app.paper_draft = ((w, h) != ps.custom).then_some((id, PaperDraft::Size(w, h)));
                }
                finish_paper_number(app, ui, id, a.drag_stopped() || a.lost_focus() || b.drag_stopped() || b.lost_focus());
            });
        }
        ui.separator();
        gallery_scroll(ui, 300.0, 420.0).show(ui, |ui| {
            for (title, f) in [("DIN A", (|id: &str| id.starts_with('A') && id.len() == 2) as fn(&str) -> bool), ("DIN B", |id: &str| id.starts_with('B') && id.len() == 2), ("US und ANSI", |id: &str| id.len() > 2)] {
                ui.add_space(4.0);
                ui.label(RichText::new(crate::i18n::tr(title)).strong().size(12.0).color(k.dim));
                for p in PAPERS.iter().filter(|p| f(p.id)) {
                    if ui.selectable_label(ps.canvas && ps.paper == p.id, p.label).clicked() {
                        pick = Some(p.id.to_string());
                    }
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Ausrichtung"));
            for (o, id, name) in [(Orientation::Auto, "auto", "Automatisch"), (Orientation::Portrait, "portrait", "Hoch"), (Orientation::Landscape, "landscape", "Quer")] {
                if ui.radio(ps.orientation == o, crate::i18n::tr(name)).clicked() {
                    app.run(&format!("paper.{id}"));
                }
            }
        });
        let mut m = match &app.paper_draft {
            Some((owner, PaperDraft::Margin(v))) if *owner == id => *v,
            _ => ps.margin_mm,
        };
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Rand"));
            let slider = ui.add(egui::Slider::new(&mut m, 0.0..=40.0).show_value(false).fixed_decimals(0));
            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
            let number = ui.add_sized([85.0, 25.0], egui::DragValue::new(&mut m).range(0.0..=40.0).suffix(" mm"));
            if slider.changed() || number.changed() {
                app.paper_draft = (m != ps.margin_mm).then_some((id, PaperDraft::Margin(m)));
            }
            finish_paper_number(app, ui, id, slider.drag_stopped() || (slider.changed() && !slider.dragged()) || number.drag_stopped() || number.lost_focus());
        });
        ui.label(RichText::new(crate::i18n::tr("Drucken und PDF nutzen dasselbe Blatt.")).small().color(k.dim));
        if let Some(p) = pick.filter(|p| if p == "none" { ps.canvas } else { !ps.canvas || *p != ps.paper }) {
            app.commit_paper_draft();
            app.run(&format!("paper.{p}"));
        }
    });
}

/// Maßstab und Kopfzeile des Blatts.
fn page_extras(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{PageSetup, HEADER_FIELDS};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    column(ui, |ui| {
        orientation_button(app, ui, k);
        let label = if ps.fit_one { crate::i18n::tr("Maßstab: 1 Blatt").to_string() } else { crate::i18n::trf("Maßstab {} %", &[&format!("{:.0}", ps.scale_pct)]) };
        let sb = small(ui, k, Icon::Zoom100, &label, "Druckmaßstab: 100 % = Schrift so groß wie eingestellt; größer braucht mehr Seiten", false, true);
        egui::Popup::menu(&sb).frame(gallery_frame(ui, k)).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(278.0);
            ui.label(RichText::new(crate::i18n::tr("Druckmaßstab")).strong().color(k.text));
            ui.separator();
            let id = egui::Popup::default_response_id(&sb);
            let mut value = match &app.paper_draft {
                Some((owner, PaperDraft::Scale(v))) if *owner == id => *v,
                _ => ps.scale_pct,
            };
            let mut preset = None;
            egui::Grid::new("paper_scale").spacing(vec2(5.0, 5.0)).show(ui, |ui| {
                for (i, v) in [25.0f32, 50.0, 75.0, 100.0, 125.0, 150.0, 200.0, 300.0].into_iter().enumerate() {
                    let active = !ps.fit_one && (value - v).abs() < 0.5;
                    if ui.add_sized([65.0, 28.0], egui::Button::selectable(active, format!("{v:.0} %"))).clicked() {
                        preset = Some(v);
                    }
                    if i % 4 == 3 {
                        ui.end_row();
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Eigener:"));
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
                let r = ui.add_sized([92.0, 25.0], egui::DragValue::new(&mut value).range(10.0..=400.0).speed(1.0).suffix(" %"));
                if let Some(v) = preset {
                    value = v;
                }
                if preset.is_some() || r.changed() {
                    app.paper_draft = (ps.fit_one || !ps.canvas || value != ps.scale_pct).then_some((id, PaperDraft::Scale(value)));
                }
                finish_paper_number(app, ui, id, preset.is_some() || r.drag_stopped() || r.lost_focus());
            });
            ui.separator();
            if ui.selectable_label(ps.fit_one, crate::i18n::tr("Auf ein Blatt verkleinern")).clicked() {
                app.exec("style.paper", serde_json::json!({"fitOne": !ps.fit_one}));
                app.fit_next = true;
            }
        });
    });
    column(ui, |ui| {
        let hb = small(ui, k, Icon::Note, "Kopfzeile", "Kopfzeile auf jedem Blatt: links, Mitte, rechts – auch in Druck und PDF", ps.has_header(), true);
        egui::Popup::menu(&hb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(320.0);
            ui.label(RichText::new(crate::i18n::tr("Kopfzeile")).strong());
            let id = egui::Popup::default_response_id(&hb);
            let mut h = match &app.paper_draft {
                Some((_, PaperDraft::Header(h))) => h.clone(),
                _ => ps.header.clone(),
            };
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
            app.paper_draft = (h != ps.header).then_some((id, PaperDraft::Header(h)));
            if commit {
                app.commit_paper_draft();
            }
        });
        title_block_button(app, ui, k, &ps);
    });
}

/// Schriftkopf im Register Format › Seite: öffnet das Kontext-Register „Schriftkopf“.
fn title_block_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, ps: &crate::page::PageSetup) {
    let on = ps.title_block.visible();
    let b = small(ui, k, Icon::Table, "Schriftkopf", "Schriftkopf mit Titel, Projekt, Ersteller, Datum, Version und Blatt – Vorlage, Ecke und Felder im eigenen Register „Schriftkopf“", on || app.tb_tools, true);
    if b.clicked() {
        app.open_title_block(None);
    }
}

/// Kontext-Register „Schriftkopf“: Vorlagen, Lage, Felder.
fn tab_title_block(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{Corner, PageSetup, TbPages, HEADER_FIELDS, TITLE_BLOCK_MAX, TITLE_BLOCK_PRESETS};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    let tb = ps.title_block.clone();
    let n = tb.fields.len();
    let sel = app.tb_sel.filter(|&i| i < n);

    group(ui, k, "Schriftkopf", |ui| {
        if big(ui, k, Icon::Table, "Schriftkopf\nzeigen", "Schriftkopf auf dem Blatt ein- oder ausblenden – die Felder bleiben erhalten", tb.on, true).clicked() {
            app.commit_tb_edit();
            app.exec("style.paper", serde_json::json!({"titleBlock": {"on": !tb.on}}));
        }
    });

    group(ui, k, "Vorlagen", |ui| {
        for p in TITLE_BLOCK_PRESETS {
            let active = tb.on && p.matches(&tb.fields);
            if preset_tile(ui, k, p, active).clicked() {
                app.run(&format!("paper.tb.{}", p.id));
            }
        }
    });

    group(ui, k, "Position", |ui| {
        ui.allocate_ui_with_layout(vec2(0.0, BIG_H), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
            for row in [[Corner::TopLeft, Corner::TopRight], [Corner::BottomLeft, Corner::BottomRight]] {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for c in row {
                        let (_, id, name) = Corner::ALL.iter().find(|x| x.0 == c).copied().unwrap_or(Corner::ALL[0]);
                        if corner_button(ui, k, c, tb.corner == c, name).clicked() && tb.corner != c {
                            app.exec("style.paper", serde_json::json!({"titleBlock": {"corner": id}}));
                        }
                    }
                });
            }
        });
        column(ui, |ui| {
            for (pg, id, name, tip) in [
                (TbPages::All, "all", "Jedes Blatt", "Auf jedem Blatt"),
                (TbPages::First, "first", "Erstes Blatt", "Nur auf dem ersten Blatt"),
                (TbPages::Last, "last", "Letztes Blatt", "Nur auf dem letzten Blatt"),
            ] {
                if small(ui, k, Icon::Paper, name, tip, tb.pages == pg, true).clicked() && tb.pages != pg {
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"pages": id}}));
                }
            }
        });
    });

    group(ui, k, "Felder", |ui| {
        if big(ui, k, Icon::Plus, "Feld\nhinzufügen", "Neues Feld hinter dem gewählten Feld (oder am Ende) und gleich beschriften", false, n < TITLE_BLOCK_MAX).clicked() {
            app.commit_tb_edit();
            let at = sel.map_or(n, |i| i + 1);
            if app.exec("style.paper", serde_json::json!({"titleBlock": {"add": [crate::i18n::tr("Feld").to_string(), ""], "at": at}})).is_some() {
                app.start_tb_edit(at);
            }
        }
        column(ui, |ui| {
            if small(ui, k, Icon::Edit, "Bearbeiten", "Gewähltes Feld auf dem Blatt bearbeiten (oder Feld doppelklicken)", app.tb_edit.is_some(), sel.is_some()).clicked() {
                if let Some(i) = sel {
                    app.start_tb_edit(i);
                }
            }
            if small(ui, k, Icon::Delete, "Entfernen", "Gewähltes Feld aus dem Schriftkopf entfernen", false, sel.is_some() && n > 1).clicked() {
                if let Some(i) = sel {
                    app.tb_edit = None;
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"remove": i}}));
                    app.tb_sel = if n > 1 { Some(i.min(n - 2)) } else { None };
                }
            }
            let all = small(ui, k, Icon::Outline, "Alle Felder", "Alle Felder als Liste bearbeiten", false, true);
            all_fields_popup(app, k, &all, &tb);
        });
        column(ui, |ui| {
            if small(ui, k, Icon::Up, "Nach vorne", "Gewähltes Feld eine Stelle nach vorne (das erste Feld ist der Titel)", false, sel.is_some_and(|i| i > 0)).clicked() {
                if let Some(i) = sel {
                    app.commit_tb_edit();
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"move": {"from": i, "to": i - 1}}}));
                    app.tb_sel = Some(i - 1);
                }
            }
            if small(ui, k, Icon::Down, "Nach hinten", "Gewähltes Feld eine Stelle nach hinten", false, sel.is_some_and(|i| i + 1 < n)).clicked() {
                if let Some(i) = sel {
                    app.commit_tb_edit();
                    app.exec("style.paper", serde_json::json!({"titleBlock": {"move": {"from": i, "to": i + 1}}}));
                    app.tb_sel = Some(i + 1);
                }
            }
            let ph = small(ui, k, Icon::Formula, "Platzhalter", "Automatischen Inhalt in das gewählte Feld einfügen: Titel, Datum, Seite …", false, sel.is_some() || app.tb_edit.is_some());
            egui::Popup::menu(&ph).show(|ui| {
                ui.set_min_width(260.0);
                for (f, tip) in HEADER_FIELDS {
                    let text = format!("{}  –  {}", f, crate::i18n::tr(tip));
                    if ui.selectable_label(false, text).clicked() {
                        if let Some(e) = app.tb_edit.as_mut() {
                            e.value.push_str(f);
                        } else if let Some(i) = sel {
                            let v = format!("{}{}", tb.fields[i].1, f);
                            app.exec("style.paper", serde_json::json!({"titleBlock": {"set": {"index": i, "value": v}}}));
                        }
                    }
                }
            });
        });
    });

    group(ui, k, "Schließen", |ui| {
        if big(ui, k, Icon::Close, "Schriftkopf\nschließen", "Zurück zur Map (Esc oder Klick neben den Schriftkopf)", false, true).clicked() {
            app.close_title_block();
        }
    });
}

/// Vorlage als Kachel mit kleinem Bild des Kastens.
fn preset_tile(ui: &mut Ui, k: &Tok, p: &crate::page::TbPreset, active: bool) -> egui::Response {
    let name = crate::i18n::tr(p.name);
    let (rect, resp) = ui.allocate_exact_size(vec2(66.0, BIG_H), Sense::click());
    if ui.is_rect_visible(rect) {
        keytips::register(ui.ctx(), p.name, rect);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, name));
    paint_fill(ui, rect, 5.0, &resp, k, active, true);
    let pt = ui.painter();
    if active {
        pt.rect_stroke(rect, 5.0, Stroke::new(1.0, k.accent.gamma_multiply(0.6)), StrokeKind::Inside);
    }
    // Kasten wie auf dem Blatt: Titel oben, darunter Felder in drei Spalten
    let rest = p.fields.len().saturating_sub(1);
    let rows = rest.div_ceil(3).max(1);
    let box_w = 50.0;
    let title_h = 9.0;
    let row_h = ((34.0 - title_h) / rows as f32).min(7.0);
    let h = title_h + rows as f32 * row_h * (rest > 0) as u8 as f32;
    let b = Rect::from_min_size(pos2(rect.center().x - box_w / 2.0, rect.top() + 6.0 + (36.0 - h) / 2.0), vec2(box_w, h));
    pt.rect_filled(b, 1.0, if k.dark { Color32::from_gray(245) } else { Color32::WHITE });
    let ink = Color32::from_gray(70);
    let thin = Stroke::new(0.8, Color32::from_gray(150));
    pt.rect_filled(Rect::from_min_size(b.min + vec2(3.0, 3.0), vec2(box_w * 0.55, 3.0)), 1.0, k.accent);
    for r in 0..rows.min(if rest > 0 { rows } else { 0 }) {
        let y = b.top() + title_h + r as f32 * row_h;
        pt.line_segment([pos2(b.left(), y), pos2(b.right(), y)], thin);
        let in_row = (rest - r * 3).min(3);
        let cw = box_w / 3.0;
        for c in 0..in_row {
            let x = b.left() + c as f32 * cw;
            if c > 0 {
                pt.line_segment([pos2(x, y), pos2(x, y + row_h)], thin);
            }
            let w = if c + 1 == in_row { box_w - c as f32 * cw } else { cw };
            pt.line_segment([pos2(x + 2.0, y + row_h * 0.6), pos2(x + (w * 0.6).min(w - 3.0), y + row_h * 0.6)], Stroke::new(1.0, ink.gamma_multiply(0.7)));
        }
    }
    pt.rect_stroke(b, 1.0, Stroke::new(1.0, ink), StrokeKind::Middle);
    pt.text(pos2(rect.center().x, rect.top() + 50.0), Align2::CENTER_TOP, name, FontId::proportional(12.0), k.text);
    resp.on_hover_text(crate::i18n::tr(p.tip))
}

/// Ecke als kleines Blatt mit markiertem Kasten.
fn corner_button(ui: &mut Ui, k: &Tok, c: crate::page::Corner, on: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 33.0), Sense::click());
    paint_fill(ui, rect, 4.0, &resp, k, on, true);
    let pt = ui.painter();
    if on {
        pt.rect_stroke(rect, 4.0, Stroke::new(1.0, k.accent.gamma_multiply(0.6)), StrokeKind::Inside);
    }
    let page = Rect::from_center_size(rect.center(), vec2(24.0, 19.0));
    pt.rect_filled(page, 1.0, if k.dark { Color32::from_gray(235) } else { Color32::WHITE });
    pt.rect_stroke(page, 1.0, Stroke::new(1.0, k.dim), StrokeKind::Middle);
    let s = vec2(11.0, 6.0);
    let x = if c.right() { page.right() - 2.0 - s.x } else { page.left() + 2.0 };
    let y = if c.bottom() { page.bottom() - 2.0 - s.y } else { page.top() + 2.0 };
    pt.rect_filled(Rect::from_min_size(pos2(x, y), s), 1.0, if on { k.accent } else { k.dim });
    resp.on_hover_text(crate::i18n::tr(tip))
}

/// Alle Felder als Liste: Bezeichnung und Inhalt nebeneinander.
fn all_fields_popup(app: &mut Mindfrei, k: &Tok, b: &egui::Response, tb: &crate::page::TitleBlock) {
    use crate::page::{HEADER_FIELDS, TITLE_BLOCK_MAX};
    let id = egui::Popup::default_response_id(b);
    if b.clicked() {
        app.commit_tb_edit();
    }
    egui::Popup::menu(b).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(420.0);
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0, k.border);
        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::new(1.0, k.accent);
        // Bearbeitung mit übersetzten Bezeichnungen; unverändert bleibt der Schlüssel erhalten
        let mut rows = match &app.paper_draft {
            Some((_, PaperDraft::Fields(fields))) => fields.clone(),
            _ => tb.fields.clone(),
        };
        let mut commit = false;
        let mut remove = None;
        let height = (ui.ctx().content_rect().height() - 320.0).clamp(100.0, 480.0);
        ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::vertical().id_salt("title_fields").max_height(height).show(ui, |ui| {
            egui::Grid::new("pj_tb_grid").num_columns(3).spacing(vec2(6.0, 4.0)).show(ui, |ui| {
                ui.label(RichText::new(crate::i18n::tr("Bezeichnung")).small().color(k.dim));
                ui.label(RichText::new(crate::i18n::tr("Inhalt")).small().color(k.dim));
                ui.end_row();
                let can_remove = rows.len() > 1;
                for (i, (l, v)) in rows.iter_mut().enumerate() {
                    let mut label = crate::i18n::tr_dyn(l);
                    let response = ui.add(egui::TextEdit::singleline(&mut label).desired_width(130.0));
                    if response.changed() {
                        *l = label;
                    }
                    commit |= response.lost_focus();
                    commit |= ui.add(egui::TextEdit::singleline(v).desired_width(220.0).hint_text(if i == 0 { "{titel}" } else { "" })).lost_focus();
                    if ui.add_enabled(can_remove, egui::Button::new("×").small()).on_hover_text(crate::i18n::tr("Feld entfernen")).clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(i) = remove {
            rows.remove(i);
            commit = true;
        }
        if ui.add_enabled(rows.len() < TITLE_BLOCK_MAX, egui::Button::new(crate::i18n::tr("Feld hinzufügen"))).clicked() {
            rows.push(("Feld".to_string(), String::new()));
            commit = true;
        }
        ui.label(RichText::new(crate::i18n::tr("Das erste Feld steht groß über die ganze Breite. Platzhalter im Inhalt:")).small().color(k.dim));
        ui.horizontal_wrapped(|ui| {
            for (f, tip) in HEADER_FIELDS {
                ui.label(RichText::new(*f).small().monospace()).on_hover_text(crate::i18n::tr(tip));
            }
        });
        if rows.is_empty() {
            return;
        }
        app.paper_draft = (rows != tb.fields).then_some((id, PaperDraft::Fields(rows)));
        if commit {
            app.commit_paper_draft();
        }
    });
}

/// Hoch, quer oder passend zur Map.
fn orientation_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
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

/// Vorschau einer Designvorlage: Farben, Form und Linie.
/// Große Schaltfläche mit Vorschau der aktuellen Anordnung; öffnet alle 22 Anordnungen.
fn layout_button(ui: &mut Ui, k: &Tok, cur: LayoutKind) -> egui::Response {
    // „▾“ fehlt in der Oberflächenschrift; der Pfeil wird deshalb als Symbol gezeichnet
    let label = crate::i18n::tr("Weitere");
    let (rect, resp) = ui.allocate_exact_size(vec2(64.0, BIG_H), Sense::click());
    keytips::register(ui.ctx(), label, rect);
    paint_fill(ui, rect, 5.0, &resp, k, false, true);
    let p = ui.painter();
    layout_thumb(p, Rect::from_center_size(pos2(rect.center().x, rect.top() + 20.0), vec2(46.0, 30.0)), cur, k.accent, k.text);
    p.text(pos2(rect.center().x, rect.top() + 39.0), Align2::CENTER_TOP, label, FontId::proportional(12.5), k.text);
    icons::paint(p, Rect::from_center_size(pos2(rect.center().x, rect.top() + 61.0), vec2(10.0, 10.0)), Icon::Chevron, k.dim, k.dim);
    resp.on_hover_text(crate::i18n::tr("Alle 22 Anordnungen zeigen"))
}

const LAYOUT_W: f32 = 108.0;

fn layout_card(ui: &mut Ui, k: &Tok, kind: LayoutKind, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(LAYOUT_W, 79.0), Sense::click());
    paint_fill(ui, rect, 6.0, &resp, k, on, true);
    let p = ui.painter();
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if on { k.accent } else { k.border }), StrokeKind::Inside);
    layout_thumb(p, Rect::from_center_size(rect.center_top() + vec2(0.0, 24.0), vec2(84.0, 40.0)), kind, k.accent, k.text);
    let label = crate::i18n::tr(kind.label());
    let mut job = egui::text::LayoutJob::simple(label.to_owned(), FontId::proportional(11.5), k.text, LAYOUT_W - 6.0);
    job.wrap.max_rows = 2;
    job.halign = Align::Center;
    let galley = p.layout_job(job);
    p.galley(rect.center_bottom() - vec2(0.0, 17.0 + galley.size().y * 0.5), galley, k.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    resp.on_hover_text(crate::i18n::tr(kind.label()))
}

/// Vorschau einer Anordnung: dieselbe Berechnung wie die Map, an einer kleinen Beispiel-Map.
pub fn layout_thumb(p: &egui::Painter, r: Rect, kind: LayoutKind, accent: Color32, line: Color32) {
    use crate::layout::{self, Dir};
    let mut m = crate::model::Map::new("");
    for i in 0..4 {
        let b = m.add_child(m.root, "");
        if i % 2 == 1 {
            m.nodes[b].side = crate::model::Side::Left;
        }
        for _ in 0..2 {
            m.add_child(b, "");
        }
    }
    let l = layout::compute(&m, kind, &|_, d| if d == 0 { (54.0, 22.0) } else if d == 1 { (40.0, 14.0) } else { (30.0, 10.0) });
    let b = l.bounds;
    let s = (r.width() / b.w.max(1.0)).min(r.height() / b.h.max(1.0));
    let off = r.center() - vec2((b.x + b.w / 2.0) * s, (b.y + b.h / 2.0) * s);
    let tp = |x: f32, y: f32| pos2(off.x + x * s, off.y + y * s);
    let stroke = Stroke::new(1.0, line.gamma_multiply(0.7));
    for a in &l.axes {
        let pts: Vec<Pos2> = a.iter().map(|&(x, y)| tp(x, y)).collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.6, accent)));
    }
    for q in &l.placed {
        let Some(par) = m.nodes[q.id].parent else { continue };
        let Some(pp) = l.get(par) else { continue };
        if let Some(pts) = l.link(q.id) {
            p.add(egui::Shape::line(pts.iter().map(|&(x, y)| tp(x, y)).collect(), stroke));
        } else if q.dir == Dir::Spine {
            if l.axes.is_empty() && !matches!(kind, LayoutKind::Fishbone | LayoutKind::FishboneLeft) {
                p.line_segment([tp(pp.rect.right(), pp.rect.center().1), tp(q.rect.x, q.rect.center().1)], Stroke::new(1.6, accent));
            } else if l.axes.is_empty() {
                let y = pp.rect.center().1;
                let x = q.rect.center().0;
                p.line_segment([tp(pp.rect.center().0.min(x).max(l.bounds.x), y), tp(pp.rect.center().0.max(x).min(l.bounds.right()), y)], Stroke::new(1.6, accent));
                p.line_segment([tp(x, y), tp(x, q.rect.center().1)], stroke);
            }
        } else if let Some((a, c)) = draw::edge_points(pp, q, crate::model::Shape::Rect) {
            let (a, c) = (tp(a.0, a.1), tp(c.0, c.1));
            if matches!(q.dir, Dir::List | Dir::ListUp) {
                p.add(egui::Shape::line(vec![a, pos2(a.x, c.y), c], stroke));
            } else {
                p.line_segment([a, c], stroke);
            }
        }
    }
    for q in &l.placed {
        let rr = Rect::from_min_max(tp(q.rect.x, q.rect.y), tp(q.rect.right(), q.rect.bottom()));
        let fill = if q.depth == 0 { accent } else if q.depth == 1 { accent.gamma_multiply(0.55) } else { line.gamma_multiply(0.35) };
        p.rect_filled(rr, 1.5, fill);
    }
}

fn design_card(app: &Mindfrei, ui: &mut Ui, k: &Tok, d: &crate::theme::Design, on: bool) -> egui::Response {
    let t = app.themes.iter().find(|t| t.name == d.theme).cloned().unwrap_or_else(|| app.theme().clone());
    let (rect, resp) = ui.allocate_exact_size(vec2(76.0, BIG_H), Sense::click());
    if ui.is_rect_visible(rect) {
        keytips::register(ui.ctx(), d.name, rect);
    }
    let p = ui.painter();
    if on || resp.hovered() {
        p.rect_filled(rect, 5.0, if on { k.pressed } else { k.hover });
    }
    let prev = Rect::from_min_size(rect.min + vec2(5.0, 4.0), vec2(66.0, 44.0));
    p.rect_filled(prev, 4.0, t.background);
    p.rect_stroke(prev, 4.0, Stroke::new(if on { 2.0 } else { 1.0 }, if on { k.accent } else { k.border }), StrokeKind::Outside);
    let c = prev.center();
    for (i, (dx, dy)) in [(1.0f32, -1.0f32), (1.0, 0.0), (1.0, 1.0), (-1.0, -0.6), (-1.0, 0.6)].iter().enumerate() {
        let col = if d.rainbow { t.branches[i % t.branches.len()] } else { t.branches[0] };
        let lc = if d.colored_lines { col } else { draw::mix(t.muted, t.background, 0.3) };
        let a = c + vec2(dx * 11.0, 0.0);
        let b = c + vec2(dx * 21.0, dy * 13.0);
        let mx = (a.x + b.x) / 2.0;
        match d.line {
            LineStyle::Straight => {
                p.line_segment([a, b], Stroke::new(1.4, lc));
            }
            LineStyle::Elbow => {
                p.add(egui::Shape::line(vec![a, pos2(mx, a.y), pos2(mx, b.y), b], Stroke::new(1.4, lc)));
            }
            _ => {
                p.add(egui::epaint::CubicBezierShape::from_points_stroke([a, pos2(mx, a.y), pos2(mx, b.y), b], false, Color32::TRANSPARENT, Stroke::new(if d.line == LineStyle::Taper { 2.0 } else { 1.4 }, lc)));
            }
        }
        let leaf = Rect::from_center_size(b + vec2(dx * 6.0, 0.0), vec2(11.0, 5.0));
        match d.shape {
            Shape::Underline => {
                p.line_segment([leaf.left_bottom(), leaf.right_bottom()], Stroke::new(1.2, col));
            }
            Shape::Plain => {}
            Shape::Capsule => {
                p.rect_filled(leaf, 2.5, draw::mix(t.background, col, 0.35));
            }
            Shape::Rect => {
                p.rect_filled(leaf, 0.5, draw::mix(t.background, col, 0.35));
            }
            Shape::Rounded => {
                p.rect_filled(leaf, 1.5, draw::mix(t.background, col, 0.35));
            }
        }
    }
    p.rect_filled(Rect::from_center_size(c, vec2(20.0, 9.0)), 4.5, t.root_fill);
    // Name in der Schrift des Designs
    let fam = egui::FontFamily::Name(d.font.unwrap_or(crate::fonts::DEFAULT).into());
    let mut job = egui::text::LayoutJob::simple(crate::i18n::tr(d.name).to_owned(), FontId::new(12.5, fam), k.text, rect.width() - 4.0);
    job.wrap.max_rows = 1;
    let galley = p.layout_job(job);
    p.galley(rect.center_bottom() - vec2(galley.size().x * 0.5, 11.0 + galley.size().y * 0.5), galley, k.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, crate::i18n::tr(d.name)));
    use crate::i18n::tr;
    resp.on_hover_text(crate::i18n::trf("Design „{}“ – Farben „{}“, {}, {}, Schrift {}", &[&tr(d.name), &tr(d.theme), &tr(d.shape.label()), &tr(d.line.label()), &d.font.unwrap_or(crate::fonts::DEFAULT)]))
}


fn tab_view(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Ansichten", |ui| {
        if big(ui, k, Icon::LayoutMind, "Mindmap", "Map zeichnen", app.view == View::Map, true).clicked() {
            app.view = View::Map;
        }
        if big(ui, k, Icon::Outline, "Gliede-\nrung", "Als Gliederung bearbeiten", app.view == View::Outline, true).clicked() {
            app.view = View::Outline;
        }
        if big(ui, k, Icon::Gantt, "Gantt", "Aufgaben mit Start und Ende als Balken", app.view == View::Gantt, true).clicked() {
            app.view = View::Gantt;
        }
        if big(ui, k, Icon::Brainstorm, "Brain-\nstorming", "Ideen schnell sammeln und in Gruppen ziehen", app.view == View::Brainstorm, true).clicked() {
            app.run("view.brainstorm");
        }
        if big(ui, k, Icon::Kanban, "Kanban", "Hauptäste als Spalten, Unterpunkte als Karten", app.view == View::Kanban, true).clicked() {
            app.run("view.kanban");
        }
        if big(ui, k, Icon::Present, "Präsen-\ntation", "Vollbild: eine Folie je Hauptast (F5)", false, true).clicked() {
            app.run("view.present");
        }
        if big(ui, k, Icon::Focus, "Fokus", "Nur den ausgewählten Teilbaum zeigen", app.view_root.is_some(), true).clicked() {
            app.run("view.focus");
        }
    });
    group(ui, k, "Zoom", |ui| {
        if big(ui, k, Icon::Fit, "Einpassen", &keys("Ganze Map zeigen (⌘0)"), false, true).clicked() {
            app.fit_next = true;
        }
        if big(ui, k, Icon::Selection, "Auswahl\nzeigen", "Auf die ausgewählten Punkte zoomen", false, true).clicked() {
            app.run("view.selection");
        }
        column(ui, |ui| {
            if small(ui, k, Icon::ZoomIn, "Vergrößern", &keys("Vergrößern (⌘+)"), false, true).clicked() {
                app.zoom = (app.zoom * 1.2).min(4.0);
            }
            if small(ui, k, Icon::ZoomOut, "Verkleinern", &keys("Verkleinern (⌘-)"), false, true).clicked() {
                app.zoom = (app.zoom / 1.2).max(0.15);
            }
            if small(ui, k, Icon::Zoom100, &format!("100 %  ({:.0} %)", app.zoom * 100.0), "Originalgröße", false, true).clicked() {
                app.zoom = 1.0;
                app.center_on = Some(app.s.sel);
            }
        });
    });
    group(ui, k, "Gliederung", |ui| {
        if big(ui, k, Icon::CollapseAll, "Alles\neinklappen", "Alle Äste einklappen", false, true).clicked() {
            app.set_fold_all(true);
        }
        if big(ui, k, Icon::ExpandAll, "Alles\nausklappen", "Alle Äste ausklappen", false, true).clicked() {
            app.set_fold_all(false);
        }
        column(ui, |ui| {
            for lv in 1..=3 {
                if small(ui, k, Icon::Level, &crate::i18n::trf("Ebene {}", &[&lv]), &crate::i18n::trf("Nur bis Ebene {} zeigen", &[&lv]), false, true).clicked() {
                    app.exec("view.showLevel", serde_json::json!({"level": lv}));
                    app.fit_next = true;
                }
            }
        });
    });
    group(ui, k, "Fenster", |ui| {
        column(ui, |ui| {
            if small(ui, k, Icon::Panel, "Eigenschaften", "Seitenleiste mit Text, Notiz, Aufgabe …", app.show_panel, true).clicked() {
                app.show_panel = !app.show_panel;
            }
            if small(ui, k, Icon::Ribbon, "Menüband minimieren", "Nur die Register zeigen (Doppelklick auf ein Register)", false, true).clicked() {
                app.ribbon_collapsed = true;
            }
            if small(ui, k, Icon::Minimap, "Übersichtskarte", "Kleine Gesamtansicht unten rechts", app.minimap, true).clicked() {
                app.run("view.minimap");
            }
        });
        if big(ui, k, Icon::Zen, "Zen-\nModus", "Ablenkungsfrei im Vollbild (F11, Esc beendet)", app.zen, true).clicked() {
            app.run("view.zen");
        }
    });
}

fn tab_help(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    group(ui, k, "Erste Schritte", |ui| {
        if big(ui, k, Icon::Command, "Befehl\nsuchen", "Jeden Befehl über seinen Namen finden und ausführen (Alt+Q)", app.palette.is_some(), true).clicked() {
            app.run("find.command");
        }
        if big(ui, k, Icon::Home, "Vorlagen", "Neue Mindmap aus einer Vorlage anlegen", false, true).clicked() {
            app.commit_edit();
            app.backstage = Some(super::backstage::Page::New);
        }
    });
    group(ui, k, "Hilfe", |ui| {
        if big(ui, k, Icon::Keyboard, "Tasten-\nkürzel", "Alle Tastenkürzel anzeigen", app.show_help, true).clicked() {
            app.run("help.keys");
        }
        if big(ui, k, Icon::Info, "Über\nMindfrei", "Version und Lizenz", app.show_about, true).clicked() {
            app.run("help.about");
        }
        if big(ui, k, Icon::Settings, "Einstel-\nlungen", "Sprache, Darstellung, Schriften, Bearbeiten, Speichern, Updates …", false, true).clicked() {
            app.run("file.options");
        }
        if big(ui, k, Icon::Update, "Nach\nUpdates", "Auf GitHub nach einer neuen Version suchen und installieren", false, !cfg!(target_arch = "wasm32")).clicked() {
            app.run("help.update");
        }
    });
}

/// Markierungs- bzw. Füllfarben: `None` wie das Design, „none“ keine Füllung.
pub const MARKERS: [(&str, Option<&str>); 7] = [
    ("Standard (wie das Design)", None),
    ("rosa", Some("#f7dcdc")),
    ("gelb", Some("#fbefb3")),
    ("grün", Some("#d6f0dc")),
    ("blau", Some("#d8e7f8")),
    ("lila", Some("#e6dcf5")),
    ("Keine Farbe", Some(crate::theme::NO_COLOR)),
];


/// Auswahlliste der mitgelieferten Schriften, jede in ihrer eigenen Schrift.
/// Rückgabe: Some(None) = Standard/„wie die Map“, Some(Some(name)) = Schrift gewählt.
pub fn font_picker(ui: &mut egui::Ui, id: &str, shown: &str, inherited: bool, with_inherit: bool) -> Option<Option<String>> {
    let mut out = None;
    let label = if inherited && with_inherit { format!("{shown} ({})", crate::i18n::tr("Map")) } else { shown.to_string() };
    egui::ComboBox::from_id_salt(id).width(134.0).selected_text(egui::RichText::new(label).family(egui::FontFamily::Name(shown.into()))).height(420.0).show_ui(ui, |ui| {
        if with_inherit && ui.selectable_label(inherited, crate::i18n::tr("Wie die Map")).clicked() {
            out = Some(None);
        }
        let mut group = "";
        for (name, g, _, _) in crate::fonts::FONTS {
            if *g != group {
                group = g;
                ui.label(egui::RichText::new(crate::i18n::tr(g)).small().weak());
            }
            let text = egui::RichText::new(*name).size(15.0).family(egui::FontFamily::Name((*name).into()));
            if ui.selectable_label(!inherited && *name == shown, text).clicked() {
                out = Some(Some(name.to_string()));
            }
        }
    });
    out
}


/// Größenfeld wie in GridCraft: Zahl eintippen und Enter, oder aus der Liste wählen.
/// Gleicher Rahmen, gleiche Höhe und Schrift wie die Schriftart-Auswahl daneben, Pfeil im Feld.
fn size_box(ui: &mut Ui, pt: f32) -> Option<f32> {
    let mut out = None;
    let current = format!("{}", (pt * 2.0).round() / 2.0);
    let id = ui.make_persistent_id("pj_size_box");
    let mut text = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| current.clone());
    let pad = ui.spacing().button_padding;
    let h = ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Button) + 2.0 * pad.y);
    let (rect, frame) = ui.allocate_exact_size(vec2(50.0, h), Sense::hover());
    let arrow_w = ui.spacing().icon_width + pad.x;
    let text_rect = Rect::from_min_max(rect.min + vec2(pad.x, 0.0), pos2(rect.right() - arrow_w, rect.bottom()));
    let arrow_rect = Rect::from_min_max(pos2(rect.right() - arrow_w, rect.top()), rect.max);
    let edit = egui::TextEdit::singleline(&mut text)
        .frame(egui::Frame::NONE)
        .font(egui::TextStyle::Button)
        .margin(egui::Margin::ZERO)
        .align(egui::Align2::LEFT_CENTER)
        .id(id.with("edit"));
    let r = ui.put(text_rect, edit);
    ui.advance_cursor_after_rect(rect);
    let arrow = ui.interact(arrow_rect, id.with("arrow"), Sense::click());
    // Rahmen wie bei der Auswahlliste: Zustand aus Feld und Pfeil zusammen
    let hovered = frame.hovered() || r.hovered() || arrow.hovered();
    let w = ui.visuals().widgets.clone();
    let style = if r.has_focus() || arrow.is_pointer_button_down_on() { &w.active } else if hovered { &w.hovered } else { &w.inactive };
    let painter = ui.painter();
    painter.rect(rect, style.corner_radius, egui::Color32::TRANSPARENT, if r.has_focus() { ui.visuals().selection.stroke } else { style.bg_stroke }, StrokeKind::Inside);
    let c = arrow_rect.center() - vec2(pad.x * 0.5, 0.0);
    let s = ui.spacing().icon_width * 0.32;
    painter.add(egui::Shape::convex_polygon(vec![c + vec2(-s, -s * 0.5), c + vec2(s, -s * 0.5), c + vec2(0.0, s * 0.6)], style.fg_stroke.color, Stroke::NONE));
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            if let Ok(v) = text.trim().replace(',', ".").parse::<f32>() {
                out = Some(v.clamp(6.0, 96.0));
            }
        }
    }
    r.on_hover_text(crate::i18n::tr("Schriftgröße"));
    let arrow = arrow.on_hover_text(crate::i18n::tr("Schriftgröße"));
    egui::Popup::menu(&arrow).show(|ui| {
        ui.set_min_width(46.0);
        for v in crate::model::FONT_SIZES {
            if ui.selectable_label((v - pt).abs() < 0.25, format!("{}", v as i32)).clicked() {
                out = Some(v);
            }
        }
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_first_group_leaves_room_for_more() {
        assert_eq!(overflow_cut(&[700.0, 100.0], 724.0), 0);
        assert_eq!(overflow_cut(&[658.0, 100.0], 724.0), 1);
    }

    #[test]
    fn tabs_stay_put_and_only_double_click_collapses() {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        let mut frame = |events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760.0, 500.0))),
                events,
                ..Default::default()
            };
            let mut tabs = Vec::new();
            let mut out = ctx.run_ui(input, |ui| {
                tabs = tab_row(&mut app, ui, &Tok::palette(false)).0;
            });
            out.textures_delta.clear();
            (tabs, app.ribbon_tab, app.ribbon_collapsed)
        };
        let (tabs, _, _) = frame(vec![]);
        assert!(tabs.last().unwrap().1.right() < 600.0);
        let pos = tabs[2].1.center();
        let mut click = || {
            let button = |pressed| egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE,
            };
            frame(vec![egui::Event::PointerMoved(pos), button(true)]);
            frame(vec![button(false)])
        };
        assert_eq!(click(), (tabs.clone(), 2, false));
        assert_eq!(click(), (tabs, 2, true));
    }
}
