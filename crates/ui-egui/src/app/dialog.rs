//! Dialogfenster nach dem Vorbild der Office-Dialoge (Word, Excel):
//! eigene Titelleiste mit Schließen-Knopf (macOS links als Ampel mit zentriertem Titel,
//! GNOME/KDE Titel mittig und runder Knopf rechts, Windows Titel links und ✕ rechts),
//! Inhalt mit festem Rand, Schaltflächen rechts unten in der Reihenfolge des Systems
//! (Windows/KDE „OK  Abbrechen“, macOS/GNOME „Abbrechen  OK“).
//! Die Standard-Schaltfläche ist farbig und reagiert auf die Eingabetaste,
//! Esc und der Schließen-Knopf brechen ab. Modale Dialoge sperren die App dahinter,
//! ohne sie abzudunkeln, und lassen sich an jeder freien Stelle verschieben.

#[cfg(test)]
mod tests;

use super::ribbon::Tok;
use super::syslook::{refuse_key, Gate, Gated as _, Look, Tips as _};
use egui::{vec2, Align, Align2, Color32, CornerRadius, FontId, Id, Key, Layout, Margin, Modifiers, Order, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

// Aussehen nach System: siehe syslook::Look (MINDFREI_DIALOGS=mac|win|gnome|kde).

/// Aufgabe einer Schaltfläche in der Fußzeile.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Standard-Schaltfläche (farbig, Eingabetaste)
    Default,
    /// weitere Schaltfläche neben der Standard-Schaltfläche
    Plain,
    /// Abbrechen bzw. Schließen (Esc)
    Cancel,
    /// Schaltfläche links unten, z. B. „Formel entfernen“
    Aside,
}

struct Btn {
    key: &'static str,
    role: Role,
    gate: Gate,
}

/// Ergebnis eines Dialogs in diesem Bild.
pub struct Reply {
    /// deutscher Text der gedrückten Schaltfläche (auch bei Eingabetaste)
    pub pressed: Option<&'static str>,
    /// Esc, Schließen-Knopf oder Schaltfläche mit Rolle `Cancel`
    pub cancel: bool,
}

impl Reply {
    pub fn is(&self, key: &str) -> bool {
        self.pressed == Some(key)
    }
}

pub struct Dialog {
    id: Id,
    title: String,
    modal: bool,
    width: f32,
    enter: bool,
    corner: Option<(Align2, Vec2)>,
    buttons: Vec<Btn>,
    passive: bool,
    on_top: bool,
}

/// Maße
const MARGIN_X: i8 = 20;
const BTN_MIN_W: f32 = 84.0;
const BTN_H: f32 = 26.0;

