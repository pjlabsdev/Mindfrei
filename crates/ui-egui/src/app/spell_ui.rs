//! Rechtschreibprüfung: rote Unterstreichung beim Schreiben und Fenster „Rechtschreibung“ (F7).

use super::*;
use egui::text::{LayoutJob, TextFormat};
use mindfrei_core::spell;
use std::cell::RefCell;
use std::collections::HashMap;

/// Eine Fundstelle aus `spell::check_map`.
#[derive(Clone)]
struct Finding {
    id: NodeId,
    note: bool,
    at: usize,
    word: String,
    sugg: Vec<String>,
}

/// Zustand des Fensters „Rechtschreibung“.
#[derive(Default)]
pub struct Spell {
    /// Fenster offen mit diesen Fundstellen (leer = keine Fehler)
    found: Option<Vec<Finding>>,
    /// gewählter Vorschlag
    pick: usize,
    /// verwendetes Wörterbuch bzw. Fehlermeldung
    lang: String,
    /// kein Wörterbuch da, also auch nichts geprüft
    unchecked: bool,
}

impl Spell {
    pub fn dialog_open(&self) -> bool {
        self.found.is_some()
    }
}

thread_local! {
    /// geprüfte Wörter je Sprache (für die Unterstreichung in jedem Bild)
    static SEEN: RefCell<HashMap<(String, String), bool>> = RefCell::new(HashMap::new());
}

/// Ist das Wort falsch? `None`, wenn es für die Sprache kein Wörterbuch gibt.
fn is_wrong(lang: &str, ignore: &[String], w: &str) -> Option<bool> {
    let key = (lang.to_string(), w.to_string());
    if let Some(v) = SEEN.with(|s| s.borrow().get(&key).copied()) {
        return Some(v && !ignore.iter().any(|i| i == w));
    }
    let sp = spell::speller(lang)?;
    let v = spell::wrong(&sp.borrow(), ignore, w);
    if ignore.is_empty() {
        SEEN.with(|s| s.borrow_mut().insert(key, v));
    }
    Some(v)
}

/// Falsch geschriebenes Wort an der Byte-Stelle `at` mit höchstens fünf Vorschlägen, wie in Word.
pub(super) fn wrong_word(text: &str, at: usize, lang: &str, ignore: &[String]) -> Option<(std::ops::Range<usize>, String, Vec<String>)> {
    let (start, w) = spell::words(text).into_iter().find(|(s, w)| (*s..=s + w.len()).contains(&at))?;
    if is_wrong(lang, ignore, w) != Some(true) {
        return None;
    }
    let found = spell::speller(lang)?.borrow().suggest(w, 5);
    Some((start..start + w.len(), w.to_string(), found))
}

pub(super) fn forget() {
    SEEN.with(|s| s.borrow_mut().clear());
}

/// Textaufbau für ein Eingabefeld mit roter Linie unter falsch geschriebenen Wörtern.
pub(super) fn underline_job(text: &str, font: FontId, color: Color32, lang: &str, ignore: &[String], wrap: f32) -> LayoutJob {
    mindfrei_core::watch::step("Rechtschreibung", || underlined(text, font, color, lang, ignore, wrap))
}

fn underlined(text: &str, font: FontId, color: Color32, lang: &str, ignore: &[String], wrap: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let plain = TextFormat { font_id: font.clone(), color, ..Default::default() };
    let bad = TextFormat { font_id: font, color, underline: Stroke::new(1.5, Color32::from_rgb(220, 40, 40)), ..Default::default() };
    let mut pos = 0;
    for (at, w) in spell::words(text) {
        if is_wrong(lang, ignore, w) != Some(true) {
            continue;
        }
        if at > pos {
            job.append(&text[pos..at], 0.0, plain.clone());
        }
        job.append(w, 0.0, bad.clone());
        pos = at + w.len();
    }
    if pos < text.len() || text.is_empty() {
        job.append(&text[pos..], 0.0, plain);
    }
    job.wrap.max_width = wrap;
    job
}

