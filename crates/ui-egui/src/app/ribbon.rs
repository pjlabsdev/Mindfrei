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
    if r.width() < lw + 8.0 {
        ui.add_space(lw + 8.0 - r.width());
        r.max.x = r.min.x + lw + 8.0;
    }
    let label_y = top + BIG_H + 13.0;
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
                        big(ui, &k, Icon::Next, "Weitere", "Weitere Gruppen dieses Registers (Fenster zu schmal)", false, true)
                    });
                    let max_w = (ui.ctx().content_rect().width() - 40.0).max(300.0);
                    app.keytips.overflow = Some((more.inner.rect, egui::Popup::default_response_id(&more.inner)));
                    let popup = egui::Popup::menu(&more.inner);
                    let popup = if app.keytips.more { popup.open(true) } else { popup };
                    popup.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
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
                                    ui.horizontal(|ui| draw_tab(app, ui, &k, tab));
                                });
                                let e = end.min(got.len());
                                if start < e {
                                    measured[start..e].copy_from_slice(&got[start..e]);
                                }
                                start = end;
                            }
                        });
                    });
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
        _ => tab_help(app, ui, k),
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
                let name = crate::i18n::tr(name);
                [family(true), FontFamily::Proportional].into_iter().map(|font| {
                    ui.painter().layout_no_wrap(name.into(), FontId::new(13.5, font), k.text).size().x
                }).fold(0.0, f32::max)
            });
            let padding = ((ui.available_width() - widths.iter().sum::<f32>() - 240.0) / TABS.len() as f32).clamp(6.0, 22.0);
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
                    for name in draw::ICON_GROUPS[row].1 {
                        icon_cell(app, ui, k, name);
                    }
                });
            }
        });
        column(ui, |ui| {
            let more = small(ui, k, Icon::Smiley, "Weitere", "Zeichen, Gesichter und mehr", false, true);
            egui::Popup::menu(&more).show(|ui| {
                for (title, names) in draw::ICON_GROUPS.iter().skip(3) {
                    ui.label(RichText::new(crate::i18n::tr(title)).size(11.5).color(k.dim));
                    ui.horizontal(|ui| {
                        for name in *names {
                            icon_cell(app, ui, k, name);
                        }
                    });
                }
            });
            if small(ui, k, Icon::Delete, "Entfernen", "Alle Symbole des Punkts entfernen", false, !app.s.map.nodes[app.s.sel].icons.is_empty()).clicked() {
                app.exec("node.clearIcons", serde_json::json!({}));
            }
        });
    });
    group(ui, k, "Seite", |ui| {
        paper_button(app, ui, k);
        orientation_column(app, ui, k);
        page_extras(app, ui, k);
    });
}

/// Ein Symbol im Menüband; Klick schaltet es am ausgewählten Punkt um.
fn icon_cell(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, name: &str) {
    let (r, resp) = ui.allocate_exact_size(vec2(21.0, 21.0), Sense::click());
    let on = app.s.map.nodes[app.s.sel].icons.iter().any(|i| i == name);
    paint_fill(ui, r, 4.0, &resp, k, on, true);
    draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, name, r.center(), 15.0);
    if resp.on_hover_text(icon_label(name)).clicked() {
        app.exec("node.icon", serde_json::json!({"icon": name}));
    }
}

pub fn icon_label(name: &str) -> String {
    crate::i18n::tr_dyn(&icon_label_de(name))
}