impl Dialog {
    /// `title` ist schon übersetzt.
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Dialog { id: Id::unique(("pj_dialog", title.clone())), title, modal: true, width: 360.0, enter: true, corner: None, buttons: Vec::new(), passive: false, on_top: false }
    }
    /// Kennung, wenn der Titel wechselt (z. B. Kennwort setzen/ändern)
    pub fn id(mut self, id: &'static str) -> Self {
        self.id = Id::unique(("pj_dialog", id));
        self
    }
    /// Nicht modal: die App bleibt bedienbar (wie „Suchen und Ersetzen“ in Word).
    pub fn modeless(mut self) -> Self {
        self.modal = false;
        self
    }
    /// Liegt unter einer Rückfrage: keine Tasten, nicht nach oben holen.
    pub fn passive(mut self, on: bool) -> Self {
        self.passive = on;
        self
    }
    /// Rückfrage über einem anderen Dialog: bleibt obenauf, auch wenn der darunter angeklickt wird.
    pub fn above(mut self) -> Self {
        self.on_top = true;
        self
    }
    /// Mindestbreite des Inhalts
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    /// Eingabetaste löst die Standard-Schaltfläche nicht aus (mehrzeilige Felder).
    pub fn no_enter(mut self) -> Self {
        self.enter = false;
        self
    }
    /// An eine Ecke des Fensters heften (z. B. Erinnerungen rechts unten).
    pub fn corner(mut self, align: Align2, offset: Vec2) -> Self {
        self.corner = Some((align, offset));
        self
    }
    /// Schaltfläche mit deutschem Text (wird übersetzt).
    pub fn button(self, key: &'static str, role: Role) -> Self {
        self.button_if(key, role, true)
    }
    /// Wie `button`, ausgegraut, solange es nicht geht.
    pub fn button_if(mut self, key: &'static str, role: Role, gate: impl Into<Gate>) -> Self {
        self.buttons.push(Btn { key, role, gate: gate.into() });
        self
    }

    pub fn show(self, ctx: &egui::Context, body: impl FnOnce(&mut Ui)) -> Reply {
        let k = Tok::palette(super::ribbon::ui_dark());
        let look = Look::system();
        let screen = ctx.content_rect();
        if self.modal {
            // Sperrt die App dahinter (Klicks gehen ins Leere), ohne sie abzudunkeln – wie in Office.
            egui::Area::new(barrier(self.id)).order(Order::Middle).fixed_pos(screen.min).interactable(true).show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click_and_drag());
            });
        }
        super::devmode::window_shown(ctx, self.id, &self.title);
        let radius = look.dialog_radius();
        let frame = egui::Frame::new()
            .fill(k.window)
            .stroke(Stroke::new(1.0, if k.dark { Color32::from_gray(80) } else { Color32::from_gray(200) }))
            .corner_radius(radius)
            .shadow(egui::epaint::Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(if k.dark { 140 } else { 60 }) })
            .inner_margin(Margin::ZERO);
        let mut win = egui::Window::new(&self.title)
            .id(self.id)
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .frame(frame)
            .order(Order::Foreground)
            .min_width(self.width);
        win = match self.corner {
            Some((a, off)) => win.anchor(a, off),
            None => win.pivot(Align2::CENTER_CENTER).default_pos(screen.center() - vec2(0.0, screen.height() * 0.08)),
        };
        let mut pressed: Option<&'static str> = None;
        // Esc schließt auch, wenn ein Textfeld die Taste sonst für sich nimmt, aber eine offene Liste
        // vor dem Fenster (wie in Office)
        let list = egui::Popup::is_any_open(ctx);
        let mut close = self.modal && !self.passive && !list && ctx.input(|i| i.key_pressed(Key::Escape) && i.modifiers.is_none());
        let resp = win.show(ctx, |ui| {
            // lange Übersetzungen: das Fenster wächst, die Schaltflächen schieben sich nicht übereinander
            let width = self.width.max(footer_width(ui, &self.buttons));
            let room = screen.size() - vec2(2.0 * MARGIN_X as f32, title_height(look) + 10.0 + if self.buttons.is_empty() { 14.0 } else { 62.0 }) - Vec2::splat(4.0);
            ui.set_min_width(width.min(room.x) + 2.0 * MARGIN_X as f32);
            close |= title_bar(ui, &k, &self.title, look);
            egui::Frame::new().inner_margin(Margin { left: MARGIN_X, right: MARGIN_X, top: 6, bottom: 4 }).show(ui, |ui| {
                fit(ui, self.id, width, room, body);
            });
            if !self.buttons.is_empty() {
                egui::Frame::new().inner_margin(Margin { left: MARGIN_X, right: MARGIN_X, top: 12, bottom: 16 }).show(ui, |ui| {
                    if let Some(p) = footer(ui, &k, &self.buttons, look) {
                        pressed = Some(p);
                    }
                });
            } else {
                ui.add_space(14.0);
            }
        });
        if let Some(r) = resp.as_ref().filter(|_| self.modal) {
            keep_focus(ctx, self.id, r.response.layer_id);
        }
        if let Some(r) = &resp {
            let t = entering(ctx, self.id, super::motion::SHORT);
            if t < 1.0 {
                // öffnet sich wie die Fenster von Windows und macOS: wächst das letzte Stück auf
                let (c, s) = (r.response.rect.center().to_vec2(), 0.95 + 0.05 * t);
                ctx.transform_layer_shapes(r.response.layer_id, egui::emath::TSTransform::new(c * (1.0 - s), s));
            }
            remember(ctx, self.id, r.response.layer_id);
        }
        // Tasten: Esc bricht ab; die Eingabetaste löst die Standard-Schaltfläche aus.
        // Nicht modale Dialoge nur, wenn sie zuoberst liegen.
        if self.on_top {
            if let Some(r) = &resp {
                ctx.move_to_top(r.response.layer_id);
            }
        }
        let on_top = !self.passive && (self.modal || resp.as_ref().is_some_and(|r| top_dialog(ctx) == Some(r.response.layer_id)));
        // hat Esc gerade eine Liste geschlossen, gilt die Taste auch nicht mehr für das, was dahinter liegt
        let used = list && !egui::Popup::is_any_open(ctx);
        if (on_top || used) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            close |= !list;
        }
        if on_top && self.enter && pressed.is_none() && ctx.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none()) {
            match self.buttons.iter().find(|b| b.role == Role::Default) {
                Some(b) if b.gate.open() => {
                    ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                    pressed = Some(b.key);
                }
                Some(b) => refuse_key(ctx, b.key, &b.gate),
                None => {}
            }
        }
        let cancel = close || pressed.is_some_and(|p| self.buttons.iter().any(|b| b.key == p && b.role == Role::Cancel));
        Reply { pressed, cancel }
    }
}

