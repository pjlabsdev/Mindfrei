//! Synonyme: Untermenü beim Rechtsklick auf ein Wort und Fenster „Synonyme“ (Umschalt+F7 wie in
//! Word). Fehlt ein Wortschatz für die Sprache, lässt sich einer herunterladen.

use super::*;
use crate::i18n::{tr, trf};
use mindfrei_core::spell::{self, synonyms};
use mindfrei_core::spell::synonyms::Synonym;
use egui::Ui;
use std::ops::Range;

#[cfg(not(target_arch = "wasm32"))]
mod source;

pub(super) const NAME: &str = "Synonyme";
pub(super) const ID: &str = "review.synonyms";
/// So viele stehen im Rechtsklickmenü, wie in Word
const IN_MENU: usize = 8;

/// Wort unter dem Zeiger und seine Synonyme; `None`, wenn es keinen Wortschatz gibt.
#[derive(Clone)]
pub(super) struct Near {
    range: Range<usize>,
    pub(super) word: String,
    list: Option<Vec<Synonym>>,
}

struct Window {
    id: NodeId,
    word: String,
    /// Wort und Sprache, für die `found` gilt
    looked: Option<(String, String)>,
    found: Result<Vec<Vec<Synonym>>, String>,
    pick: Option<String>,
}

#[derive(Default)]
pub(super) struct Synonyms {
    window: Option<Window>,
    #[cfg(not(target_arch = "wasm32"))]
    loading: Option<std::sync::mpsc::Receiver<Result<&'static str, String>>>,
}

impl Synonyms {
    pub(super) fn dialog_open(&self) -> bool {
        self.window.is_some()
    }

    /// Das Wort steht auf einer anderen Seite.
    pub(super) fn forget(&mut self) {
        self.window = None;
    }

    fn loading(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.loading.is_some();
        #[cfg(target_arch = "wasm32")]
        false
    }
}

/// Wort an der Byte-Stelle `at` des Textes.
fn word_at(text: &str, at: usize) -> Option<(usize, &str)> {
    spell::words(text).into_iter().find(|(s, w)| (*s..=s + w.len()).contains(&at))
}

/// Flache Liste für das Menü: reihum die ersten jeder Bedeutung.
fn mixed(found: &[Vec<Synonym>], max: usize) -> Vec<Synonym> {
    let mut out: Vec<Synonym> = Vec::new();
    for i in 0..max {
        for m in found {
            if let Some(s) = m.get(i).filter(|s| out.len() < max && !out.iter().any(|o| o.word == s.word)) {
                out.push(s.clone());
            }
        }
    }
    out
}

fn label(s: &Synonym) -> String {
    if s.note.is_empty() { s.word.clone() } else { format!("{} ({})", s.word, s.note) }
}

impl Mindfrei {
    pub(super) fn near_word(&self, text: &str, at: usize) -> Option<Near> {
        let (start, word) = word_at(text, at)?;
        let found = synonyms::find(&self.spell_lang(), word).ok();
        Some(Near { range: start..start + word.len(), word: word.to_string(), list: found.map(|f| mixed(&f, IN_MENU)) })
    }

    /// Untermenü „Synonyme“; liefert die Ersetzung.
    pub(super) fn synonym_menu(&mut self, ui: &mut Ui, near: &Near) -> Option<(Range<usize>, String)> {
        let mut out = None;
        syslook::icon_sub(ui, Some(icons::Icon::Synonyms), NAME, |ui| match &near.list {
            None => self.offer_download(ui),
            Some(list) => {
                if list.is_empty() {
                    ui.weak(tr("Keine Synonyme gefunden"));
                }
                for s in list {
                    if ui.button(label(s)).clicked() {
                        out = Some((near.range.clone(), s.word.clone()));
                    }
                }
                ui.separator();
                if ui.button(tr("Alle anzeigen …")).clicked() {
                    self.synonyms_for(Some(near.word.clone()));
                }
            }
        });
        out
    }

