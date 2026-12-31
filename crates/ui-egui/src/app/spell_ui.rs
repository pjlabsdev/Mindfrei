//! Rechtschreibprüfung: rote Unterstreichung beim Schreiben und Fenster „Rechtschreibung“ (F7).

use super::*;
use egui::text::{LayoutJob, TextFormat};
use mindfrei_core::spell;
use std::cell::RefCell;
use std::collections::HashMap;

/// Wo ein Wort steht: im Punkt, in seiner Notiz, in einer Zelle seiner Tabelle oder in einer Beschriftung.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Place {
    Text,
    Note,
    Cell(usize, usize),
    Callout,
    Summary,
    /// Beschriftung einer Beziehung, mit ihrer Nummer
    Arrow(usize),
}

/// Eine Fundstelle aus `spell::check_map`.
#[derive(Clone)]
struct Finding {
    /// Seite der Datei, ab 0
    page: usize,
    id: NodeId,
    place: Place,
    at: usize,
    /// das wievielte Vorkommen dieses Wortes im Text, ab 0
    nth: usize,
    word: String,
    sugg: Vec<String>,
}

/// Zustand des Fensters „Rechtschreibung“.
#[derive(Default)]
pub struct Spell {
    /// Fenster offen mit diesen Fundstellen (leer = keine Fehler)
    found: Option<Vec<Finding>>,
    /// was für das Wort eingesetzt wird: ein Vorschlag oder selbst getippt
    with: String,
    /// das Feld dafür ist noch neu und bekommt die Schreibmarke
    fresh: bool,
    /// einmal ignorierte Stellen (Seite und Punkt, Ort, Vorkommen, Wort), bis das Fenster zugeht
    skipped: Vec<((usize, NodeId), Place, usize, String)>,
    /// selbst getippte Wörter: Sie werden bis zum Schließen nicht gleich wieder beanstandet
    typed: Vec<String>,
    /// verwendetes Wörterbuch bzw. Fehlermeldung
    lang: String,
    /// kein Wörterbuch da, also auch nichts geprüft
    unchecked: bool,
}

impl Spell {
    pub fn dialog_open(&self) -> bool {
        self.found.is_some()
    }

