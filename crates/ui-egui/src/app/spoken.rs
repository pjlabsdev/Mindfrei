//! Was Vorleseprogramme erfahren: Jedes Feld heißt wie die Beschriftung daneben, und wer in der Map mit
//! den Tasten wandert, hört den gewählten Punkt und jeden Hinweis.
//!
//! Die Namen entstehen aus dem fertigen Bild, nicht an jedem Feld einzeln. Neue Fenster brauchen dafür
//! nichts; `accessible_name` ist nur nötig, wenn neben einem Feld nichts steht.

use super::*;
use egui::accesskit::{Live, Node, NodeId as TreeId, Rect as Bounds, Role, TreeUpdate};
use std::collections::HashMap;

pub(super) fn install(ctx: &egui::Context) {
    ctx.add_plugin(Names);
}

struct Names;

impl egui::Plugin for Names {
    fn debug_name(&self) -> &'static str {
        "Namen für Vorleseprogramme"
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        if listening(ui.ctx()) {
            name_drawn(ui.ctx());
        }
    }

    /// Ohne Vorleseprogramm gibt es keinen Baum, dann kostet das nichts.
    fn output_hook(&mut self, _: &egui::Context, out: &mut egui::FullOutput) {
        if let Some(tree) = &mut out.platform_output.accesskit_update {
            name_fields(tree);
        }
    }
}

/// Selbst gezeichnete Schaltflächen, Karten und Zeilen haben für egui nur eine Fläche. Sie heißen nach
/// dem Text, der auf ihnen steht, und nicht nach ihrem Infotext.
fn name_drawn(ctx: &egui::Context) {
    let read = devmode::painted::Painted::now(ctx, None);
    let screen = ctx.content_rect();
    let all: Vec<egui::WidgetRect> = ctx.viewport(|v| v.this_pass.widgets.layers().flat_map(|(_, w)| w.iter()).filter(|w| w.sense.senses_click() && w.sense.is_focusable()).copied().collect());
    for w in all {
        if !ctx.has_accesskit_node(w.id) {
            continue;
        }
        let huge = w.rect.width() > screen.width() * 0.5 && w.rect.height() > screen.height() * 0.5;
        let text = if !huge {
            in_one_line(&read.on(&w)).chars().take(MOST).collect()
        } else if w.layer_id.order == egui::Order::Background {
            crate::i18n::tr("Arbeitsfläche").to_string()
        } else {
            String::new()
        };
        ctx.accesskit_node_builder(w.id, |n| {
            if n.role() != Role::Unknown {
                return;
            }
            // „F“ für „Fett“ sagt weniger als der Infotext
            let named = n.label().is_some_and(|l| !l.is_empty());
            let by_tip = named && n.label() == n.description();
            if text.chars().any(char::is_alphanumeric) && (!named || by_tip && is_name(&text)) {
                n.set_label(text);
            }
            if !huge {
                n.set_role(Role::Button);
            }
        });
    }
}

/// Die Zeilen einer Beschriftung hintereinander. Große Schaltflächen trennen ihr Wort und zeichnen jede
/// Zeile für sich: „Tasten-“ und „kürzel“.
fn in_one_line(rows: &[String]) -> String {
    rows.join("\n").replace("-\n", "").replace('\n', " ")
}

/// So viele Zeichen eines Texts gehören höchstens zum Namen.
const MOST: usize = 200;

/// Felder, die von sich aus nur ihren Wert nennen.
fn is_field(r: Role) -> bool {
    matches!(r, Role::TextInput | Role::MultilineTextInput | Role::PasswordInput | Role::Slider | Role::SpinButton | Role::ComboBox)
}

/// Mehr als eine Einheit wie „%“ oder „pt“.
fn is_name(t: &str) -> bool {
    t.trim_end().ends_with(':') || t.chars().filter(|c| c.is_alphabetic()).count() > 2
}

