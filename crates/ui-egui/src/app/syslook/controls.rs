//! Kästchen, Optionsfelder und Regler im Aussehen des Systems, gefüllt in der Akzentfarbe
//! (macOS, Windows 11, GNOME) bzw. mit Rand und Haken in der Akzentfarbe (KDE).
//! Aufruf über [`SysUi`]: `ui.sys_checkbox(&mut an, "Text")`, `ui.sys_radio(gewählt, "Text")`,
//! `ui.sys_radio_value(&mut wert, a, "Text")`, `ui.add(syslook::Slider::new(..))`.

use super::Look;
use crate::app::motion;
use crate::app::ribbon::Tok;
use egui::emath::Numeric;
use egui::{pos2, vec2, Color32, CornerRadius, Rect, Response, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo, WidgetText};

fn tok(ui: &Ui) -> Tok {
    Tok::palette(ui.visuals().dark_mode)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Seitenlänge von Kästchen und Optionsfeld
fn box_size(look: Look) -> f32 {
    match look {
        Look::Mac => 14.0,
        Look::Windows => 18.0,
        Look::Gnome => 16.0,
        Look::Kde => 16.0,
    }
}

/// Seitenlänge und Abstand zum Text
fn sizes(look: Look) -> (f32, f32) {
    (box_size(look), if look == Look::Windows { 8.0 } else { 6.0 })
}

/// Kästchen im Menüband: auf jedem System gleich groß, gemessen an Word
const RIBBON: (f32, f32) = (14.0, 8.0);

/// Füllung und Rand eines Kästchens im Menüband. Dunkel wie in Word: leer etwas heller als das
/// Menüband, gewählt ohne eigene Füllung, der Rand dunkler als beides.
fn ribbon_box(k: &Tok, hot: bool, t: f32) -> (Color32, Color32) {
    if k.dark {
        let empty = mix(k.card, k.text, if hot { 0.20 } else { 0.12 });
        let set = if hot { k.hover } else { k.card };
        (mix(empty, set, t), Color32::from_gray(0x1F))
    } else {
        (if hot { k.hover } else { Color32::WHITE }, Color32::from_gray(0x9A))
    }
}

/// Rand und Füllung eines nicht gewählten Kästchens
fn idle(look: Look, k: &Tok, hot: bool) -> (Color32, Stroke) {
    let a = |l: u8, d: u8| if k.dark { Color32::from_white_alpha(d) } else { Color32::from_black_alpha(l) };
    match look {
        Look::Mac => (if k.dark { Color32::from_white_alpha(if hot { 40 } else { 28 }) } else { Color32::WHITE }, Stroke::new(1.0, a(if hot { 90 } else { 64 }, 50))),
        Look::Windows => (a(if hot { 14 } else { 6 }, if hot { 20 } else { 10 }), Stroke::new(1.0, if k.dark { Color32::from_gray(160) } else { Color32::from_gray(if hot { 100 } else { 135 }) })),
        Look::Gnome => (if hot { a(12, 16) } else { Color32::TRANSPARENT }, Stroke::new(2.0, a(if hot { 70 } else { 50 }, 60))),
        Look::Kde => (k.input_bg, Stroke::new(1.0, if hot { k.accent } else { a(80, 70) })),
    }
}

fn galley(ui: &Ui, text: WidgetText, wrap: f32) -> std::sync::Arc<egui::Galley> {
    // untereinander bricht langer Text um, in Zeilen und Tabellen bleibt er wie bei egui in einem Stück
    text.into_galley(ui, None, wrap, egui::TextStyle::Button)
}

/// Platz für Kästchen (Seitenlänge `s`) + Text im Abstand `gap`; gibt Rechteck des Kästchens zurück.
fn layout(ui: &mut Ui, text: WidgetText, (s, gap): (f32, f32)) -> (Response, Rect, Option<std::sync::Arc<egui::Galley>>) {
    let g = (!text.is_empty()).then(|| galley(ui, text, ui.available_width() - s - gap));
    let w = s + g.as_ref().map_or(0.0, |g| gap + g.size().x);
    let h = ui.spacing().interact_size.y.max(s).max(g.as_ref().map_or(0.0, |g| g.size().y));
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let b = Rect::from_min_size(pos2(rect.left(), rect.center().y - s / 2.0), vec2(s, s));
    if let Some(g) = &g {
        let color = if ui.is_enabled() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
        ui.painter().galley(pos2(b.right() + gap, rect.center().y - g.size().y / 2.0), g.clone(), color);
    }
    (resp, b, g)
}

/// Häkchen in einem Kästchen, bis zum Anteil `t` gezeichnet
fn tick(ui: &Ui, b: Rect, color: Color32, w: f32, t: f32) {
    let s = b.width();
    let pts = [pos2(b.left() + s * 0.24, b.top() + s * 0.52), pos2(b.left() + s * 0.43, b.top() + s * 0.70), pos2(b.left() + s * 0.77, b.top() + s * 0.30)];
    ui.painter().add(egui::Shape::line(drawn(pts, t), Stroke::new(w, color)));
}

/// Der Haken entsteht wie mit dem Stift: erst der kurze, dann der lange Strich.
fn drawn([a, b, c]: [egui::Pos2; 3], t: f32) -> Vec<egui::Pos2> {
    let first = (t / 0.35).min(1.0);
    if first < 1.0 { vec![a, a + (b - a) * first] } else { vec![a, b, b + (c - b) * ((t - 0.35) / 0.65).clamp(0.0, 1.0)] }
}

fn faded(from: Color32, to: Color32, t: f32) -> Color32 {
    crate::app::ribbon::mix_c(from, to, t)
}

pub struct Check<'a> {
    on: &'a mut bool,
    text: WidgetText,
    grey: bool,
    mixed: bool,
}

