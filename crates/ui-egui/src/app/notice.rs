//! Hinweis, warum eine Funktion gerade nicht geht: eine kleine Karte oben über der Arbeitsfläche,
//! die von selbst wieder verschwindet. Abschaltbar unter Datei › Einstellungen › Allgemein; in der
//! Statuszeile steht der Grund immer.

use super::icons::{self, Icon};
use super::ribbon::Tok;
use super::syslook::Refused;
use super::*;
use crate::i18n::{tr, tr_dyn, trf};
use egui::{Id, Order, Ui};

/// Wie lange ein Hinweis stehen kann (Sekunden); 0 = bis zum Schließen
pub(super) const TIMES: [(u32, &str); 4] = [(3, "3 Sekunden"), (6, "6 Sekunden"), (12, "12 Sekunden"), (0, "Bis zum Schließen")];
/// Steht da, wenn eine ausgegraute Schaltfläche keinen Grund nennt; das soll nicht vorkommen.
pub(super) const NO_REASON: &str = "Dafür fehlt gerade die Voraussetzung";
/// Dauer ohne eigene Einstellung
pub(super) const SECS: u32 = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    /// geht gerade nicht
    Blocked,
    /// geht, würde hier aber nichts ändern
    Same,
    /// ging nur bei einem Teil der ausgewählten Punkte
    Partly,
    /// ist fehlgeschlagen
    Failed,
}

#[derive(Clone, Debug)]
pub(super) struct Notice {
    kind: Kind,
    /// „Fett“ geht gerade nicht
    pub(super) head: String,
    pub(super) why: String,
    /// zu sehen seit und bis (Zeit von egui); steht ab dem zweiten Bild fest
    since: Option<f64>,
    until: Option<f64>,
    /// ein Bild lang gezeigt. Erst danach läuft die Zeit: Im ersten Bild kann noch ein Dateifenster
    /// des Systems offen gewesen sein, und das nächste Bild kommt dann viel später.
    painted: bool,
    /// dieselbe Meldung kam noch einmal: der Rand leuchtet kurz auf
    again: f64,
    /// blendet aus seit
    closing: Option<f64>,
}

#[cfg(test)]
impl Notice {
    /// Sagt er, dass etwas gar nicht geht?
    pub(super) fn blocked(&self) -> bool {
        self.kind == Kind::Blocked
    }
}

/// Erster Buchstabe groß und ein Punkt am Ende: aus dem Grund wird ein Satz.
fn sentence(t: &str) -> String {
    let t = t.trim();
    let mut c = t.chars();
    let Some(first) = c.next() else { return String::new() };
    let mut s: String = first.to_uppercase().chain(c).collect();
    if s.ends_with(|c: char| c.is_alphanumeric() || matches!(c, ')' | '“' | '”' | '»' | '"')) {
        s.push('.');
    }
    s
}

/// Befehl und Grund einer Meldung aus dem Kern („node.delete: das Thema ist gesperrt“).
pub(super) fn split_error(e: &str) -> (Option<&'static str>, &str) {
    match e.split_once(": ") {
        Some((id, why)) => match mindfrei_core::engine::find_command(id) {
            Some(c) => (Some(c.label), why),
            None => (None, e),
        },
        None => (None, e),
    }
}

impl Mindfrei {
    /// `what` (Name der Funktion) geht gerade nicht, `why` sagt, warum. Beides deutsche Schlüssel
    /// oder schon übersetzt.
    #[track_caller]
    pub(super) fn refuse(&mut self, what: Option<&str>, why: &str) {
        self.tell(Kind::Blocked, what, why);
    }

    /// `what` geht zwar, ändert hier aber nichts.
    #[track_caller]
    pub(super) fn no_change(&mut self, what: Option<&str>, why: &str) {
        self.tell(Kind::Same, what, why);
    }

    /// `what` ging bei `n` von `all` ausgewählten Punkten nicht.
    #[track_caller]
    pub(super) fn left_out(&mut self, what: &str, n: usize, all: usize, why: &str) {
        self.tell(Kind::Partly, Some(what), &trf("Bei {} von {} Punkten ging es nicht: {}", &[&n, &all, &tr_dyn(why)]));
    }

