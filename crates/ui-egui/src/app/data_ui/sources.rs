//! Bereich „Quellen“: Liste mit Suche, Verweise am ausgewählten Punkt, Eingabe einer Quelle und
//! Übernahme aus Zotero.

use super::dialogs::{show_error, Dlg};
use super::*;
use crate::app::dialog::{self, Dialog, Role};
use crate::app::review_ui::{card, list_row, more, MAX_ROWS};
use crate::app::ribbon::Tok;
use crate::app::syslook::{self, pane_button, pane_menu, pane_title, SysUi as _};
use egui::{RichText, TextEdit, Ui};
use mindfrei_core::sources::{self as core, Library, Source, KINDS};
use std::sync::{Arc, Mutex};

pub(super) struct SourceDlg {
    /// Schlüssel der geänderten Quelle; ohne ist sie neu
    key: Option<String>,
    src: Source,
    /// eine Person je Zeile
    authors: String,
    editors: String,
    error: Option<String>,
}

type Found = Arc<Mutex<Option<Result<Vec<Source>, String>>>>;

/// Suche in Zotero, das auf diesem Rechner läuft.
#[derive(Default)]
pub(super) struct Zotero {
    query: String,
    /// schon einmal gefragt; das Fenster zeigt zuerst alles
    started: bool,
    asked: Option<Found>,
    list: Vec<(Source, bool)>,
    error: Option<String>,
}

/// Felder je Art: Beschriftung und wohin; Titel, Verfasser und Jahr hat jede.
fn fields(kind: &str) -> &'static [(&'static str, &'static str)] {
    match kind {
        "book" => &[("Verlag:", "publisher"), ("Ort:", "place"), ("Auflage:", "edition"), ("DOI:", "doi"), ("Adresse:", "url")],
        "chapter" => &[("Buch:", "container"), ("Herausgeber:", "editors"), ("Seiten:", "pages"), ("Verlag:", "publisher"), ("Ort:", "place"), ("DOI:", "doi")],
        "article" => &[("Zeitschrift:", "container"), ("Band:", "volume"), ("Heft:", "issue"), ("Seiten:", "pages"), ("DOI:", "doi"), ("Adresse:", "url")],
        "web" => &[("Website:", "container"), ("Adresse:", "url"), ("Abgerufen am:", "accessed")],
        "conference" => &[("Tagungsband:", "container"), ("Seiten:", "pages"), ("Verlag:", "publisher"), ("Ort:", "place"), ("DOI:", "doi")],
        _ => &[("Einrichtung:", "publisher"), ("Ort:", "place"), ("DOI:", "doi"), ("Adresse:", "url"), ("Abgerufen am:", "accessed")],
    }
}

fn field<'a>(s: &'a mut Source, key: &str) -> &'a mut String {
    match key {
        "publisher" => &mut s.publisher,
        "place" => &mut s.place,
        "edition" => &mut s.edition,
        "container" => &mut s.container,
        "volume" => &mut s.volume,
        "issue" => &mut s.issue,
        "pages" => &mut s.pages,
        "doi" => &mut s.doi,
        "accessed" => &mut s.accessed,
        _ => &mut s.url,
    }
}

fn who(s: &Source) -> String {
    let names: Vec<&str> = s.authors.iter().map(|a| a.split(',').next().unwrap_or(a).trim()).collect();
    let year = if s.year.is_empty() { String::new() } else { format!(" ({})", s.year) };
    match names.len() {
        0 => s.year.clone(),
        1..=2 => format!("{}{year}", names.join(", ")),
        _ => format!("{} u. a.{year}", names[0]),
    }
}

fn fits(s: &Source, q: &str) -> bool {
    let all = format!("{} {} {} {}", s.title, s.authors.join(" "), s.year, s.container).to_lowercase();
    q.to_lowercase().split_whitespace().all(|w| all.contains(w))
}