impl<'a> Check<'a> {
    pub fn new(on: &'a mut bool, text: impl Into<WidgetText>) -> Self {
        Check { on, text: text.into(), grey: false, mixed: false }
    }
    /// Die Auswahl ist sich nicht einig: Strich statt Haken, ein Klick schaltet für alle ein.
    pub fn mixed(mut self, mixed: bool) -> Self {
        self.mixed = mixed;
        self
    }
    /// Ohne Akzentfarbe wie im Menüband von Word: graues Kästchen mit Haken in der Textfarbe.
    pub fn grey(mut self) -> Self {
        self.grey = true;
        self
    }
}

impl Widget for Check<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::system();
        let k = tok(ui);
        let label = self.text.text().to_string();
        let (mut resp, b, _) = layout(ui, self.text, if self.grey { RIBBON } else { sizes(look) });
        if resp.clicked() {
            *self.on = self.mixed || !*self.on;
            resp.mark_changed();
        }
        let mixed = self.mixed && !resp.clicked();
        let on = *self.on && !mixed;
        resp.widget_info(|| {
            let mut info = WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), on, &label);
            info.selected = (!mixed).then_some(on);
            info
        });
        let hot = resp.hovered();
        let t = motion::flag(ui.ctx(), resp.id.with("pj_on"), on, motion::SHORT);
        let r = CornerRadius::same(match look {
            Look::Mac => 3,
            Look::Windows => 4,
            Look::Gnome => 4,
            Look::Kde => 2,
        });
        let p = ui.painter();
        let dim = |c: Color32| if ui.is_enabled() { c } else { c.gamma_multiply(0.45) };
        if self.grey {
            let (fill, edge) = ribbon_box(&k, hot, t);
            p.rect(b, CornerRadius::same(3), dim(fill), Stroke::new(1.0, dim(edge)), StrokeKind::Inside);
            if t > 0.0 {
                // der Haken endet wie in Word genau in der oberen rechten Ecke, mit runden Enden
                let s = b.width();
                let at = |x: f32, y: f32| pos2(b.left() + s * x, b.top() + s * y);
                let line = drawn([at(0.26, 0.45), at(0.48, 0.74), at(0.93, 0.05)], t);
                let color = dim(k.text);
                for end in [line[0], line[line.len() - 1]] {
                    p.circle_filled(end, 0.95, color);
                }
                p.add(egui::Shape::line(line, Stroke::new(1.9, color)));
            }
        } else if t > 0.0 && look != Look::Kde {
            let fill = if hot { k.accent.gamma_multiply(0.9) } else { k.accent };
            if t < 1.0 {
                let (fill, stroke) = idle(look, &k, hot);
                p.rect(b, r, dim(fill), Stroke::new(stroke.width, dim(stroke.color)), StrokeKind::Inside);
            }
            p.rect_filled(b, r, faded(Color32::TRANSPARENT, dim(fill), t));
            tick(ui, b, dim(k.on_accent), if look == Look::Mac { 1.8 } else { 1.6 }, t);
        } else {
            let (fill, stroke) = idle(look, &k, hot);
            let stroke = if on { Stroke::new(1.0, k.accent) } else { stroke };
            p.rect(b, r, dim(fill), Stroke::new(stroke.width, dim(stroke.color)), StrokeKind::Inside);
            if t > 0.0 {
                tick(ui, b.shrink(1.0), dim(k.accent), 1.8, t);
            }
        }
        if mixed {
            ui.painter().hline(b.shrink(b.width() * 0.25).x_range(), b.center().y, Stroke::new(1.8, dim(k.text)));
        }
        resp
    }
}