/// Tab bleibt im Fenster `id` und in dem, was davor aufklappt. Geht es gerade auf, gibt ein Feld außerhalb von
/// `layer` die Tastatur ab.
fn keep_focus(ctx: &egui::Context, id: Id, layer: egui::LayerId) {
    ctx.memory_mut(|m| m.set_modal_layer(layer));
    let shown: Option<(u64, f64)> = ctx.data(|d| d.get_temp(id.with("pj_seit")));
    if shown.is_some_and(|s| s.0 + 1 >= ctx.cumulative_frame_nr()) {
        return;
    }
    let Some(focus) = ctx.memory(|m| m.focused()) else { return };
    let on = ctx.viewport(|v| v.prev_pass.widgets.get(focus).map(|w| w.layer_id));
    if on.is_some_and(|l| l != layer) {
        ctx.memory_mut(|m| m.surrender_focus(focus));
    }
}

/// Oberste Ebene an dieser Stelle. egui selbst nennt hinter einem sperrenden Fenster dessen Ebene
/// statt der Sperre.
pub fn layer_at(ctx: &egui::Context, at: Pos2) -> Option<egui::LayerId> {
    ctx.memory(|m| m.areas().layer_id_at(at, &m.to_global))
}

/// Kennung der unsichtbaren Fläche, mit der das Fenster `id` alles hinter sich sperrt.
pub fn barrier(id: Id) -> Id {
    id.with("sperre")
}

/// Fortschritt (0 bis 1), seit etwas zu sehen ist: `id` meldet sich hier in jedem Bild, in dem es das ist.
pub fn entering(ctx: &egui::Context, id: Id, secs: f32) -> f32 {
    let (frame, now) = (ctx.cumulative_frame_nr(), ctx.input(|i| i.time));
    let key = id.with("pj_seit");
    let last: Option<(u64, f64)> = ctx.data(|d| d.get_temp(key));
    let start = last.filter(|l| l.0 + 1 >= frame).map_or(now, |l| l.1);
    ctx.data_mut(|d| d.insert_temp(key, (frame, start)));
    super::motion::progress(ctx, start, secs)
}

/// Erstes Feld eines Dialogs: Beim Öffnen steht die Schreibmarke darin, der Text ist wie in Word ausgewählt.
pub fn first_field(ui: &Ui, field: &egui::Response) {
    let (ctx, key) = (ui.ctx(), field.id.with("pj_erstes_feld"));
    let frame = ctx.cumulative_frame_nr();
    let last: Option<u64> = ctx.data(|d| d.get_temp(key));
    ctx.data_mut(|d| d.insert_temp(key, frame));
    if last.is_some_and(|l| l + 1 >= frame) {
        return;
    }
    focus_all(ctx, field);
}

/// Schreibmarke ins Feld, sein ganzer Text ausgewählt.
pub fn focus_all(ctx: &egui::Context, field: &egui::Response) {
    field.request_focus();
    select_all(ctx, field.id);
}