    /// Etwas ist fehlgeschlagen; Meldungen des Kerns beginnen mit der Kennung des Befehls.
    #[track_caller]
    pub(super) fn failed(&mut self, e: &str) {
        let (what, why) = split_error(e);
        let kind = if what.is_some() { Kind::Blocked } else { Kind::Failed };
        self.tell(kind, what, why);
    }

    #[track_caller]
    pub(super) fn tell(&mut self, kind: Kind, what: Option<&str>, why: &str) {
        // Tasten heißen auf jedem System anders
        let why = settings::keys_plain(&tr_dyn(why));
        self.status = match what {
            Some(w) => crate::i18n::with_colon(&tr_dyn(w), &why),
            None => why.clone(),
        };
        self.dev_told(kind, what, &why);
        // abgeschaltet reicht die Statuszeile; ein Fehler erscheint trotzdem, wo es keine gibt
        let bar = self.backstage.is_none() && !self.zen && self.present.is_none();
        if !self.beh.hints && (bar || kind != Kind::Failed) {
            return;
        }
        let what = what.map(tr_dyn);
        let head = match (kind, &what) {
            (Kind::Blocked, Some(w)) => trf("„{}“ geht gerade nicht", &[w]),
            (Kind::Blocked, None) => tr("Das geht gerade nicht").to_string(),
            (Kind::Same, Some(w)) => trf("„{}“ ändert hier nichts", &[w]),
            (Kind::Same, None) => tr("Hier ändert sich nichts").to_string(),
            (Kind::Partly, Some(w)) => trf("„{}“ ging nicht überall", &[w]),
            (Kind::Partly, None) => tr("Das ging nicht überall").to_string(),
            (Kind::Failed, Some(w)) => trf("„{}“ hat nicht geklappt", &[w]),
            (Kind::Failed, None) => tr("Das hat nicht geklappt").to_string(),
        };
        let why = sentence(&why);
        if let Some(n) = self.notice.as_mut().filter(|n| n.closing.is_none() && n.head == head && n.why == why) {
            (n.until, n.painted) = (None, false);
        } else {
            self.notice = Some(Notice { kind, head, why, since: None, until: None, painted: false, again: f64::NEG_INFINITY, closing: None });
        }
        if let Some(c) = &self.ctx {
            c.request_repaint();
        }
    }