impl Mindfrei {
    /// Sprache der Prüfung: Einstellung, sonst die Systemsprache, wenn sie zur Oberfläche passt, sonst die der Oberfläche.
    pub(super) fn spell_lang(&self) -> String {
        if let Some(l) = &self.spell_lang {
            return l.clone();
        }
        let ui = crate::i18n::current().code;
        let env = spell::default_lang();
        if env.to_lowercase().starts_with(ui) {
            env
        } else {
            ui.to_string()
        }
    }

    /// Unterstreichung im Eingabefeld eingeschaltet und Wörterbuch da.
    pub(super) fn spell_live(&self) -> Option<(String, Vec<String>)> {
        if !self.spell_check {
            return None;
        }
        let lang = self.spell_lang();
        spell::speller(&lang)?;
        Some((lang, spell::ignored(&self.s.map)))
    }

    /// Befehle der Oberfläche zur Rechtschreibung; `true`, wenn `id` hierher gehört.
    pub(super) fn run_spell(&mut self, id: &str) -> bool {
        match id {
            "spell.dialog" => self.spell_scan(),
            "spell.toggle" => {
                self.spell_check = !self.spell_check;
                self.status = crate::i18n::tr(if self.spell_check { "Rechtschreibprüfung beim Schreiben an" } else { "Rechtschreibprüfung beim Schreiben aus" }).into();
            }
            "spell.options" => {
                self.commit_edit();
                self.opt_cat = backstage::OptCat::Spelling;
                self.backstage = Some(backstage::Page::Options);
            }
            _ => return false,
        }
        true
    }

    /// Prüft wie Word ab der Stelle, an der man ist, und am Ende weiter von vorn.
    fn spell_scan(&mut self) {
        // was gerade geschrieben wird, gehört dazu
        self.commit_edit();
        let lang = self.spell_lang();
        let Some(sp) = spell::speller(&lang) else {
            self.spell.lang = crate::i18n::trf("Kein Wörterbuch für „{}“ gefunden. Mindfrei nutzt Hunspell-Wörterbücher des Systems oder von LibreOffice.", &[&spell::lang_name(&lang)]);
            self.spell.found = Some(Vec::new());
            self.spell.unchecked = true;
            return;
        };
        let sp = sp.borrow();
        self.spell.unchecked = false;
        self.spell.lang = spell::lang_name(&sp.lang);
        let list = spell::check_map(&self.s.map, &sp, true, 6);
        let mut found: Vec<Finding> = list
            .iter()
            .filter_map(|j| {
                Some(Finding {
                    id: j["id"].as_u64()? as usize,
                    note: j["field"] == "note",
                    at: j["at"].as_u64()? as usize,
                    word: j["word"].as_str()?.to_string(),
                    sugg: j["suggestions"].as_array()?.iter().filter_map(|s| s.as_str().map(String::from)).collect(),
                })
            })
            .collect();
        if !self.no_topic() {
            let rank: HashMap<NodeId, usize> = self.s.map.preorder().into_iter().enumerate().map(|(i, id)| (id, i)).collect();
            let here = rank.get(&self.s.sel).copied().unwrap_or(0);
            let first = found.partition_point(|f| rank.get(&f.id).copied().unwrap_or(0) < here);
            found.rotate_left(first);
        }
        self.spell.found = Some(found);
        self.spell.pick = 0;
        if let Some(f) = self.spell.found.as_ref().and_then(|f| f.first()) {
            let id = f.id;
            self.reveal(id);
            self.pick_topic(id);
            self.deselected = None;
            self.center_on = Some(id);
        }
    }