/// Den ganzen Text des Felds auswählen.
pub fn select_all(ctx: &egui::Context, id: Id) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let (start, end) = (egui::text::CCursor::new(0), egui::text::CCursor::new(usize::MAX));
    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(start, end)));
    state.store(ctx, id);
}

/// Bild eines Dialogs, damit er beim Schließen ausblenden kann.
#[derive(Clone)]
struct Last {
    id: Id,
    frame: u64,
    clip: Rect,
    shapes: std::sync::Arc<Vec<egui::Shape>>,
    closed: Option<f64>,
}

fn last_key() -> Id {
    Id::unique("pj_dialog_bilder")
}

fn remember(ctx: &egui::Context, id: Id, layer: egui::LayerId) {
    if !super::motion::on() {
        return;
    }
    let shapes: Vec<egui::Shape> = ctx.graphics(|g| g.get(layer).map(|l| l.all_entries().map(|s| s.shape.clone()).collect())).unwrap_or_default();
    let now = Last { id, frame: ctx.cumulative_frame_nr(), clip: ctx.content_rect(), shapes: shapes.into(), closed: None };
    ctx.data_mut(|d| {
        let all: &mut Vec<Last> = d.get_temp_mut_or_default(last_key());
        all.retain(|l| l.id != id);
        all.push(now);
    });
}

/// Dialoge, die es in diesem Bild nicht mehr gibt, blenden aus. Am Ende jedes Bilds aufrufen.
pub fn leaving(ctx: &egui::Context) {
    let mut all: Vec<Last> = ctx.data(|d| d.get_temp(last_key())).unwrap_or_default();
    if all.is_empty() {
        return;
    }
    let (frame, now) = (ctx.cumulative_frame_nr(), ctx.input(|i| i.time));
    all.retain_mut(|l| {
        if l.frame >= frame {
            return true;
        }
        let t = super::motion::progress(ctx, *l.closed.get_or_insert(now), super::motion::QUICK);
        if t < 1.0 {
            let mut p = ctx.layer_painter(egui::LayerId::new(Order::Foreground, l.id.with("aus"))).with_clip_rect(l.clip);
            p.set_opacity(1.0 - t);
            p.extend(l.shapes.iter().cloned());
        }
        t < 1.0
    });
    ctx.data_mut(|d| d.insert_temp(last_key(), all));
}

/// Zahl der Dialoge, die sich gerade merken oder ausblenden lassen (für Tests).
#[cfg(test)]
pub fn fading(ctx: &egui::Context) -> usize {
    ctx.data(|d| d.get_temp::<Vec<Last>>(last_key())).map_or(0, |v| v.len())
}

/// Inhalt des Dialogs. Ist er größer als das Fenster der App (`room`), lässt er sich rollen, damit
/// Titelleiste und Schaltflächen sichtbar bleiben; die Größe stammt aus dem letzten Bild.
fn fit(ui: &mut Ui, id: Id, width: f32, room: Vec2, body: impl FnOnce(&mut Ui)) {
    let key = id.with("groesse");
    let last: Vec2 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or_default();
    let over = [last.x > room.x + 0.5, last.y > room.y + 0.5];
    let draw = |ui: &mut Ui| {
        ui.scope(|ui| {
            ui.set_min_width(width);
            body(ui);
        })
        .response
        .rect
        .size()
    };
    let now = if over[0] || over[1] {
        egui::ScrollArea::new(over).max_width(room.x).max_height(room.y).show(ui, draw).inner
    } else {
        draw(ui)
    };
    if now != last {
        ui.ctx().data_mut(|d| d.insert_temp(key, now));
        ui.ctx().request_repaint();
    }
}

fn title_height(look: Look) -> f32 {
    match look {
        Look::Mac => 30.0,
        Look::Gnome => 46.0,
        _ => 34.0,
    }
}

