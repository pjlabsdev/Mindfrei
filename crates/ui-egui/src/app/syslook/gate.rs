//! Warum etwas gerade nicht geht. Jede ausgegraute Schaltfläche kennt ihren Grund: Er steht im
//! Infotext, und ein Klick darauf blendet ihn als Hinweis ein (`app/notice.rs`).

use super::Tips as _;
use crate::i18n::{tr, tr_dyn, trf};
use egui::{Context, Id, InnerResponse, Response, Ui, Widget};
use std::borrow::Cow;

/// Geht etwas gerade, und wenn nicht, warum? Der Grund ist ein ganzer Satz (deutscher Schlüssel)
/// und sagt, was man dafür tun kann.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gate(Option<Cow<'static, str>>);

impl Gate {
    pub const OPEN: Gate = Gate(None);

    pub fn closed(why: impl Into<Cow<'static, str>>) -> Self {
        Gate(Some(why.into()))
    }

    pub fn open(&self) -> bool {
        self.0.is_none()
    }

    /// Noch eine Bedingung; genannt wird der erste Grund, der zutrifft.
    pub fn and(self, ok: bool, why: &'static str) -> Self {
        if self.open() { gate(ok, why) } else { self }
    }

    /// Der Grund, solange es nicht geht.
    pub fn reason(&self) -> Option<&str> {
        self.0.as_deref()
    }

    /// Infotext: wozu die Schaltfläche da ist und warum sie gerade nicht geht (beides übersetzt).
    pub fn tip(&self, text: &str) -> String {
        match self.reason().filter(|w| !w.is_empty()) {
            None => text.to_string(),
            Some(w) => {
                let w = trf("Geht gerade nicht: {}", &[&crate::app::settings::keys_plain(&tr_dyn(w))]);
                if text.is_empty() { w } else { format!("{text}\n\n{w}") }
            }
        }
    }
}

/// Geht nur, wenn `ok`, sonst aus diesem Grund nicht.
pub fn gate(ok: bool, why: &'static str) -> Gate {
    if ok { Gate::OPEN } else { Gate::closed(why) }
}

/// Ohne Grund: nur für Schaltflächen, die immer gehen. Wer ausgraut, nennt einen (Test
/// `every_grey_button_says_why`).
impl From<bool> for Gate {
    fn from(ok: bool) -> Self {
        #[cfg(test)]
        assert!(ok, "ohne Grund ausgegraut: hier gehört ein Gate hin");
        gate(ok, "")
    }
}

/// Klick auf etwas, das gerade nicht geht.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refused {
    /// Name der Schaltfläche, schon übersetzt
    pub what: Option<String>,
    pub why: String,
}

fn slot() -> Id {
    Id::unique("pj_refused")
}

/// Klick auf etwas Ausgegrautes seit dem letzten Aufruf (am Ende jedes Bildes abgeholt).
pub fn take_refused(ctx: &Context) -> Option<Refused> {
    ctx.data_mut(|d| d.remove_temp::<Refused>(slot()))
}

fn name(label: &str) -> Option<String> {
    let t = label.replace("-\n", "").replace('\n', " ");
    let t = t.trim().trim_end_matches(['…', ':']).trim_end();
    (!t.is_empty()).then(|| t.to_string())
}

/// Name aus der Beschriftung, bei reinen Symbolen aus dem Anfang des Infotexts.
pub fn button_name(label: &str, tip: &str) -> Option<String> {
    name(label).or_else(|| {
        let t = tip.split(['(', ':', ';', '–', '\n']).next().and_then(name)?;
        (t.chars().count() <= 40).then_some(t)
    })
}

fn note(ctx: &Context, what: Option<String>, g: &Gate) {
    if let Some(why) = g.reason() {
        ctx.data_mut(|d| d.insert_temp(slot(), Refused { what, why: why.to_string() }));
    }
}

/// Alles Ausgegraute aus dem letzten Bild, auch Schaltflächen, die sich selbst zeichnen und für
/// egui deshalb keine ausgegrauten Bedienelemente sind.
#[cfg(test)]
pub fn grey(ctx: &Context) -> Vec<(egui::Rect, egui::LayerId)> {
    let (pass, list): (u64, Vec<_>) = ctx.data(|d| d.get_temp(slot().with("grau"))).unwrap_or_default();
    if pass + 1 == ctx.cumulative_pass_nr() { list } else { Vec::new() }
}