    /// Fenster öffnen, für `word` oder das erste Wort des ausgewählten Punkts.
    pub(super) fn synonyms_for(&mut self, word: Option<String>) {
        let caret = self.ctx.as_ref().and_then(|c| {
            let field = c.memory(|m| m.focused())?;
            let at = egui::text_edit::TextEditState::load(c, field)?.cursor.char_range()?.primary.index;
            let text = self.edit.as_ref().map(|e| &e.text).or(self.board.edit.as_ref().map(|e| &e.1))?;
            let byte = text.char_indices().nth(at.into()).map_or(text.len(), |(i, _)| i);
            word_at(text, byte).map(|w| w.1.to_string())
        });
        self.commit_edit();
        self.finish_card(true);
        let id = self.s.sel;
        let word = word.or(caret).or_else(|| (!self.no_topic()).then(|| spell::words(&self.s.map.nodes[id].text).first().map(|w| w.1.to_string())).flatten());
        self.synonyms.window = Some(Window { id, word: word.unwrap_or_default(), looked: None, found: Ok(vec![]), pick: None });
    }

    pub(super) fn synonyms_window(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        self.follow_download();
        let Some(mut w) = self.synonyms.window.take() else { return };
        let now = (w.word.trim().to_string(), self.spell_lang());
        if w.looked.as_ref() != Some(&now) {
            w.found = synonyms::find(&now.1, &now.0);
            w.pick = w.found.as_ref().ok().and_then(|f| f.first()?.first()).map(|s| s.word.clone());
            w.looked = Some(now);
        }
        let spot = self.s.map.nodes.get(w.id).filter(|n| n.alive).and_then(|n| spell::words(&n.text).into_iter().find(|x| x.1 == w.word.trim()).map(|x| x.0));
        let can = gate(w.pick.is_some(), "Zuerst ein Synonym auswählen").and(spot.is_some(), "Das Wort steht nicht im ausgewählten Punkt");
        let r = Dialog::new(tr(NAME)).id("synonyme").width(360.0).button_if("Ersetzen", Role::Default, can).button("Schließen", Role::Cancel).show(ctx, |ui| {
            syslook::field_row(ui, |ui| {
                let wide = dialog::label_width(ui, &["Wort"]);
                syslook::field_label(ui, wide, tr("Wort"));
                ui.add(egui::TextEdit::singleline(&mut w.word).desired_width(f32::INFINITY).char_limit(100));
            });
            ui.add_space(6.0);
            match &w.found {
                Err(_) => self.offer_download(ui),
                Ok(found) if found.is_empty() => dialog::hint(ui, tr("Keine Synonyme gefunden")),
                Ok(found) => {
                    egui::ScrollArea::vertical().max_height(280.0).auto_shrink([false, false]).follow(ui, |ui| {
                        for (i, meaning) in found.iter().enumerate() {
                            if i > 0 {
                                ui.separator();
                            }
                            ui.push_id(i, |ui| {
                                for s in meaning {
                                    if ui.selectable_label(w.pick.as_deref() == Some(&s.word), label(s)).clicked() {
                                        w.pick = Some(s.word.clone());
                                    }
                                }
                            });
                        }
                    });
                }
            }
        });
        if r.is("Ersetzen") {
            if let Some((at, with)) = spot.zip(w.pick.clone()) {
                self.exec("spell.replace", json!({"id": w.id, "field": "text", "at": at, "word": w.word.trim(), "with": with}));
            }
        } else if !r.cancel {
            self.synonyms.window = Some(w);
        }
    }