/// Titelleiste; gibt `true` zurück, wenn der Schließen-Knopf gedrückt wurde.
fn title_bar(ui: &mut Ui, k: &Tok, title: &str, look: Look) -> bool {
    let mac = look == Look::Mac;
    let h = title_height(look);
    let w = ui.available_width().max(ui.min_rect().width());
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter().clone();
    let font = FontId::proportional(13.0);
    let closed;
    if mac {
        // Ampel wie bei macOS: rot schließt, Gelb/Grün sind in Dialogen ausgegraut
        let r = 7.0;
        let c0 = Pos2::new(rect.left() + 9.0 + r, rect.center().y);
        let hit = Rect::from_center_size(c0, vec2(2.0 * r + 4.0, 2.0 * r + 4.0));
        // hier und bei den anderen Systemen: kein Halt für den Tabulator, das erste Feld kommt zuerst
        let resp = ui.interact(hit, ui.scope_id().with("schliessen"), Sense::CLICK);
        let group = Rect::from_min_max(Pos2::new(rect.left(), rect.top()), Pos2::new(rect.left() + 70.0, rect.bottom()));
        let near = ui.rect_contains_pointer(group);
        p.circle(c0, r, Color32::from_rgb(0xFF, 0x5F, 0x57), Stroke::new(0.5, Color32::from_rgb(0xE0, 0x44, 0x3E)));
        if near {
            let d = 3.0;
            let s = Stroke::new(1.3, Color32::from_rgb(0x4D, 0x00, 0x00));
            p.line_segment([c0 + vec2(-d, -d), c0 + vec2(d, d)], s);
            p.line_segment([c0 + vec2(-d, d), c0 + vec2(d, -d)], s);
        }
        let grey = if k.dark { Color32::from_gray(85) } else { Color32::from_gray(208) };
        for i in 1..3 {
            p.circle(c0 + vec2(23.0 * i as f32 * 0.87, 0.0), r, grey, Stroke::NONE);
        }
        closed = resp.tip_icon(crate::i18n::tr("Schließen")).clicked();
        let g = p.layout_no_wrap(title.to_string(), FontId::new(13.0, super::draw::ui_bold()), k.text);
        let x = (rect.center().x - g.size().x / 2.0).max(rect.left() + 76.0);
        p.galley(Pos2::new(x, rect.center().y - g.size().y / 2.0), g, k.text);
    } else if look != Look::Windows {
        // GNOME: Kopfleiste mit Titel fett in der Mitte, runder grauer Schließen-Knopf rechts;
        // KDE: Titel mittig, runder Knopf, der beim Darüberfahren rot wird
        let gnome = look == Look::Gnome;
        let g = p.layout_no_wrap(title.to_string(), FontId::new(13.0, super::draw::ui_bold()), k.text);
        p.galley(Pos2::new(rect.center().x - g.size().x / 2.0, rect.center().y - g.size().y / 2.0), g, k.text);
        let r = if gnome { 12.0 } else { 9.0 };
        let c = Pos2::new(rect.right() - if gnome { 10.0 } else { 8.0 } - r, rect.center().y);
        let resp = ui.interact(Rect::from_center_size(c, vec2(2.0 * r + 4.0, 2.0 * r + 4.0)), ui.scope_id().with("schliessen"), Sense::CLICK);
        let hot = resp.hovered();
        let down = resp.is_pointer_button_down_on();
        let (fill, fg) = if gnome {
            let a = if down { 46 } else if hot { 30 } else { 18 };
            (if k.dark { Color32::from_white_alpha(a) } else { Color32::from_black_alpha(a) }, k.text)
        } else if hot {
            (Color32::from_rgb(0xDA, 0x44, 0x53), Color32::WHITE)
        } else {
            (Color32::TRANSPARENT, k.text)
        };
        p.circle_filled(c, r, fill);
        let d = if gnome { 4.0 } else { 3.5 };
        let s = Stroke::new(1.4, fg);
        p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], s);
        p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], s);
        closed = resp.tip_icon(crate::i18n::tr("Schließen")).clicked();
    } else {
        p.text(Pos2::new(rect.left() + 14.0, rect.center().y), Align2::LEFT_CENTER, title, font, k.text);
        // ✕ wie in Windows: 46 breit, rot beim Darüberfahren, Ecke rechts oben mitgerundet
        let b = Rect::from_min_max(Pos2::new(rect.right() - 46.0, rect.top()), rect.right_bottom());
        let resp = ui.interact(b, ui.scope_id().with("schliessen"), Sense::CLICK);
        let hot = resp.hovered();
        if hot {
            let fill = if resp.is_pointer_button_down_on() { Color32::from_rgb(0xF1, 0x70, 0x7A) } else { Color32::from_rgb(0xC4, 0x2B, 0x1C) };
            p.rect_filled(b, CornerRadius { ne: 8, ..Default::default() }, fill);
        }
        let c = b.center();
        let d = 5.0;
        let s = Stroke::new(1.0, if hot { Color32::WHITE } else { k.text });
        p.line_segment([c + vec2(-d, -d), c + vec2(d, d)], s);
        p.line_segment([c + vec2(-d, d), c + vec2(d, -d)], s);
        closed = resp.tip_icon(crate::i18n::tr("Schließen")).clicked();
    }
    closed
}

