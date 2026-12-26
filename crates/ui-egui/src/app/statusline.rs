//! Was die Statusleiste zeigt: Ein Rechtsklick darauf wählt es aus, wie in Word.

use super::*;
use crate::app::syslook::SysUi as _;
use crate::i18n::{tr, trf};

/// Dokument und Stand, zu denen die gezählten Wörter gehören
pub(super) type Seen = ((u32, (u64, u64)), usize);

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
}

impl Default for Shown {
    fn default() -> Self {
        Shown { mode: true, hits: true, level: true, children: true, topics: true, words: false, focus: true, views: true, zoom: true }
    }
}

impl Mindfrei {
    /// Angaben zur Map und zum ausgewählten Punkt, von links nach rechts.
    pub(super) fn status_parts(&mut self) -> Vec<String> {
        let s = self.beh.status;
        let mut out = Vec::new();
        if s.hits && !self.review.found.is_empty() {
            out.push(trf("Treffer: {}", &[&self.review.found.len()]));
        }
        if !self.no_topic() {
            let id = self.s.sel;
            if s.level {
                out.push(trf("Ebene: {}", &[&self.s.map.depth(id)]));
            }
            if s.children {
                out.push(trf("Unterpunkte: {}", &[&self.s.map.nodes[id].children.len()]));
            }
        }
        if s.topics {
            out.push(trf("Punkte: {}", &[&self.s.map.count()]));
        }
        if s.words {
            out.push(trf("Wörter: {}", &[&self.word_total()]));
        }
        out
    }

    /// Wörter der ganzen Map; gezählt wird nur nach einer Änderung.
    fn word_total(&mut self) -> usize {
        let now = (self.document, self.s.revision());
        if let Some((_, n)) = self.words_seen.filter(|w| w.0 == now) {
            return n;
        }
        let n = self.s.map.count_words(&self.s.map.preorder(), false).words;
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