pub struct Radio {
    on: bool,
    text: WidgetText,
}

impl Radio {
    pub fn new(on: bool, text: impl Into<WidgetText>) -> Self {
        Radio { on, text: text.into() }
    }
}

impl Widget for Radio {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::system();
        let k = tok(ui);
        let label = self.text.text().to_string();
        let (resp, b, _) = layout(ui, self.text, sizes(look));
        let on = self.on;
        resp.widget_info(|| WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), on, &label));
        let hot = resp.hovered();
        let c = b.center();
        let r = b.width() / 2.0;
        let t = motion::flag(ui.ctx(), resp.id.with("pj_on"), on, motion::SHORT);
        let p = ui.painter();
        let dim = |c: Color32| if ui.is_enabled() { c } else { c.gamma_multiply(0.45) };
        if t > 0.0 && look != Look::Kde {
            if t < 1.0 {
                let (fill, stroke) = idle(look, &k, hot);
                p.circle(c, r - stroke.width / 2.0, dim(fill), Stroke::new(stroke.width, dim(stroke.color)));
            }
            p.circle_filled(c, r, faded(Color32::TRANSPARENT, dim(k.accent), t));
            let dot = match look {
                Look::Windows => r * if hot { 0.58 } else { 0.5 },
                _ => r * 0.38,
            };
            p.circle_filled(c, dot * t, dim(k.on_accent));
        } else {
            let (fill, stroke) = idle(look, &k, hot);
            let stroke = if on { Stroke::new(1.0, k.accent) } else { stroke };
            p.circle(c, r - stroke.width / 2.0, dim(fill), Stroke::new(stroke.width, dim(stroke.color)));
            if t > 0.0 {
                p.circle_filled(c, r * 0.45 * t, dim(k.accent));
            }
        }
        resp
    }
}

/// Regler mit Spur, Füllung in der Akzentfarbe und Griff nach System; daneben das Zahlenfeld.
pub struct Slider<'a, N: Numeric> {
    value: &'a mut N,
    lo: f64,
    hi: f64,
    step: f64,
    decimals: Option<usize>,
    suffix: String,
    log: bool,
    show_value: bool,
}

impl<'a, N: Numeric> Slider<'a, N> {
    pub fn new(value: &'a mut N, range: std::ops::RangeInclusive<N>) -> Self {
        Slider { value, lo: range.start().to_f64(), hi: range.end().to_f64(), step: 0.0, decimals: None, suffix: String::new(), log: false, show_value: true }
    }
    pub fn step_by(mut self, s: f64) -> Self {
        self.step = s;
        self
    }
    pub fn integer(mut self) -> Self {
        self.step = 1.0;
        self.decimals = Some(0);
        self
    }
    pub fn fixed_decimals(mut self, d: usize) -> Self {
        self.decimals = Some(d);
        self
    }
    pub fn suffix(mut self, s: impl Into<String>) -> Self {
        self.suffix = s.into();
        self
    }
    pub fn logarithmic(mut self, on: bool) -> Self {
        self.log = on;
        self
    }
    pub fn show_value(mut self, on: bool) -> Self {
        self.show_value = on;
        self
    }

    /// Breite des Zahlenfelds: genug für den kleinsten und den größten Wert samt Einheit.
    pub fn value_width(&self, ui: &Ui) -> f32 {
        let font = ui.style().drag_value_text_style.resolve(ui.style());
        let widest = [self.lo, self.hi]
            .map(|v| {
                let text = crate::i18n::localized(format!("{v:.*}{}", self.decimals.unwrap_or(0), self.suffix));
                ui.painter().layout_no_wrap(text, font.clone(), Color32::PLACEHOLDER).size().x
            })
            .into_iter()
            .fold(0.0, f32::max);
        (widest + 2.0 * ui.spacing().button_padding.x).ceil().max(ui.spacing().interact_size.x)
    }