    /// Fenster „Rechtschreibung“.
    pub(super) fn spell_window(&mut self, ctx: &egui::Context) {
        use super::dialog::{Dialog, Role};
        let tr = crate::i18n::tr;
        let Some(found) = self.spell.found.clone() else { return };
        let cur = found.first().cloned();
        let has = cur.is_some();
        let unchecked = self.spell.unchecked;
        let found_one = || gate(has, if unchecked { "Kein Wörterbuch gefunden" } else { "Keine Rechtschreibfehler gefunden." });
        let can_change = found_one().and(cur.as_ref().is_some_and(|f| !f.sugg.is_empty()), "Für dieses Wort gibt es keinen Vorschlag");
        let mut pick = self.spell.pick;
        // ↑ und ↓ wählen den Vorschlag, ein Doppelklick übernimmt ihn gleich, wie in Word
        if let Some(last) = cur.as_ref().and_then(|f| f.sugg.len().checked_sub(1)) {
            let (up, down) = ctx.input_mut(|i| (i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp), i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown)));
            pick = (pick + down).saturating_sub(up).min(last);
        }
        let mut taken = false;
        let r = Dialog::new(tr("Rechtschreibung"))
            .width(380.0)
            .button_if("Ändern", if has { Role::Default } else { Role::Plain }, can_change)
            .button_if("Ignorieren", Role::Plain, found_one())
            .button_if("Hinzufügen", Role::Plain, found_one())
            // nichts (mehr) zu tun: Dann schließt auch die Eingabetaste
            .button("Schließen", if has { Role::Cancel } else { Role::Default })
            .show(ctx, |ui| {
                // ohne Wörterbuch steht hier schon der ganze Satz, warum
                let from = if unchecked { self.spell.lang.clone() } else { crate::i18n::trf("Wörterbuch: {}", &[&self.spell.lang]) };
                ui.label(egui::RichText::new(from).small().weak());
                ui.add_space(4.0);
                match &cur {
                    // ohne Wörterbuch wurde nichts geprüft
                    None if self.spell.unchecked => {}
                    None => {
                        ui.label(tr("Keine Rechtschreibfehler gefunden."));
                    }
                    Some(f) => {
                        let ctx_text = if f.note { &self.s.map.nodes[f.id].note } else { &self.s.map.nodes[f.id].text };
                        ui.label(crate::i18n::trf("Nicht im Wörterbuch ({} gefunden):", &[&found.len().to_string()]));
                        ui.horizontal_wrapped(|ui| {
                            let start = ctx_text[..f.at.min(ctx_text.len())].char_indices().rev().nth(30).map_or(0, |(i, _)| i);
                            let end_at = (f.at + f.word.len()).min(ctx_text.len());
                            let end = ctx_text[end_at..].char_indices().nth(30).map_or(ctx_text.len(), |(i, _)| end_at + i);
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if ctx_text.is_char_boundary(start) && ctx_text.is_char_boundary(f.at) && ctx_text.is_char_boundary(end_at) && ctx_text.is_char_boundary(end) {
                                ui.label(&ctx_text[start..f.at.min(ctx_text.len())]);
                                ui.label(egui::RichText::new(&f.word).strong().color(ui.visuals().error_fg_color).underline());
                                ui.label(&ctx_text[end_at..end]);
                            } else {
                                ui.label(egui::RichText::new(&f.word).strong());
                            }
                        });
                        ui.add_space(6.0);
                        ui.label(tr("Vorschläge:"));
                        if f.sugg.is_empty() {
                            ui.label(egui::RichText::new(tr("keine Vorschläge")).weak());
                        }
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.set_min_width(340.0);
                            for (i, s) in f.sugg.iter().enumerate() {
                                let r = ui.selectable_label(pick == i, s);
                                if r.clicked() {
                                    pick = i;
                                }
                                taken |= r.double_clicked();
                            }
                        });
                    }
                }
            });
        self.spell.pick = pick;
        if r.cancel || r.is("Schließen") {
            self.spell.found = None;
            return;
        }
        let Some(f) = cur else { return };
        if r.is("Ändern") || taken {
            if let Some(with) = f.sugg.get(pick).or(f.sugg.first()).cloned() {
                self.exec("spell.replace", json!({"id": f.id, "field": if f.note { "note" } else { "text" }, "at": f.at, "word": f.word, "with": with}));
            }
            self.spell_scan();
        } else if r.is("Ignorieren") {
            self.exec("spell.ignore", json!({"word": f.word}));
            self.spell_scan();
        } else if r.is("Hinzufügen") {
            self.exec("spell.learn", json!({"word": f.word}));
            forget();
            self.spell_scan();
        }
    }
}

#[cfg(test)]
mod tests;