    /// Die Einstellungsdatei war beim Start beschädigt: sagen, was jetzt gilt.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn tell_settings(&mut self, found: settings_file::Found) {
        let (head, why) = match found {
            settings_file::Found::Fine => return,
            settings_file::Found::Restored => ("Einstellungen wiederhergestellt", "Die Datei mit den Einstellungen war beschädigt. Es gelten die Werte aus der letzten Sicherung."),
            settings_file::Found::Lost => ("Einstellungen zurückgesetzt", "Die Datei mit den Einstellungen war beschädigt, und es gab keine Sicherung. Es gelten die Standardwerte."),
        };
        self.dev_told(Kind::Failed, Some(head), why);
        self.status = tr(head).to_string();
        self.notice = Some(Notice { kind: Kind::Failed, head: tr(head).to_string(), why: tr(why).to_string(), since: None, until: None, painted: false, again: f64::NEG_INFINITY, closing: None });
    }

    /// So lange bleibt ein Hinweis stehen (Sekunden).
    fn hint_time(&self) -> f64 {
        if self.beh.hint_secs == 0 { f64::INFINITY } else { f64::from(self.beh.hint_secs) }
    }

    /// Klick auf eine ausgegraute Schaltfläche in diesem Bild.
    pub(super) fn take_refused(&mut self, ctx: &egui::Context) {
        if let Some(Refused { what, why }) = syslook::take_refused(ctx) {
            self.dev.grey = Some(what.clone().unwrap_or_default());
            self.refuse(what.as_deref(), if why.is_empty() { NO_REASON } else { &why });
        }
    }

    /// Hinweis zeichnen, oben in `area`; am Ende jedes Bildes, damit er über allem liegt.
    pub(super) fn notice_ui(&mut self, ctx: &egui::Context, area: Rect) {
        self.take_refused(ctx);
        let now = ctx.input(|i| i.time);
        let secs = self.hint_time();
        let Some(n) = &mut self.notice else {
            syslook::set_hint_shown(ctx, false);
            return;
        };
        if !n.painted {
            n.painted = true;
            ctx.request_repaint();
        } else if n.until.is_none() {
            if n.since.is_some() {
                n.again = now;
            }
            n.since.get_or_insert(now);
            n.until = Some(now + secs);
        }
        if n.closing.is_none() && n.until.is_some_and(|t| now >= t) {
            n.closing = Some(now);
        }
        let out = n.closing.map_or(0.0, |t| motion::progress(ctx, t, motion::SHORT));
        if out >= 1.0 {
            self.notice = None;
            syslook::set_hint_shown(ctx, false);
            ctx.request_repaint();
            return;
        }
        syslook::set_hint_shown(ctx, true);
        let n = n.clone();
        // ein aufgeklapptes Menü liegt oben: dann steht der Hinweis unten
        let low = egui::Popup::is_any_open(ctx);
        let id = Id::unique("pj_notice").with(low);
        let shown = motion::progress(ctx, n.since.unwrap_or(now), motion::LONG).min(dialog::entering(ctx, id, motion::SHORT)) * (1.0 - out);
        let k = Tok::of(self.theme());
        let banner = self.view == View::Map && self.backstage.is_none() && self.present.is_none() && self.mode_banner();
        let gap = 12.0 + if banner && !low { 34.0 } else { 0.0 };
        let gear = self.present.is_none() && !self.modal_open();
        let look = Look::new(ctx, &k, &n, area.width(), gear);
        let x = area.center().x - look.size.x / 2.0;
        let y = if low { area.bottom() - 16.0 - look.size.y + 8.0 * (1.0 - shown) } else { area.top() + gap - 8.0 * (1.0 - shown) };
        let rect = Rect::from_min_size(pos2(x.round(), y.round()), look.size);
        // die Karte selbst lässt Klicks durch, nur ihre Schaltflächen nehmen welche an
        egui::Area::new(id).order(Order::Tooltip).interactable(false).fixed_pos(rect.min).constrain(false).fade_in(false).show(ctx, |ui| {
            ui.multiply_opacity(shown);
            look.paint(ui, &k, &n, rect);
        });
        let mut close = false;
        let mut settings = false;
        egui::Area::new(id.with("knöpfe")).order(Order::Tooltip).fixed_pos(look.buttons(rect)).constrain(false).fade_in(false).show(ctx, |ui| {
            ui.multiply_opacity(shown);
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(|ui| {
                settings = gear && button(ui, &k, Icon::Settings, "Hinweise einstellen");
                close = button(ui, &k, Icon::Close, "Hinweis schließen");
            });
        });
        ctx.move_to_top(egui::LayerId::new(Order::Tooltip, id.with("knöpfe")));
        // liest man gerade, bleibt er stehen
        let reading = ctx.input(|i| i.pointer.latest_pos()).is_some_and(|p| rect.contains(p));
        if let Some(m) = self.notice.as_mut().filter(|m| m.closing.is_none()) {
            if reading {
                m.until = m.until.map(|t| t.max(now + 1.5));
            }
            if close || settings {
                m.closing = Some(now);
            }
            if let Some(t) = m.until.filter(|t| t.is_finite()) {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64((t - now).clamp(0.02, 60.0)));
            }
        }
        if settings {
            self.opt_cat = backstage::OptCat::General;
            self.run("file.options");
        }
    }

    /// Steht oben auf der Arbeitsfläche ein Band („Format übertragen: …“, „Fokus: …“)?
    fn mode_banner(&self) -> bool {
        self.painter_from.is_some() || self.link_pick.is_some() || self.link_from.is_some() || self.view_root.is_some() || self.table_tool_banner().is_some()
    }
}