fn name_fields(tree: &mut TreeUpdate) {
    let parents: HashMap<TreeId, TreeId> = tree.nodes.iter().flat_map(|(id, n)| n.children().iter().map(move |c| (*c, *id))).collect();
    // Fenster oder Leiste, in der ein Element liegt: Eine Beschriftung dahinter zählt nicht
    let window = |mut id: TreeId| {
        let mut last = id;
        for _ in 0..200 {
            match parents.get(&id) {
                Some(p) => (last, id) = (id, *p),
                None => break,
            }
        }
        last
    };
    let labels: Vec<(TreeId, Bounds, String)> =
        tree.nodes.iter().filter(|(_, n)| n.role() == Role::Label).filter_map(|(id, n)| Some((window(*id), n.bounds()?, n.value().filter(|t| is_name(t))?.trim().trim_end_matches(':').to_string()))).collect();
    for (id, n) in &mut tree.nodes {
        // ein ausdrücklich vergebener Name bleibt; eine Auswahlliste nennt sich nach ihrem Wert
        let list = n.role() == Role::ComboBox;
        if !is_field(n.role()) || !n.labelled_by().is_empty() || (!list && n.label().is_some_and(is_name)) {
            continue;
        }
        let Some(b) = n.bounds() else { continue };
        let home = window(*id);
        match beside(b, labels.iter().filter(|l| l.0 == home).map(|l| (l.1, l.2.as_str()))) {
            Some(name) => {
                if list && n.value().is_none() {
                    if let Some(now) = n.label().map(String::from) {
                        n.set_value(now);
                    }
                }
                n.set_label(name);
            }
            None => {
                if let Some(hint) = n.placeholder().filter(|h| !list && is_name(h)).map(String::from) {
                    n.set_label(hint);
                }
            }
        }
    }
}

/// Beschriftung eines Felds: die nächste links in derselben Zeile, sonst die direkt darüber.
fn beside<'a>(b: Bounds, labels: impl Iterator<Item = (Bounds, &'a str)>) -> Option<String> {
    let row = b.y1 - b.y0;
    let mut best: Option<(f64, &str)> = None;
    for (l, text) in labels {
        let middle = (l.y0 + l.y1) / 2.0;
        let left = l.x1 <= b.x0 + 2.0 && middle > b.y0 && middle < b.y1.min(b.y0 + 2.0 * row.min(30.0));
        let above = l.y1 <= b.y0 + 4.0 && b.y0 - l.y1 < 16.0 && l.x0 < b.x1 && l.x1 > b.x0 && (l.x0 - b.x0).abs() < 24.0;
        // was in derselben Zeile steht, geht immer vor
        let far = match (left, above) {
            (true, _) if b.x0 - l.x1 < 400.0 => b.x0 - l.x1,
            (_, true) => 1000.0 + b.y0 - l.y1,
            _ => continue,
        };
        if best.is_none_or(|(d, _)| far < d) {
            best = Some((far, text));
        }
    }
    best.map(|(_, t)| t.to_string())
}

/// Aussehen des Texts im gewählten Punkt.
#[derive(Clone, PartialEq)]
pub(super) struct Format {
    id: NodeId,
    marks: [bool; 4],
    font: String,
    /// Punkt
    size: f32,
    align: Option<String>,
    color: Option<String>,
}

impl Format {
    pub(super) fn of(app: &Mindfrei) -> Format {
        let (m, id) = (&app.s.map, app.s.sel);
        let Some(n) = m.nodes.get(id).filter(|n| n.alive) else { return Format { id, marks: [false; 4], font: String::new(), size: 0.0, align: None, color: None } };
        let depth = m.depth(id);
        Format {
            id,
            marks: [m.is_bold(id, depth), n.italic, n.underline, n.strike],
            font: n.font.clone().or_else(|| m.style.font.clone()).unwrap_or_else(|| crate::fonts::DEFAULT.into()),
            size: crate::model::base_font_size(depth) * n.font_scale.unwrap_or(1.0),
            align: n.align.clone(),
            color: n.text_color.clone(),
        }
    }