/// „3 Quellen übernommen, 2 waren schon da“
fn imported(v: &serde_json::Value) -> String {
    let n = |k: &str| v[k].as_u64().unwrap_or(0) as usize;
    let added = crate::i18n::trn(n("added"), "1 Quelle übernommen", "{} Quellen übernommen");
    match n("known") {
        0 => added,
        known => format!("{added}, {}", crate::i18n::trn(known, "1 war schon da", "{} waren schon da")),
    }
}

impl Mindfrei {
    pub(super) fn open_source(&mut self, key: Option<String>) {
        self.commit_edit();
        let src = key.as_deref().and_then(|k| Library::of(&self.s.map).get(k).cloned()).unwrap_or_else(|| Source { kind: "book".into(), ..Default::default() });
        self.data.dlg = Some(Dlg::Source(Box::new(SourceDlg { key, authors: src.authors.join("\n"), editors: src.editors.join("\n"), src, error: None })));
    }

    pub(super) fn open_zotero(&mut self) {
        self.commit_edit();
        self.data.dlg = Some(Dlg::Zotero(Zotero::default()));
    }

    /// Quellen aus einer Datei von Zotero, Citavi, Mendeley oder einer Bibliothek.
    pub(super) fn import_sources(&mut self) {
        self.commit_edit();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(f) = native::FileDlg::new().add_filter(tr("Literaturangaben"), &core::FORMATS).pick_file() {
            if let Some(v) = self.exec("source.import", json!({"path": f})) {
                self.status = imported(&v);
            }
        }
    }

