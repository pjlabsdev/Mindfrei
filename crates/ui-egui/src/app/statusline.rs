//! Was die Statusleiste zeigt: Ein Rechtsklick darauf wählt es aus, wie in Word.

use super::*;
use crate::app::syslook::SysUi as _;
use crate::i18n::{count, tr, trf};

/// Dokument und Stand, zu denen die gezählten Wörter gehören
pub(super) type Seen = ((u32, (u64, u64), bool), usize);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Shown {
    pub(super) mode: bool,
    hits: bool,
    level: bool,
    children: bool,
    topics: bool,
    words: bool,
    pub(super) focus: bool,
    pub(super) views: bool,
    pub(super) zoom: bool,
    /// Anzahl und Summe der ausgewählten Punkte
    selection: bool,
    filter: bool,
}

/// Was ein Klick auf eine Angabe tut.
pub(super) enum Click {
    /// kopiert den Wert
    Copy(String),
    Run(&'static str),
}

impl Default for Shown {
    fn default() -> Self {
        Shown { mode: true, hits: true, level: true, children: true, topics: true, words: false, focus: true, views: true, zoom: true, selection: true, filter: true }
    }
}

impl Mindfrei {
    /// Angaben zur Map und zum ausgewählten Punkt, von links nach rechts.
    pub(super) fn status_parts(&mut self) -> Vec<(String, Option<Click>)> {
        let s = self.beh.status;
        let mut out = Vec::new();
        if s.hits && !self.review.found.is_empty() {
            out.push((trf("Treffer: {}", &[&count(self.review.found.len())]), None));
        }
        if self.s.read_only {
            out.push((tr("Schreibgeschützt").into(), Some(Click::Run("file.unlock"))));
        }
        if let Some(n) = self.filter_hits().filter(|_| s.filter) {
            out.push((trf("Gefiltert: {} von {}", &[&count(n), &count(self.s.map.count())]), Some(Click::Run("view.filter"))));
        }
        if s.selection && !self.multi.is_empty() {
            let ids = self.targets();
            out.push((trf("Ausgewählt: {}", &[&count(ids.len())]), Some(Click::Copy(ids.len().to_string()))));
            for (name, sum, n, unit) in mindfrei_core::rollup::of_selection(&self.s.map, &ids).into_iter().filter(|x| x.2 > 0) {
                let value = if unit.is_empty() { mindfrei_core::rollup::shown(sum) } else { format!("{} {unit}", mindfrei_core::rollup::shown(sum)) };
                let name = if name.is_empty() { tr("Summe").to_string() } else { trf("Summe {}", &[&name]) };
                out.push((format!("{name}: {value}"), Some(Click::Copy(mindfrei_core::rollup::shown(sum)))));
                if n > 1 {
                    let avg = mindfrei_core::rollup::shown(sum / n as f64);
                    out.push((trf("Mittelwert: {}", &[&avg]), Some(Click::Copy(avg))));
                }
            }
        }
        if !self.no_topic() {
            let id = self.s.sel;
            if s.level {
                out.push((trf("Ebene: {}", &[&self.s.map.depth(id)]), None));
            }
            if s.children {
                out.push((trf("Unterpunkte: {}", &[&count(self.s.map.nodes[id].children.len())]), None));
            }
        }
        if s.topics {
            out.push((trf("Punkte: {}", &[&count(self.s.map.count())]), None));
        }
        if s.words {
            out.push((trf("Wörter: {}", &[&count(self.word_total())]), None));
        }
        out
    }

    /// Anklickbare Angabe: kopiert ihren Wert wie die Statusleiste von Excel oder öffnet etwas.
    pub(super) fn status_click(&mut self, ui: &mut egui::Ui, text: String, c: Click) {
        let k = ribbon::Tok::palette(ui.visuals().dark_mode);
        let r = ui.add(egui::Label::new(egui::RichText::new(&text).size(12.5).color(k.dim)).selectable(false).sense(Sense::click()));
        let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
        match c {
            Click::Copy(v) => {
                if r.tip(tr("Klick kopiert den Wert")).clicked() {
                    self.status = trf("„{}“ kopiert", &[&v]);
                    ui.ctx().copy_text(v);
                }
            }
            Click::Run(id) => {
                let tip = if id == "file.unlock" { "Das Kennwort zum Ändern eingeben" } else { "Filter ansehen und ändern" };
                if r.tip(tr(tip)).clicked() {
                    self.run(id);
                }
            }
        }
    }

    /// Wörter wie im Fenster „Wörter zählen“; gezählt wird nur nach einer Änderung.
    fn word_total(&mut self) -> usize {
        let now = (self.document, self.s.revision(), self.every_page);
        if let Some((_, n)) = self.words_seen.filter(|w| w.0 == now) {
            return n;
        }
        let n = if self.every_page { self.s.map.count_all_pages(false) } else { self.s.map.count_words(&self.s.map.preorder(), false) }.words;
        self.words_seen = Some((now, n));
        n
    }

    /// Menü zum Rechtsklick auf die Statusleiste; es bleibt offen, bis man daneben klickt.
    pub(super) fn status_menu(&mut self, bar: &egui::Response) {
        egui::Popup::context_menu(bar).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            syslook::menu_head(ui, tr("Statusleiste anpassen"));
            syslook::menu_body(ui, |ui| {
                let s = &mut self.beh.status;
                for (on, name) in [
                    (&mut s.mode, "Modus (Bereit, Bearbeiten)"),
                    (&mut s.hits, "Treffer der Suche"),
                    (&mut s.level, "Ebene"),
                    (&mut s.children, "Zahl der Unterpunkte"),
                    (&mut s.topics, "Zahl der Punkte"),
                    (&mut s.words, "Wörter der Map"),
                    (&mut s.selection, "Anzahl und Summe der Auswahl"),
                    (&mut s.filter, "Filter"),
                    (&mut s.focus, "Fokus"),
                    (&mut s.views, "Ansichten"),
                    (&mut s.zoom, "Zoom"),
                ] {
                    ui.sys_checkbox(on, tr(name));
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_right_click_chooses_what_is_shown() {
        let mut p = surfaces::start(|_| {});
        p.frames(vec![], 3);
        let shows = |p: &mut buttons::Probe, t: &str| p.frames(vec![], 2).1.iter().any(|(_, x)| x.starts_with(t));
        assert!(shows(&mut p, "Punkte: ") && !shows(&mut p, "Wörter: "));
        let at = pos2(p.app.ctx.as_ref().unwrap().content_rect().center().x, p.app.ctx.as_ref().unwrap().content_rect().bottom() - 8.0);
        let button = |pressed: bool| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE };
        p.frames(vec![egui::Event::PointerMoved(at)], 1);
        p.frames(vec![button(true)], 1);
        p.frames(vec![button(false)], 3);
        assert!(p.shows("Statusleiste anpassen"));
        p.press("Wörter der Map");
        assert!(p.app.beh.status.words && p.shows("Statusleiste anpassen"), "das Menü bleibt offen");
        p.press("Zahl der Punkte");
        p.frames(vec![], 2);
        assert!(shows(&mut p, "Wörter: ") && !shows(&mut p, "Punkte: "));
    }
}