    /// „Fett ein, Schriftgröße: 14 Pt.“
    fn changed(&self, before: &Format) -> Option<(NodeId, String)> {
        use crate::i18n::{tr, trf};
        let mut said = Vec::new();
        for (i, name) in ["Fett", "Kursiv", "Unterstrichen", "Durchgestrichen"].into_iter().enumerate() {
            if self.marks[i] != before.marks[i] {
                said.push(trf(if self.marks[i] { "{} ein" } else { "{} aus" }, &[&tr(name)]));
            }
        }
        if self.font != before.font {
            said.push(format!("{} {}", tr("Schriftart:"), self.font));
        }
        if (self.size - before.size).abs() > 0.05 {
            said.push(format!("{}: {}", tr("Schriftgröße"), trf("{} Pt.", &[&crate::i18n::localized(((self.size * 10.0).round() / 10.0).to_string())])));
        }
        if self.align != before.align {
            let how = match self.align.as_deref() {
                Some("left") => "Linksbündig",
                Some("center") => "Zentriert",
                Some("right") => "Rechtsbündig",
                _ => "Automatisch",
            };
            said.push(format!("{} {}", tr("Ausrichtung:"), tr(how)));
        }
        if self.color != before.color {
            said.push(format!("{} {}", tr("Schriftfarbe:"), self.color.as_deref().unwrap_or(tr("Automatisch"))));
        }
        (!said.is_empty()).then(|| (self.id, said.join(", ")))
    }
}

/// Hört ein Vorleseprogramm mit?
pub(super) fn listening(ctx: &egui::Context) -> bool {
    let mut on = false;
    ctx.accesskit_node_builder(egui::Id::unique("pj_spoken"), |_| on = true);
    on
}

impl Mindfrei {
    /// Unsichtbare Zeile, die ein Vorleseprogramm bei jeder Änderung vorliest: ein Hinweis, sonst der
    /// gewählte Punkt mit Ebene und Zahl seiner Unterpunkte.
    pub(super) fn spoken_ui(&self, ctx: &egui::Context) {
        let id = egui::Id::unique("pj_spoken");
        if listening(ctx) {
            let text = self.spoken();
            ctx.accesskit_node_builder(id, |n: &mut Node| {
                n.set_role(Role::Status);
                n.set_live(Live::Polite);
                n.set_label(text);
            });
        }
    }

    /// Merkt sich, was ein Befehl am Aussehen des gewählten Punkts geändert hat, damit es vorgelesen wird.
    pub(super) fn say_format(&mut self, before: &Format) {
        let now = Format::of(self);
        self.said = if now.id == before.id { now.changed(before) } else { None };
    }

    pub(super) fn spoken(&self) -> String {
        if let Some(n) = &self.notice {
            return format!("{} {}", n.head, n.why).trim().to_string();
        }
        if let Some((_, t)) = self.said.as_ref().filter(|s| s.0 == self.s.sel && self.backstage.is_none()) {
            return t.clone();
        }
        // im Dateibereich und beim Schreiben spricht das Feld selbst
        let id = self.s.sel;
        let Some(n) = self.s.map.nodes.get(id).filter(|n| n.alive && self.backstage.is_none() && self.edit.is_none()) else { return String::new() };
        let mut parts = vec![n.text.replace('\n', " ")];
        parts.push(match self.s.map.depth(id) {
            0 => crate::i18n::tr("Zentrales Thema").to_string(),
            d => crate::i18n::trf("Ebene {}", &[&d.to_string()]),
        });
        if !n.children.is_empty() {
            parts.push(crate::i18n::trf("Unterpunkte: {}", &[&n.children.len().to_string()]));
        }
        // Callout, Zusammenfassung und Bildbeschreibung sind Text, den sonst nur sieht, wer hinschaut
        let alt = mindfrei_core::imaging::alt(n);
        for (what, text) in [("Bild", n.image.as_ref().map(|_| alt)), ("Callout", n.callout.as_deref()), ("Zusammenfassung", n.summary.as_deref())] {
            match text.map(str::trim) {
                Some("") => parts.push(crate::i18n::tr(what).to_string()),
                Some(t) => parts.push(format!("{}: {}", crate::i18n::tr(what), t.replace('\n', " "))),
                None => {}
            }
        }
        for (on, what) in [(n.formula.is_some(), "Formel"), (n.folded && !n.children.is_empty(), "eingeklappt"), (!n.note.is_empty(), "Notiz"), (n.link.is_some(), "Link"), (n.has_comments(), "Kommentar"), (n.table.is_some(), "Tabelle")] {
            if on {
                parts.push(crate::i18n::tr(what).to_string());
            }
        }
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests;