    pub(super) fn sources_pane(&mut self, ui: &mut Ui, k: &Tok, query: &mut String) -> bool {
        let lib = Library::of(&self.s.map);
        let n = lib.list.len();
        let closed = pane_title(ui, "Quellen", (n > 0).then_some(n), "Quellen schließen", |_, _| {});
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if pane_button(ui, None, tr("Neue Quelle")).clicked() {
                self.open_source(None);
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let b = pane_menu(ui, tr("Übernehmen"));
                syslook::popup(&b).show(|ui| {
                    if ui.button(tr("Aus Zotero …")).clicked() {
                        self.open_zotero();
                        ui.close();
                    }
                    if ui.button(tr("Aus einer Datei …")).tip(tr("BibTeX, RIS oder CSL-JSON, wie Zotero, Citavi und Mendeley sie speichern")).clicked() {
                        self.import_sources();
                        ui.close();
                    }
                });
            }
        });
        ui.add_space(6.0);
        if n == 0 {
            ui.label(RichText::new(tr("Hier stehen Bücher, Artikel und Webseiten, auf die sich Punkte beziehen. Ein Klick hängt die Quelle an den ausgewählten Punkt.")).color(k.dim));
            return closed;
        }
        ui.add(TextEdit::singleline(query).hint_text(tr("Quelle suchen")).desired_width(f32::INFINITY));
        ui.add_space(4.0);
        let topic = !self.no_topic();
        let mine: Vec<String> = if topic { core::cites(&self.s.map, self.s.sel).into_iter().map(|c| c.key).collect() } else { Vec::new() };
        ui.label(RichText::new(tr("Ein Klick hängt die Quelle an den ausgewählten Punkt oder nimmt sie wieder weg.")).size(12.0).color(k.dim));
        ui.add_space(4.0);
        let hits: Vec<&Source> = lib.list.iter().filter(|s| fits(s, query)).collect();
        if hits.is_empty() {
            ui.label(RichText::new(tr("Keine Quelle passt zur Suche.")).color(k.dim));
        }
        let (mut cite, mut edit, mut remove, mut at) = (None, None, None, None);
        egui::ScrollArea::vertical().auto_shrink([false, false]).follow(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for s in hits.iter().take(MAX_ROWS) {
                let on = mine.contains(&s.key);
                let r = card(ui, k, on, list_row(k, on.then(|| (tr("Zitiert"), k.accent)), &s.title, &who(s)));
                crate::app::key_menu::show(&r, false, |ui| {
                    if ui.button(tr("Bearbeiten …")).clicked() {
                        edit = Some(s.key.clone());
                        ui.close();
                    }
                    if ui.button(tr("Löschen")).clicked() {
                        remove = Some(s.key.clone());
                        ui.close();
                    }
                });
                if r.double_clicked() {
                    edit = Some(s.key.clone());
                } else if r.clicked() {
                    cite = Some(s.key.clone());
                }
                if on {
                    let c = core::cites(&self.s.map, self.s.sel).into_iter().find(|c| c.key == s.key).unwrap_or_default();
                    let mut t = c.at;
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label(tr("Stelle:"));
                        if condition::settled_field(ui, egui::Id::unique(("pj_cite_at", self.s.sel, &s.key)), &mut t, tr("etwa S. 12")) {
                            at = Some((s.key.clone(), t));
                        }
                    });
                }
            }
            more(ui, k, hits.len());
        });
        if let Some(key) = edit {
            self.open_source(Some(key));
        } else if let Some(key) = remove {
            self.commit_edit();
            self.exec("source.remove", json!({"key": key}));
        } else if let Some((key, at)) = at {
            self.exec("node.cite", json!({"id": self.s.sel, "key": key, "at": at}));
        } else if let Some(key) = cite {
            self.commit_edit();
            if !topic {
                self.refuse(Some("Quelle zitieren"), self.why_no_topic());
            } else if mine.contains(&key) {
                let rest: Vec<&String> = mine.iter().filter(|m| **m != key).collect();
                self.exec("node.cite", json!({"id": self.s.sel, "keys": rest}));
            } else {
                self.exec("node.cite", json!({"id": self.s.sel, "key": key}));
            }
        }
        closed
    }

    /// Zitierweise der ganzen Datei.
    pub(in crate::app) fn cite_style_menu(&mut self, ui: &mut Ui, k: &Tok) {
        use crate::app::sheet_ui::office::{menu_row, Lead};
        ui.set_width(230.0);
        let now = Library::of(&self.s.map).style;
        for (style, id, name) in core::STYLES {
            if menu_row(ui, k, Lead::None, tr(name), "", style == now, true).clicked() {
                self.commit_edit();
                self.exec("source.style", json!({"style": id}));
            }
        }
    }

    pub(super) fn source_window(&mut self, ctx: &egui::Context, mut d: Box<SourceDlg>) -> Option<Dlg> {
        let title = tr(if d.key.is_some() { "Quelle bearbeiten" } else { "Neue Quelle" });
        let ready = gate(!d.src.title.trim().is_empty(), "Zuerst einen Titel eingeben");
        let r = Dialog::new(title).id("quelle").width(480.0).no_enter().button_if("OK", Role::Default, ready).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            let list = fields(&d.src.kind);
            let mut keys = vec!["Art:", "Titel:", "Verfasser:", "Jahr:"];
            keys.extend(list.iter().map(|f| f.0));
            let w = dialog::label_width(ui, &keys);
            syslook::field_row(ui, |ui| {
                syslook::field_label(ui, w, tr("Art:"));
                let shown = KINDS.iter().find(|x| x.0 == d.src.kind).map_or("", |x| tr(x.1));
                syslook::combo("kind").width(230.0).selected_text(shown).show_ui(ui, |ui| {
                    for (id, name) in KINDS {
                        ui.selectable_value(&mut d.src.kind, id.to_string(), tr(name));
                    }
                });
            });
            let line = |ui: &mut Ui, label: &'static str, t: &mut String, rows: usize, hint: &str| {
                syslook::field_row(ui, |ui| {
                    syslook::field_label(ui, w, tr(label));
                    let e = if rows > 1 { TextEdit::multiline(t).desired_rows(rows) } else { TextEdit::singleline(t) };
                    ui.add(e.hint_text(hint).desired_width(ui.available_width() - 8.0).char_limit(4000))
                })
                .inner
            };
            let f = line(ui, "Titel:", &mut d.src.title, 1, "");
            dialog::first_field(ui, &f);
            line(ui, "Verfasser:", &mut d.authors, 2, tr("Nachname, Vorname (eine Zeile je Person)"));
            line(ui, "Jahr:", &mut d.src.year, 1, "");
            for (label, key) in list {
                let t = if *key == "editors" { &mut d.editors } else { field(&mut d.src, key) };
                line(ui, label, t, 1, if *key == "accessed" { tr("JJJJ-MM-TT") } else { "" });
            }
            show_error(ui, &d.error);
        });
        if r.is("OK") {
            let people = |t: &str| t.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect::<Vec<_>>();
            let src = Source { authors: people(&d.authors), editors: people(&d.editors), ..d.src.clone() };
            let done = match &d.key {
                Some(k) => self.s.execute("source.set", json!({"key": k, "source": src})),
                None => self.s.execute("source.add", json!(src)),
            };
            match done {
                Ok(_) => {
                    if self.data.pane.is_none() {
                        self.run("view.sources");
                    }
                    return None;
                }
                Err(e) => d.error = Some(e),
            }
        }
        (!r.cancel).then_some(Dlg::Source(d))
    }

    pub(super) fn zotero_window(&mut self, ctx: &egui::Context, mut z: Zotero) -> Option<Dlg> {
        if !z.started {
            z.started = true;
            ask(&mut z, ctx);
        }
        let got = z.asked.as_ref().and_then(|f| f.lock().ok().and_then(|mut f| f.take()));
        if let Some(got) = got {
            z.asked = None;
            match got {
                Ok(l) => z.list = l.into_iter().map(|s| (s, false)).collect(),
                Err(e) => z.error = Some(e),
            }
        }
        let some = z.list.iter().any(|s| s.1);
        let r = Dialog::new(tr("Aus Zotero übernehmen")).id("zotero").width(520.0).no_enter().button_if("Übernehmen", Role::Default, gate(some, "Zuerst Quellen ankreuzen")).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let f = ui.add(TextEdit::singleline(&mut z.query).hint_text(tr("Titel, Name oder Jahr")).desired_width(360.0));
                dialog::first_field(ui, &f);
                let enter = f.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button_if(gate(z.asked.is_none(), "Die Suche läuft noch"), tr("Suchen")).clicked() || (enter && z.asked.is_none()) {
                    ask(&mut z, ui.ctx());
                }
            });
            ui.add_space(6.0);
            if z.asked.is_some() {
                ui.horizontal(|ui| {
                    syslook::spinner(ui, 16.0);
                    ui.label(tr("Zotero wird gefragt …"));
                });
            } else if z.error.is_some() {
                show_error(ui, &z.error);
            } else if z.list.is_empty() {
                ui.label(tr("Zotero hat dazu nichts gefunden."));
            }
            egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).follow(ui, |ui| {
                for (s, on) in &mut z.list {
                    ui.sys_checkbox(on, &s.title);
                    ui.horizontal(|ui| {
                        ui.add_space(22.0);
                        ui.add(egui::Label::new(RichText::new(who(s)).size(12.0).weak()).truncate());
                    });
                }
            });
        });
        if r.is("Übernehmen") {
            // ein Einlesen ist ein einziger Schritt, auch bei vielen Quellen
            let list: Vec<&Source> = z.list.iter().filter(|s| s.1).map(|s| &s.0).collect();
            if let Some(v) = self.exec("source.import", json!({"sources": list})) {
                self.status = imported(&v);
            }
            return None;
        }
        (!r.cancel).then_some(Dlg::Zotero(z))
    }
}

/// Fragt Zotero im Hintergrund; das Fenster bleibt bedienbar.
fn ask(z: &mut Zotero, ctx: &egui::Context) {
    let slot: Found = Default::default();
    z.asked = Some(slot.clone());
    z.error = None;
    z.list.clear();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (q, wake) = (z.query.trim().to_string(), windows::waker(ctx));
        std::thread::spawn(move || {
            let r = core::zotero_search(&q, 100);
            if let Ok(mut s) = slot.lock() {
                *s = Some(r);
            }
            wake();
        });
    }
    #[cfg(target_arch = "wasm32")]
    let _ = ctx;
}