fn icon_label_de(name: &str) -> String {
    match name {
        n if n.starts_with("full-") => format!("Priorität {}", &n[5..]),
        n if n.ends_with('%') => format!("Fortschritt {n}"),
        "flag" => "Flagge rot".into(),
        n if n.starts_with("flag-") => format!("Flagge {}", match &n[5..] {
            "orange" => "orange",
            "yellow" => "gelb",
            "green" => "grün",
            "blue" => "blau",
            "pink" => "rosa",
            o => o,
        }),
        "yes" => "Wichtig".into(),
        "help" => "Frage".into(),
        "idea" => "Idee".into(),
        "button_ok" => "Erledigt".into(),
        "button_cancel" => "Abgelehnt".into(),
        "messagebox_warning" => "Warnung".into(),
        "stop-sign" => "Stopp".into(),
        "bookmark" => "Stern".into(),
        "smiley-good" => "Gut".into(),
        "smiley-neutral" => "Neutral".into(),
        "smily_bad" => "Schlecht".into(),
        "calendar" => "Termin".into(),
        "clock" => "Zeit".into(),
        "male1" => "Person".into(),
        "attach" => "Anhang".into(),
        "Mail" => "E-Mail".into(),
        "list" => "Liste".into(),
        o => o.into(),
    }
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
        egui::Popup::menu(&gallery).show(|ui| {
            ui.label(RichText::new(crate::i18n::tr("Anordnungen")).strong());
            egui::Grid::new("layouts").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
                for (i, kind) in LayoutKind::ALL.into_iter().enumerate() {
                    if layout_card(ui, k, kind, cur == kind).clicked() {
                        app.set_layout(kind);
                        ui.close();
                    }
                    if i % 6 == 5 {
                        ui.end_row();
                    }
                }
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
            egui::Popup::menu(&all).show(|ui| {
                ui.label(RichText::new(crate::i18n::tr("Designvorlagen")).strong());
                egui::ScrollArea::vertical().max_height(560.0).show(ui, |ui| {
                    let mut groups: Vec<&str> = Vec::new();
                    for d in &designs {
                        if !groups.contains(&d.group) {
                            groups.push(d.group);
                        }
                    }
                    for g in groups {
                        ui.add_space(4.0);
                        ui.label(RichText::new(crate::i18n::tr(g)).small().color(k.dim));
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
            egui::Popup::menu(&colors).show(|ui| {
                let active = app.theme().name;
                let names: Vec<&'static str> = app.themes.iter().map(|t| t.name).collect();
                for n in names {
                    if ui.radio(active == n, n).clicked() {
                        app.exec("style.set", serde_json::json!({"theme": n}));
                    }
                }
                ui.separator();
                if ui.button(crate::i18n::tr("Automatisch (hell/dunkel wie die Arbeitsfläche)")).clicked() {
                    app.exec("style.set", serde_json::json!({"theme": null}));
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

/// Papierformat der Arbeitsfläche: Blatt in der Ansicht, gilt auch für Drucken und PDF.
fn paper_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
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
                if ui.radio(ps.orientation == o, crate::i18n::tr(name)).clicked() {
                    app.run(&format!("paper.{id}"));
                }
            }
        });
        let mut m = ps.margin_mm;
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Rand"));
            let r = ui.add(egui::Slider::new(&mut m, 0.0..=40.0).suffix(" mm").fixed_decimals(0));
            if (r.drag_stopped() || (r.changed() && !r.dragged())) && (m - ps.margin_mm).abs() > 0.1 {
                app.exec("style.paper", serde_json::json!({"margin": m}));
            }
        });
        ui.label(RichText::new(crate::i18n::tr("Drucken und PDF nutzen dasselbe Blatt.")).small().color(k.dim));
        if let Some(p) = pick {
            app.run(&format!("paper.{p}"));
        }
    });
}

/// Maßstab und Kopfzeile des Blatts.
fn page_extras(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{PageSetup, HEADER_FIELDS};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    column(ui, |ui| {
        let label = if ps.fit_one { crate::i18n::tr("Maßstab: 1 Blatt").to_string() } else { crate::i18n::trf("Maßstab {} %", &[&format!("{:.0}", ps.scale_pct)]) };
        let sb = small(ui, k, Icon::Zoom100, &label, "Druckmaßstab: 100 % = Schrift so groß wie eingestellt; größer braucht mehr Seiten", false, ps.canvas);
        egui::Popup::menu(&sb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(200.0);
            for v in [25.0f32, 50.0, 75.0, 100.0, 125.0, 150.0, 200.0, 300.0] {
                if ui.selectable_label(!ps.fit_one && (ps.scale_pct - v).abs() < 0.5, format!("{v:.0} %")).clicked() {
                    app.exec("style.paper", serde_json::json!({"scale": v}));
                    app.fit_next = true;
                }
            }
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Eigener:"));
                let mut v = ps.scale_pct;
                let r = ui.add(egui::DragValue::new(&mut v).range(10.0..=400.0).speed(1.0).suffix(" %"));
                if (r.drag_stopped() || r.lost_focus()) && (v - ps.scale_pct).abs() > 0.1 {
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
        let hb = small(ui, k, Icon::Note, "Kopfzeile", "Kopfzeile auf jedem Blatt: links, Mitte, rechts – auch in Druck und PDF", ps.has_header(), ps.canvas);
        egui::Popup::menu(&hb).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_min_width(320.0);
            ui.label(RichText::new(crate::i18n::tr("Kopfzeile")).strong());
            let id = egui::Id::unique("pj_header_edit");
            let mut h: [String; 3] = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| ps.header.clone());
            let mut commit = false;
            egui::Grid::new("pj_header_grid").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
                for (i, name) in ["Links", "Mitte", "Rechts"].iter().enumerate() {
                    ui.label(crate::i18n::tr(name));
                    let r = ui.add(egui::TextEdit::singleline(&mut h[i]).desired_width(220.0));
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
    });
}

/// Hoch, quer oder passend zur Map.
fn orientation_column(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    use crate::page::{Orientation, PageSetup};
    let ps = app.s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default();
    column(ui, |ui| {
        for (o, id, icon, name, tip) in [
            (Orientation::Portrait, "portrait", Icon::Portrait, "Hoch", "Blatt hochkant"),
            (Orientation::Landscape, "landscape", Icon::Landscape, "Quer", "Blatt im Querformat"),
            (Orientation::Auto, "auto", Icon::Fit, "Automatisch", "Hoch oder quer, je nach Form der Map"),
        ] {
            if small(ui, k, icon, name, tip, ps.canvas && ps.orientation == o, true).clicked() {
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

fn layout_card(ui: &mut Ui, k: &Tok, kind: LayoutKind, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(96.0, 78.0), Sense::click());
    paint_fill(ui, rect, 6.0, &resp, k, on, true);
    let p = ui.painter();
    p.rect_stroke(rect, 6.0, Stroke::new(1.0, if on { k.accent } else { k.border }), StrokeKind::Inside);
    layout_thumb(p, Rect::from_min_size(rect.min + vec2(8.0, 6.0), vec2(80.0, 50.0)), kind, k.accent, k.text);
    p.text(pos2(rect.center().x, rect.bottom() - 11.0), Align2::CENTER_CENTER, crate::i18n::tr(kind.label()), FontId::proportional(11.0), k.text);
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
    keytips::register(ui.ctx(), d.name, rect);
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
    p.text(pos2(rect.center().x, rect.bottom() - 11.0), Align2::CENTER_CENTER, crate::i18n::tr(d.name), FontId::new(12.5, fam), k.text);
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
            app.show_help = !app.show_help;
        }
        if big(ui, k, Icon::Info, "Über\nMindfrei", "Version und Lizenz", app.show_about, true).clicked() {
            app.show_about = !app.show_about;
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