    fn to_pos(&self, v: f64) -> f64 {
        if self.log && self.lo > 0.0 {
            (v.max(self.lo).ln() - self.lo.ln()) / (self.hi.ln() - self.lo.ln())
        } else {
            (v - self.lo) / (self.hi - self.lo).max(f64::EPSILON)
        }
    }
    fn value_at(&self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        let v = if self.log && self.lo > 0.0 { (self.lo.ln() + t * (self.hi.ln() - self.lo.ln())).exp() } else { self.lo + t * (self.hi - self.lo) };
        let v = if self.step > 0.0 { self.lo + ((v - self.lo) / self.step).round() * self.step } else { v };
        v.clamp(self.lo, self.hi)
    }
}

impl<N: Numeric> Widget for Slider<'_, N> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::system();
        let k = tok(ui);
        super::field_row(ui, |ui| {
            let w = ui.spacing().slider_width;
            let h = ui.spacing().interact_size.y.max(22.0);
            let (rect, mut resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
            let thumb_r: f32 = match look {
                Look::Mac => 9.0,
                Look::Windows => 10.0,
                Look::Gnome => 10.0,
                Look::Kde => 9.0,
            };
            let x0 = rect.left() + thumb_r;
            let x1 = rect.right() - thumb_r;
            // NaN: verschiedene Werte; der Regler steht dann am Anfang bzw. bei 0
            let was = match self.value.to_f64() {
                v if v.is_nan() => 0.0f64.clamp(self.lo, self.hi),
                v => v,
            };
            let mut v = was;
            if let Some(p) = resp.interact_pointer_pos() {
                if resp.dragged() || resp.clicked() || resp.drag_started() {
                    v = self.value_at(((p.x - x0) / (x1 - x0).max(1.0)) as f64);
                }
            }
            if resp.has_focus() {
                let step = if self.step > 0.0 { self.step } else { (self.hi - self.lo) / 100.0 };
                let d = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as f64 - i.num_presses(egui::Key::ArrowLeft) as f64);
                if d != 0.0 {
                    v = (v + d * step).clamp(self.lo, self.hi);
                }
            }
            let picked = self.value.to_f64().is_nan() && (resp.clicked() || resp.dragged());
            if v != was || picked {
                *self.value = N::from_f64(v);
                resp.mark_changed();
            }
            resp.widget_info(|| WidgetInfo::slider(ui.is_enabled(), v, ""));
            let t = self.to_pos(v).clamp(0.0, 1.0) as f32;
            let cx = x0 + (x1 - x0) * t;
            let rail_h = match look {
                Look::Gnome | Look::Kde => 6.0,
                _ => 4.0,
            };
            let rail = Rect::from_center_size(pos2(rect.center().x, rect.center().y), vec2(rect.width() - 2.0, rail_h));
            let p = ui.painter();
            let dim = |c: Color32| if ui.is_enabled() { c } else { c.gamma_multiply(0.45) };
            let track = if k.dark { Color32::from_white_alpha(40) } else { Color32::from_black_alpha(36) };
            let rr = CornerRadius::same((rail_h / 2.0) as u8);
            p.rect_filled(rail, rr, track);
            p.rect_filled(Rect::from_min_max(rail.min, pos2(cx, rail.max.y)), rr, dim(k.accent));
            let c = pos2(cx, rect.center().y);
            let hot = resp.hovered() || resp.dragged();
            match look {
                Look::Windows => {
                    // weißer Ring mit Akzentpunkt, der beim Darüberfahren wächst
                    p.circle(c, thumb_r, if k.dark { Color32::from_gray(69) } else { Color32::WHITE }, Stroke::new(1.0, Color32::from_black_alpha(30)));
                    let dot = motion::value(ui.ctx(), resp.id.with("pj_dot"), if resp.dragged() { 4.0 } else if hot { 7.0 } else { 5.5 }, motion::QUICK);
                    p.circle_filled(c, dot, dim(k.accent));
                }
                Look::Kde => {
                    p.circle(c, thumb_r, k.input_bg, Stroke::new(1.0, if hot { k.accent } else { Color32::from_black_alpha(80) }));
                }
                _ => {
                    // macOS/GNOME: weißer Knopf mit leichtem Schatten
                    p.circle_filled(c + vec2(0.0, 0.8), thumb_r, Color32::from_black_alpha(40));
                    let fill = if k.dark { Color32::from_gray(if hot { 230 } else { 205 }) } else { Color32::WHITE };
                    p.circle(c, thumb_r - 0.5, fill, Stroke::new(0.5, Color32::from_black_alpha(55)));
                }
            }
            if self.show_value {
                // Platz für den breitesten Wert: bei „100 %“ darf das Feld nicht wachsen, sonst schiebt
                // es die ganze Seitenleiste auf
                let size = vec2(self.value_width(ui), super::field_height(ui));
                let (field, _) = ui.allocate_exact_size(size, Sense::hover());
                let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(field).layout(egui::Layout::left_to_right(egui::Align::Center)));
                ui.spacing_mut().interact_size = size;
                // solange im Zahlenfeld getippt wird, zählt sein Fokus (ein Verlaufsschritt je Eingabe)
                let n = super::menu_fields(ui, |ui| {
                    let step = match self.step {
                        s if s > 0.0 => s,
                        _ if self.hi - self.lo >= 10.0 => 1.0,
                        _ => (self.hi - self.lo) / 100.0,
                    };
                    let moved = super::arrow_keys(ui, &mut *self.value, step, self.lo..=self.hi);
                    let (lo, hi, by, decimals, suffix) = (self.lo, self.hi, self.step, self.decimals, self.suffix.clone());
                    let mut r = if self.value.to_f64().is_nan() {
                        super::spin::blank(ui, &mut *self.value, lo, |dv| dv.custom_parser(crate::i18n::parse_number).range(lo..=hi).clip_text(true))
                    } else {
                        super::typed(ui, &mut *self.value, |v| {
                        let mut dv = super::number_field(v).range(N::from_f64(lo)..=N::from_f64(hi)).suffix(suffix).clip_text(true);
                        if let Some(d) = decimals {
                            dv = dv.fixed_decimals(d);
                        }
                        if by > 0.0 {
                            dv = dv.speed(by / 4.0);
                        }
                        dv
                        })
                    };
                    if moved {
                        r.mark_changed();
                    }
                    r
                });
                resp = if n.has_focus() || n.lost_focus() || n.changed() { n.union(resp) } else { resp.union(n) };
            }
            resp
        })
        .inner
    }
}