    fn skips(&self, f: &Finding) -> bool {
        self.typed.contains(&f.word) || self.skipped.iter().any(|(at, place, nth, w)| (*at, *place, *nth) == ((f.page, f.id), f.place, f.nth) && *w == f.word)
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
pub(super) fn underline_format(text: &str, plain: TextFormat, lang: &str, ignore: &[String], wrap: f32) -> LayoutJob {
    mindfrei_core::watch::step("Rechtschreibung", || underlined(text, plain, lang, ignore, wrap))
}

fn underlined(text: &str, plain: TextFormat, lang: &str, ignore: &[String], wrap: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let bad = TextFormat { underline: Stroke::new(1.5, Color32::from_rgb(220, 40, 40)), ..plain.clone() };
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
            "spell.dialog" => {
                self.spell = Spell::default();
                self.spell_scan();
            }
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
        let list = spell::check_pages(&self.s.map, &sp, true, 6, self.every_page);
        let mut seen: HashMap<(usize, NodeId, Place, String), usize> = HashMap::new();
        let mut found: Vec<Finding> = list
            .iter()
            .filter_map(|j| {
                let n = |key: &str| j[key].as_u64().map(|n| n as usize);
                let place = match j["field"].as_str()? {
                    "cell" => Place::Cell(n("row")?, n("col")?),
                    "note" => Place::Note,
                    "callout" => Place::Callout,
                    "summary" => Place::Summary,
                    "arrow" => Place::Arrow(n("index")?),
                    _ => Place::Text,
                };
                let (page, id, word) = (n("page")?, n("id")?, j["word"].as_str()?.to_string());
                let next = seen.entry((page, id, place, word.clone())).or_default();
                *next += 1;
                Some(Finding {
                    page,
                    id,
                    place,
                    at: j["at"].as_u64()? as usize,
                    nth: *next - 1,
                    word,
                    sugg: j["suggestions"].as_array()?.iter().filter_map(|s| s.as_str().map(String::from)).collect(),
                })
            })
            .filter(|f| !self.spell.skips(f))
            .collect();
        let page = self.s.map.page_index;
        if self.no_topic() {
            let first = found.partition_point(|f| f.page < page);
            found.rotate_left(first);
        } else {
            let rank: HashMap<NodeId, usize> = self.s.map.preorder().into_iter().enumerate().map(|(i, id)| (id, i)).collect();
            let here = rank.get(&self.s.sel).copied().unwrap_or(0);
            let first = found.partition_point(|f| f.page < page || (f.page == page && rank.get(&f.id).copied().unwrap_or(0) < here));
            found.rotate_left(first);
        }
        // ohne Vorschlag steht das Wort selbst da und lässt sich verbessern
        self.spell.with = found.first().map(|f| f.sugg.first().unwrap_or(&f.word).clone()).unwrap_or_default();
        self.spell.fresh = true;
        self.spell.found = Some(found);
        if let Some(f) = self.spell.found.as_ref().and_then(|f| f.first()) {
            let (page, id) = (f.page, f.id);
            self.go_to_page(page, id);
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
        let mut with = std::mem::take(&mut self.spell.with);
        // ↑ und ↓ wählen den Vorschlag, ein Doppelklick übernimmt ihn gleich, wie in Word
        if let Some(f) = cur.as_ref().filter(|f| !f.sugg.is_empty()) {
            let (up, down) = ctx.input_mut(|i| (i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp), i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown)));
            if up + down > 0 {
                let to = match f.sugg.iter().position(|s| *s == with) {
                    Some(i) => (i + down).saturating_sub(up),
                    None => 0,
                };
                with = f.sugg[to.min(f.sugg.len() - 1)].clone();
            }
        }
        let fresh = std::mem::take(&mut self.spell.fresh);
        let (mut act, mut rescan) = (None, false);
        let better = cur.as_ref().is_some_and(|f| !with.trim().is_empty() && with.trim() != f.word);
        let can_change = || found_one().and(better, "Tippen Sie zuerst, wie das Wort richtig heißt");
        let mut d = Dialog::new(tr("Rechtschreibung")).width(480.0);
        if has {
            d = d.button_if("Ändern", Role::Default, can_change()).button_if("Alle ändern", Role::Plain, can_change());
        }
        let r = d
            // nichts (mehr) zu tun: Dann bleibt nur diese, und auch die Eingabetaste schließt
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
                        let map = self.s.map.page(f.page).unwrap_or(&self.s.map);
                        let ctx_text = map.nodes.get(f.id).map_or("", |n| match f.place {
                            Place::Text => n.text.as_str(),
                            Place::Note => n.note.as_str(),
                            Place::Cell(r, c) => n.table.as_ref().and_then(|t| t.get(r)?.get(c)).map_or("", String::as_str),
                            Place::Callout => n.callout.as_deref().unwrap_or_default(),
                            Place::Summary => n.summary.as_deref().unwrap_or_default(),
                            Place::Arrow(i) => map.arrows.get(i).map_or("", |a| a.label.as_str()),
                        });
                        let side = |ui: &mut egui::Ui, act: &mut Option<Act>, list: &[(&'static str, Act)]| {
                            ui.vertical(|ui| {
                                for (label, a) in list {
                                    if ui.add(egui::Button::new(tr(label)).min_size(vec2(SIDE, 26.0))).clicked() {
                                        *act = Some(*a);
                                    }
                                }
                            });
                        };
                        ui.label(crate::i18n::trf("Nicht im Wörterbuch ({} gefunden):", &[&found.len().to_string()]));
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(LEFT);
                                sentence(ui, ctx_text, f);
                                ui.add_space(6.0);
                                ui.label(tr("Ändern in:"));
                                let field = ui.add(egui::TextEdit::singleline(&mut with).desired_width(LEFT));
                                if fresh {
                                    super::dialog::focus_all(ui.ctx(), &field);
                                }
                                ui.add_space(6.0);
                                ui.label(tr("Vorschläge:"));
                                if f.sugg.is_empty() {
                                    ui.label(egui::RichText::new(tr("keine Vorschläge")).weak());
                                    return;
                                }
                                egui::Frame::group(ui.style()).show(ui, |ui| {
                                    ui.set_width(LEFT - 14.0);
                                    for s in &f.sugg {
                                        let r = ui.selectable_label(with == *s, s);
                                        if r.clicked() {
                                            with = s.clone();
                                        }
                                        if r.double_clicked() {
                                            act = Some(Act::Change);
                                        }
                                    }
                                });
                            });
                            ui.add_space(8.0);
                            side(ui, &mut act, &[("Einmal ignorieren", Act::Skip), ("Alle ignorieren", Act::Ignore), ("Hinzufügen", Act::Learn)]);
                        });
                    }
                }
                if !unchecked {
                    rescan = self.every_page_box(ui);
                }
            });
        let act = match () {
            _ if r.is("Ändern") => Some(Act::Change),
            _ if r.is("Alle ändern") => Some(Act::ChangeAll),
            _ => act,
        };
        self.spell.with = with;
        if r.cancel || r.is("Schließen") {
            self.spell = Spell::default();
            return;
        }
        if let (Some(f), Some(act)) = (cur, act) {
            self.spell_act(&f, act);
        } else if rescan {
            self.spell_scan();
        }
    }

    /// Führt eine Schaltfläche des Fensters aus und sucht die nächste Stelle.
    fn spell_act(&mut self, f: &Finding, act: Act) {
        // geändert wird auf der Seite, auf der das Wort steht
        if act == Act::Change && !self.go_to_page(f.page, f.id) {
            return self.spell_scan();
        }
        let with = self.spell.with.trim().to_string();
        let done = match act {
            Act::Change => {
                let mut p = json!({"id": f.id, "at": f.at, "word": f.word, "with": with});
                match f.place {
                    Place::Text => {}
                    Place::Note => p["field"] = json!("note"),
                    Place::Cell(r, c) => (p["field"], p["row"], p["col"]) = (json!("cell"), json!(r), json!(c)),
                    Place::Callout => p["field"] = json!("callout"),
                    Place::Summary => p["field"] = json!("summary"),
                    Place::Arrow(i) => (p["field"], p["index"]) = (json!("arrow"), json!(i)),
                }
                self.exec("spell.replace", p).is_some()
            }
            Act::ChangeAll => {
                let out = self.exec("spell.replaceAll", json!({"word": f.word, "with": with, "allPages": self.every_page}));
                let count = |key: &str| out.as_ref().and_then(|o| o[key].as_u64()).unwrap_or(0) as usize;
                if count("locked") > 0 {
                    self.left_out("Alle ändern", count("locked"), count("locked") + count("topics"), gates::LOCKED);
                }
                out.is_some()
            }
            Act::Skip => {
                self.spell.skipped.push(((f.page, f.id), f.place, f.nth, f.word.clone()));
                false
            }
            Act::Ignore => {
                self.exec("spell.ignore", json!({"word": f.word}));
                false
            }
            Act::Learn => {
                self.exec("spell.learn", json!({"word": f.word}));
                forget();
                false
            }
        };
        if done {
            // die übrigen Vorkommen rücken auf
            for s in &mut self.spell.skipped {
                if (s.0, s.1, &s.3) == ((f.page, f.id), f.place, &f.word) && s.2 > f.nth {
                    s.2 -= 1;
                }
            }
            if !f.sugg.contains(&with) {
                self.spell.typed.extend(spell::words(&with).into_iter().map(|(_, w)| w.to_string()));
            }
        }
        self.spell_scan();
    }
}

/// Breite links (Satz, Feld, Vorschläge) und der Schaltflächen rechts daneben
const LEFT: f32 = 320.0;
const SIDE: f32 = 130.0;

/// Was im Fenster mit dem gefundenen Wort geschieht.
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Change,
    ChangeAll,
    Skip,
    Ignore,
    Learn,
}

/// Die Fundstelle mit etwas Text davor und dahinter, das Wort hervorgehoben. Hat sich der Text
/// inzwischen geändert (andere Person, MCP), steht nur das Wort da.
fn sentence(ui: &mut egui::Ui, text: &str, f: &Finding) {
    let (before, after) = text.get(..f.at).zip(text.get(f.at + f.word.len()..)).unwrap_or_default();
    let start = before.char_indices().rev().nth(30).map_or(0, |(i, _)| i);
    let end = after.char_indices().nth(30).map_or(after.len(), |(i, _)| i);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(&before[start..]);
        ui.label(egui::RichText::new(&f.word).strong().color(ui.visuals().error_fg_color).underline());
        ui.label(&after[..end]);
    });
}

#[cfg(test)]
mod tests;
