//! Laut vorlesen wie in Word: Die Schaltfläche beginnt und beendet es, die Auswahl wandert mit.

use super::*;
use mindfrei_core::speech::{self, State};

/// Ein laufendes Vorlesen dieses Fensters
pub(super) struct Reading {
    ticket: u64,
    /// Datei und Seite, aus denen vorgelesen wird
    from: (Option<PathBuf>, usize),
    /// zuletzt vorgelesener Punkt
    last: Option<NodeId>,
    list: Vec<(NodeId, String)>,
    /// Tempo, mit dem die Stimme gerade spricht
    rate: i32,
}

const NAME: &str = "Laut vorlesen";

impl Mindfrei {
    pub(super) fn run_speech(&mut self, id: &str) -> bool {
        if id != "speech.toggle" {
            return false;
        }
        if self.reading.take().is_some() {
            speech::stop();
            self.status.clear();
            return true;
        }
        self.commit_edit();
        self.read_out(None);
        true
    }

    /// Beginnt vorzulesen; mit `again` geht es nach neuem Tempo bei diesem Punkt weiter.
    fn read_out(&mut self, again: Option<Vec<(NodeId, String)>>) {
        // wie markierter Text in Word: Ist mehr als das zentrale Thema gewählt, gilt es nur dafür
        let from = if self.no_topic() { vec![self.view_root.unwrap_or(self.s.map.root)] } else { self.targets_in_order() };
        let list = again.unwrap_or_else(|| speech::passages(&self.s.map, &from));
        let ctx = self.ctx.clone();
        let step = move || {
            if let Some(c) = &ctx {
                c.request_repaint();
            }
        };
        match speech::start(list.clone(), &self.spell_lang(), self.beh.speech_rate, cfg!(test), step) {
            Ok(ticket) => {
                self.reading = Some(Reading { ticket, from: self.read_from(), last: None, list, rate: self.beh.speech_rate });
                self.status = "Mindfrei liest vor. Esc beendet es.".into();
            }
            Err(e) => self.refuse(Some(NAME), crate::i18n::tr_dyn(&e).as_ref()),
        }
    }

    /// Neues Tempo: Der laufende Punkt beginnt damit noch einmal, sobald der Regler losgelassen ist.
    fn follow_rate(&mut self, ctx: &egui::Context) {
        let Some(r) = self.reading.as_ref().filter(|r| r.rate != self.beh.speech_rate) else { return };
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let from = r.last.and_then(|l| r.list.iter().position(|(id, _)| *id == l)).unwrap_or(0);
        let (rest, last) = (r.list[from..].to_vec(), r.last);
        self.read_out(Some(rest));
        if let Some(r) = &mut self.reading {
            r.last = last;
        }
    }

    fn read_from(&self) -> (Option<PathBuf>, usize) {
        (self.s.path.clone(), self.s.map.page_index)
    }

    /// In jedem Bild: dem Vorlesen mit der Auswahl folgen. Wer inzwischen etwas anderes auswählt oder
    /// schreibt, wird dabei nicht gestört.
    pub(super) fn follow_speech(&mut self, ctx: &egui::Context) {
        self.follow_rate(ctx);
        let Some(r) = &self.reading else { return };
        let (ticket, last) = (r.ticket, r.last);
        if r.from != self.read_from() {
            // andere Datei oder Seite
            self.reading = None;
            return speech::stop();
        }
        match speech::state(ticket) {
            State::Quiet => {
                self.reading = None;
                self.status.clear();
            }
            State::Failed(e) => {
                self.reading = None;
                self.refuse(Some(NAME), crate::i18n::tr_dyn(&e).as_ref());
            }
            State::Reading(id) if last != Some(id) => {
                // was die Ansicht nicht zeigt, liest sich an dem sichtbaren Punkt, der es enthält
                let followed = last.is_none_or(|l| self.multi.is_empty() && self.seen_at(l).is_none_or(|l| l == self.s.sel));
                let there = self.seen_at(id);
                // ein Vorleseprogramm spräche bei jeder neuen Auswahl dazwischen
                if let Some(id) = there.filter(|_| followed && self.edit.is_none() && !spoken::listening(ctx)) {
                    self.multi.clear();
                    (self.sel_arrow, self.deselected) = (None, None);
                    self.s.sel = id;
                    self.center_on = Some(id);
                }
                if let Some(r) = &mut self.reading {
                    r.last = Some(id);
                }
            }
            State::Reading(_) => {}
        }
    }

    /// Esc beendet das Vorlesen, wenn es gerade nichts anderes schließt.
    pub(super) fn speech_esc(&mut self, ctx: &egui::Context) {
        let free = self.reading.is_some() && self.edit.is_none() && !self.modal_open() && !self.keytips.active() && self.palette.is_none() && self.backstage.is_none() && !egui::Popup::is_any_open(ctx) && ctx.memory(|m| m.focused().is_none());
        if free && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.run("speech.toggle");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::buttons::Probe;
    use super::*;

    /// Es gibt nur einen Vorleser: alles in einem Test. Die Prüfung aller Befehle nebenher kann ihn
    /// unterbrechen, dann noch einmal.
    #[test]
    fn the_selection_follows_the_voice() {
        let mut p = Probe::new(4);
        let all = speech::passages(&p.app.s.map, &[p.app.s.map.root]);
        let mut read = || {
            p.app.s.sel = p.app.s.map.root;
            p.app.run("speech.toggle");
            assert!(p.app.reading.is_some());
            let start = std::time::Instant::now();
            while p.app.reading.is_some() && start.elapsed().as_secs() < 60 {
                p.frames(vec![], 1);
            }
            // ohne Stimme auf dem Rechner der Prüfung sagt ein Hinweis, warum es nicht geht
            p.app.reading.is_none() && (p.app.notice.is_some() || Some(p.app.s.sel) == all.last().map(|a| a.0))
        };
        assert!((0..8).any(|_| read()));

        // Esc und ein zweiter Druck beenden es
        for esc in [true, false] {
            p.app.s.sel = p.app.s.map.root;
            p.app.run("speech.toggle");
            if esc {
                p.frames(vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 1);
            } else {
                p.app.run("speech.toggle");
            }
            assert!(p.app.reading.is_none());
        }
    }
}