/// Zu welcher Gruppe ein Optionsfeld gehört: die Fläche und der Wert, den es setzt. Gilt nur innerhalb eines Bilds.
type Group = (egui::Id, usize);

/// Die Optionsfelder eines Bilds und dasjenige, von dem eine Pfeiltaste gerade wegführt.
#[derive(Clone, Default)]
struct Radios {
    frame: u64,
    all: Vec<(egui::Id, Group)>,
    left: Option<Group>,
}

/// Kam der Fokus gerade mit einer Pfeiltaste von einem anderen Optionsfeld derselben Gruppe?
fn moved_by_arrow(r: &Response, group: Group) -> bool {
    use egui::Key;
    let now = r.ctx.cumulative_frame_nr();
    let focus = r.has_focus();
    let arrow = focus && r.ctx.input(|i| [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight].iter().any(|k| i.key_pressed(*k)));
    r.ctx.data_mut(|d| {
        // dieses Bild und das davor
        let [this, last]: &mut [Radios; 2] = d.get_temp_mut_or_default(egui::Id::unique("pj_optionsfelder"));
        if this.frame != now {
            *last = std::mem::take(this);
            this.frame = now;
        }
        this.all.push((r.id, group));
        if arrow {
            this.left = Some(group);
        }
        focus && last.frame + 1 == now && last.left.is_some_and(|g| last.all.contains(&(r.id, g)))
    })
}

/// Kurzaufrufe für die Bedienelemente im Systemstil.
pub trait SysUi {
    fn sys_checkbox(&mut self, on: &mut bool, text: impl Into<WidgetText>) -> Response;
    fn sys_radio(&mut self, on: bool, text: impl Into<WidgetText>) -> Response;
    fn sys_radio_value<V: PartialEq>(&mut self, current: &mut V, alt: V, text: impl Into<WidgetText>) -> Response;
}

impl SysUi for Ui {
    fn sys_checkbox(&mut self, on: &mut bool, text: impl Into<WidgetText>) -> Response {
        self.add(Check::new(on, text))
    }
    fn sys_radio(&mut self, on: bool, text: impl Into<WidgetText>) -> Response {
        self.add(Radio::new(on, text))
    }
    fn sys_radio_value<V: PartialEq>(&mut self, current: &mut V, alt: V, text: impl Into<WidgetText>) -> Response {
        let mut r = self.add(Radio::new(*current == alt, text));
        // auf jedem System gleich: die Pfeiltasten wählen innerhalb der Gruppe gleich mit aus
        let group = (self.scope_id(), std::ptr::from_ref(current) as usize);
        let by_arrow = moved_by_arrow(&r, group);
        if (r.clicked() || by_arrow) && *current != alt {
            *current = alt;
            r.mark_changed();
        }
        r
    }
}