    /// Kein Wortschatz da: sagen, woher er kommt, und ihn auf Wunsch laden.
    fn offer_download(&mut self, ui: &mut Ui) {
        let lang = self.spell_lang();
        ui.set_max_width(320.0);
        ui.label(trf("Für {} liegt kein Wortschatz auf diesem Rechner.", &[&spell::lang_name(&lang)]));
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(s) = source::for_lang(&lang) {
            if self.synonyms.loading() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr("Wird geladen …"));
                });
            } else if ui.button(trf("Herunterladen ({} MB)", &[&s.megabytes()])).tip(tr("Freier Wortschatz aus dem LibreOffice-Projekt. Danach sucht Mindfrei nur auf diesem Rechner.")).clicked() {
                self.start_download(s);
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn start_download(&mut self, s: &'static source::Source) {
        let (to, loading) = std::sync::mpsc::channel();
        self.synonyms.loading = Some(loading);
        let ctx = self.ctx.clone();
        // Tests laden nichts aus dem Netz
        if cfg!(test) {
            return;
        }
        std::thread::spawn(move || {
            let _ = to.send(s.fetch().map(|()| s.lang));
            if let Some(c) = ctx {
                c.request_repaint();
            }
        });
    }

    fn follow_download(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(Ok(r)) = self.synonyms.loading.as_ref().map(|l| l.try_recv()) else { return };
            self.synonyms.loading = None;
            match r {
                Ok(lang) => {
                    self.status = trf("Synonyme für {} sind da", &[&spell::lang_name(lang)]);
                    if let Some(w) = &mut self.synonyms.window {
                        w.looked = None;
                    }
                }
                Err(e) => self.refuse(Some(NAME), &crate::i18n::tr_dyn(&e)),
            }
        }
    }
}

#[cfg(test)]
impl Mindfrei {
    /// Fenster mit Treffern, ohne dass ein Wortschatz da ist.
    pub(super) fn synonyms_sample(&mut self) {
        let s = |word: &str, note: &str| Synonym { word: word.into(), note: note.into() };
        self.exec("node.edit", json!({"id": self.s.sel, "newText": "Das Haus steht"}));
        self.synonyms_for(Some("Haus".into()));
        let lang = self.spell_lang();
        if let Some(w) = &mut self.synonyms.window {
            w.looked = Some(("Haus".into(), lang));
            w.found = Ok(vec![vec![s("Heim", ""), s("Eigenheim", ""), s("Bude", "umgangssprachlich")], vec![s("Dynastie", ""), s("Familie", "Oberbegriff")]]);
            w.pick = Some("Heim".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(word: &str, note: &str) -> Synonym {
        Synonym { word: word.into(), note: note.into() }
    }

    #[test]
    fn the_menu_mixes_the_meanings() {
        let found = [vec![s("Heim", ""), s("Bude", "ugs.")], vec![s("Familie", ""), s("Heim", "")]];
        assert_eq!(mixed(&found, 3).iter().map(label).collect::<Vec<_>>(), ["Heim", "Familie", "Bude (ugs.)"]);
        assert_eq!(word_at("Ein Haus am See", 6), Some((4, "Haus")));
        assert_eq!(word_at("", 0), None);
    }

    #[test]
    fn the_window_replaces_the_word() {
        let mut p = surfaces::start(|_| {});
        let id = p.app.s.map.nodes[p.app.s.map.root].children[0];
        p.app.exec("node.edit", json!({"id": id, "newText": "Das Haus steht"}));
        p.app.s.sel = id;
        p.app.spell_lang = Some("qq".into());
        p.app.synonyms_for(Some("Haus".into()));
        p.frames(vec![], 3);
        assert!(p.app.synonyms.dialog_open());
        // wie nach einer Suche mit Treffern
        let w = p.app.synonyms.window.as_mut().unwrap();
        (w.found, w.pick) = (Ok(vec![vec![s("Heim", "")]]), Some("Heim".into()));
        p.frames(vec![], 2);
        p.press("Ersetzen");
        assert_eq!(p.app.s.map.nodes[id].text, "Das Heim steht");
        assert!(!p.app.synonyms.dialog_open());
    }
}