const PAD: f32 = 14.0;
const ICON: f32 = 20.0;
/// Seitenlänge der kleinen Schaltflächen rechts
const BTN: f32 = 22.0;

/// Maße und gesetzter Text der Karte
struct Look {
    size: Vec2,
    head: std::sync::Arc<egui::Galley>,
    why: std::sync::Arc<egui::Galley>,
    buttons: f32,
}

impl Look {
    fn new(ctx: &egui::Context, k: &Tok, n: &Notice, room: f32, gear: bool) -> Self {
        let buttons = if gear { 2.0 * BTN + 2.0 } else { BTN };
        let around = PAD + ICON + 10.0 + 12.0 + buttons + 8.0;
        let wrap = (room - 24.0 - around).clamp(140.0, 420.0);
        let p = ctx.layer_painter(egui::LayerId::background());
        let head = p.layout(n.head.clone(), FontId::new(13.5, draw::ui_bold()), k.text, wrap);
        let why = p.layout(n.why.clone(), FontId::proportional(13.0), k.text, wrap);
        let w = head.size().x.max(why.size().x).max(150.0);
        let h = head.size().y + if n.why.is_empty() { 0.0 } else { 3.0 + why.size().y };
        Look { size: vec2((around + w).ceil(), (h + 22.0).ceil()), head, why, buttons }
    }

    fn buttons(&self, r: Rect) -> Pos2 {
        pos2(r.right() - 8.0 - self.buttons, r.top() + 8.0)
    }

    fn paint(&self, ui: &mut Ui, k: &Tok, n: &Notice, r: Rect) {
        let ctx = ui.ctx().clone();
        let mark = match n.kind {
            Kind::Failed => Color32::from_rgb(0xC5, 0x0F, 0x1F),
            _ => k.accent,
        };
        // wie die Infoleiste in Windows: leicht getönte Karte, links der farbige Kreis
        let fill = ribbon::mix_c(k.menu_bg, mark, if k.dark { 0.14 } else { 0.07 });
        let flash = 1.0 - motion::progress(&ctx, n.again, 0.6);
        let edge = ribbon::mix_c(ribbon::mix_c(k.input_border, mark, 0.35), mark, flash);
        let p = ui.painter();
        let shadow = egui::epaint::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if k.dark { 120 } else { 48 }) };
        p.add(shadow.as_shape(r, CornerRadius::same(8)));
        p.rect(r, CornerRadius::same(8), fill, Stroke::new(1.0 + flash, edge), StrokeKind::Inside);
        let c = pos2(r.left() + PAD + ICON / 2.0, r.top() + 11.0 + self.head.size().y / 2.0);
        p.circle_filled(c, 9.0, mark);
        let on = if n.kind == Kind::Failed { Color32::WHITE } else { k.on_accent };
        p.text(c, Align2::CENTER_CENTER, if n.kind == Kind::Failed { "!" } else { "i" }, FontId::new(13.0, draw::ui_bold()), on);
        let x = r.left() + PAD + ICON + 10.0;
        p.galley(pos2(x, r.top() + 11.0), self.head.clone(), k.text);
        p.galley(pos2(x, r.top() + 11.0 + self.head.size().y + 3.0), self.why.clone(), k.text);
        // auch für Vorleseprogramme
        let resp = ui.allocate_rect(r, Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Alert, true, format!("{}. {}", n.head, n.why)));
    }
}

fn button(ui: &mut Ui, k: &Tok, icon: Icon, tip: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(BTN, BTN), Sense::click());
    ribbon::paint_fill(ui, r, 4.0, &resp, k, false, true);
    icons::paint(ui.painter(), r.shrink(3.0), icon, k.dim, k.dim);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr(tip)));
    // der Hinweis selbst steht nicht im Protokoll: Ihn zu schließen ist dort kein Klick ohne Wirkung
    resp.means(|| format!("„{}“", tr(tip))).tip_icon(tr(tip)).clicked()
}

#[cfg(test)]
mod tests;