/// Fußzeile mit den Schaltflächen; gibt die gedrückte zurück.
fn footer(ui: &mut Ui, k: &Tok, buttons: &[Btn], look: Look) -> Option<&'static str> {
    let mac = look.cancel_first();
    let mut pressed = None;
    // rechts in der Reihenfolge des Systems
    let rank = |r: Role| match (mac, r) {
        (true, Role::Plain) => 0,
        (true, Role::Cancel) => 1,
        (true, Role::Default) => 2,
        (false, Role::Default) => 0,
        (false, Role::Plain) => 1,
        (false, Role::Cancel) => 2,
        (_, Role::Aside) => 3,
    };
    let mut right: Vec<&Btn> = buttons.iter().filter(|b| b.role != Role::Aside).collect();
    right.sort_by_key(|b| rank(b.role));
    ui.horizontal(|ui| {
        for b in buttons.iter().filter(|b| b.role == Role::Aside) {
            if button(ui, k, b, look) {
                pressed = Some(b.key);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for b in right.iter().rev() {
                if button(ui, k, b, look) {
                    pressed = Some(b.key);
                }
            }
        });
    });
    pressed
}

/// Platz, den alle Schaltflächen nebeneinander brauchen; zwischen links und rechts bleibt eine Lücke.
fn footer_width(ui: &Ui, buttons: &[Btn]) -> f32 {
    let gap = ui.spacing().item_spacing.x;
    let aside = if buttons.iter().any(|b| b.role == Role::Aside) { 12.0 } else { 0.0 };
    buttons.iter().map(|b| button_width(ui, b) + gap).sum::<f32>() + aside
}

fn button_width(ui: &Ui, b: &Btn) -> f32 {
    let text = crate::i18n::tr(b.key).to_string();
    BTN_MIN_W.max(ui.painter().layout_no_wrap(text, FontId::proportional(13.0), Color32::PLACEHOLDER).size().x + 28.0)
}

fn button(ui: &mut Ui, k: &Tok, b: &Btn, look: Look) -> bool {
    let primary = b.role == Role::Default;
    let text = crate::i18n::tr(b.key);
    let enabled = b.gate.open();
    let (fill, fg, stroke) = if primary && enabled {
        (k.accent, k.on_accent, Stroke::NONE)
    } else {
        (k.card, if enabled { k.text } else { k.disabled }, Stroke::new(1.0, k.input_border))
    };
    let h = if look == Look::Gnome { 32.0 } else { BTN_H };
    let radius = look.button_radius(h);
    let btn = egui::Button::new(RichText::new(text).size(13.0).color(fg)).fill(fill).stroke(stroke).corner_radius(radius).min_size(vec2(button_width(ui, b), h));
    ui.add_gated(b.gate.clone(), b.key, btn).clicked()
}

/// Hinweistext in Dialogen (grau, klein) wie die Erklärzeilen in Office-Dialogen.
pub fn hint(ui: &mut Ui, text: &str) {
    let k = Tok::palette(super::ribbon::ui_dark());
    ui.label(RichText::new(text).size(12.0).color(k.dim));
}

/// Oberstes Fenster der Dialog-Ebene (`ctx.top_layer_id()` sieht nur die mittlere Ebene)
pub fn top_dialog(ctx: &egui::Context) -> Option<egui::LayerId> {
    ctx.memory(|m| m.areas().top_layer_id(Order::Foreground))
}