/// Ein Klick auf `r`, solange es nicht geht: den Grund für den Hinweis merken.
pub fn refuse_click(r: &Response, what: Option<String>, g: &Gate) {
    #[cfg(test)]
    if !g.open() {
        let now = r.ctx.cumulative_pass_nr();
        r.ctx.data_mut(|d| {
            let (pass, list) = d.get_temp_mut_or_default::<(u64, Vec<_>)>(slot().with("grau"));
            if *pass != now {
                (*pass, *list) = (now, Vec::new());
            }
            list.push((r.interact_rect, r.layer_id));
        });
    }
    if !g.open() && r.contains_pointer() && r.ctx.input(|i| i.pointer.primary_clicked()) {
        note(&r.ctx, what, g);
    }
}

/// Dasselbe für die Eingabetaste auf einer Schaltfläche, die gerade nicht geht. `label`: ihre
/// Beschriftung (deutscher Schlüssel).
pub fn refuse_key(ctx: &Context, label: &str, g: &Gate) {
    note(ctx, name(tr(label)), g);
}

/// Steht gerade ein Hinweis? Dann bleibt der Infotext mit demselben Grund daneben weg.
pub fn set_hint_shown(ctx: &Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(slot().with("steht"), on));
}

/// Infotext und Klick einer Schaltfläche, die sich selbst zeichnet. `tip`: wozu sie da ist (schon
/// übersetzt), `icon`: Symbol ohne Beschriftung.
pub fn explain(r: Response, g: &Gate, what: Option<String>, tip: &str, icon: bool) -> Response {
    refuse_click(&r, what, g);
    let t = g.tip(tip);
    if !g.open() && r.ctx.data(|d| d.get_temp(slot().with("steht"))).unwrap_or(false) {
        super::tips::describe(&r, &t);
        return r;
    }
    if icon { r.tip_icon(t) } else { r.tip(t) }
}

/// Bedienelemente, die gerade nicht gehen und sagen, warum.
pub trait Gated {
    /// Schaltfläche mit Beschriftung (deutscher Schlüssel)
    fn button_if(&mut self, gate: impl Into<Gate>, label: &str) -> Response;
    /// Beliebiges Bedienelement; `what`: sein Name, wenn es keine eigene Beschriftung hat
    fn add_gated(&mut self, gate: impl Into<Gate>, what: &str, widget: impl Widget) -> Response;
    /// Mehrere Bedienelemente mit demselben Grund
    fn gated<R>(&mut self, gate: impl Into<Gate>, what: &str, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R>;
}

impl Gated for Ui {
    fn button_if(&mut self, gate: impl Into<Gate>, label: &str) -> Response {
        self.add_gated(gate, label, egui::Button::new(tr(label)))
    }

    fn add_gated(&mut self, gate: impl Into<Gate>, what: &str, widget: impl Widget) -> Response {
        let g = gate.into();
        let r = self.add_enabled(g.open(), widget);
        if g.open() { r } else { explain(r, &g, name(tr(what)), "", false) }
    }

    fn gated<R>(&mut self, gate: impl Into<Gate>, what: &str, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let g = gate.into();
        let r = self.add_enabled_ui(g.open(), add);
        if !g.open() {
            explain(r.response.clone(), &g, name(tr(what)), "", false);
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_label_or_tip() {
        assert_eq!(button_name("Rück-\ngängig", "").as_deref(), Some("Rückgängig"));
        assert_eq!(button_name("Raster\neinstellen", "").as_deref(), Some("Raster einstellen"));
        assert_eq!(button_name("Speichern …", "").as_deref(), Some("Speichern"));
        assert_eq!(button_name("", "Punkt nach oben verschieben (⌘↑)").as_deref(), Some("Punkt nach oben verschieben"));
        assert_eq!(button_name("", "Einzug verkleinern: eine Ebene höher (⌘←)").as_deref(), Some("Einzug verkleinern"));
        assert_eq!(button_name("", "Sortieren, an den Anfang oder an das Ende, teilen, zusammenführen, ausrichten"), None);
    }

    #[test]
    fn the_first_reason_counts() {
        let g = gate(true, "a").and(false, "b").and(false, "c");
        assert_eq!((g.open(), g.reason()), (false, Some("b")));
        assert!(Gate::from(true).open());
        assert_eq!(gate(true, "a").tip("Fett"), "Fett");
        assert_eq!(gate(false, "Darum").tip("Fett"), "Fett\n\nGeht gerade nicht: Darum");
    }
}
