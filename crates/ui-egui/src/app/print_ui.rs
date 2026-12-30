//! Drucken auf der Seite Datei › Drucken: Drucker, Kopien und beidseitiger Druck. Suchen und
//! Senden laufen im Hintergrund (`crate::printer`), die Oberfläche bleibt bedienbar.

use super::*;
use crate::devlog::{self, Kind, Level};
use crate::i18n::{tr, tr_dyn, trf};
use crate::printer::{self, Fit, Job, Printer, Sides, MAX_COPIES};
use std::sync::{Arc, Mutex};
use icons::Icon;

/// Länger als so viele Sekunden gilt die Liste der Drucker nicht: danach sucht die Seite neu.
const LIST_AGE: f64 = 60.0;

type Shared<T> = Arc<Mutex<Option<T>>>;

/// Wahl und Zustand des Druckens.
pub struct PrintUi {
    /// gewählter Drucker (Name im System); `None` = Standarddrucker
    pub printer: Option<String>,
    pub sides: Sides,
    copies: u16,
    collate: bool,
    grey: bool,
    /// statt an einen Drucker als PDF, wie „Microsoft Print to PDF“ in der Druckerliste von Word
    pdf: Option<PdfTo>,
    /// Papier im Drucker (Kennung aus `page::PAPERS`); `None` = wie die Seiten
    pub paper: Option<&'static str>,
    pub fit: Fit,
    list: Vec<Printer>,
    /// Zeitpunkt der letzten Suche
    listed: Option<f64>,
    error: Option<String>,
    search: Option<Shared<Result<Vec<Printer>, String>>>,
    /// Schnelldruck, sobald die Drucker gefunden sind
    queued: bool,
    /// Seite gerade geöffnet: „Drucken“ bekommt den Fokus, sobald Drucker da sind (Strg+P, Enter)
    pub focus: bool,
    /// Auftrag unterwegs; das Ergebnis nennt den Drucker
    sending: Option<Shared<Result<String, String>>>,
}

/// Ziele der Druckerliste, die ein PDF ergeben.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PdfTo {
    Save,
    Open,
}

impl PdfTo {
    const ALL: [(PdfTo, &'static str); 2] = [(PdfTo::Save, "Als PDF speichern …"), (PdfTo::Open, "Im PDF-Programm öffnen …")];
}

impl PrintUi {
    /// Fehler, der auf der Seite Drucken steht
    pub(super) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn new(printer: Option<String>, sides: Sides, paper: Option<&str>, fit: Fit) -> Self {
        let paper = paper.and_then(|id| crate::page::PAPERS.iter().find(|p| p.id == id)).map(|p| p.id);
        PrintUi { printer, sides, copies: 1, collate: true, grey: false, pdf: None, paper, fit, list: Vec::new(), listed: None, error: None, search: None, queued: false, focus: false, sending: None }
    }

    /// Übernimmt die Druckeinstellungen eines anderen Fensters.
    pub(super) fn choose(&mut self, printer: Option<String>, sides: Sides, paper: Option<&str>, fit: Fit) {
        let new = Self::new(printer, sides, paper, fit);
        (self.printer, self.sides, self.paper, self.fit) = (new.printer, new.sides, new.paper, new.fit);
    }

    /// Ist noch ein Auftrag unterwegs?
    pub(super) fn busy(&self) -> bool {
        self.sending.is_some() || self.queued
    }

    /// Der Drucker, an den es geht: der gewählte, sonst der erste (Standarddrucker).
    fn current(&self) -> Option<&Printer> {
        self.list.iter().find(|p| Some(&p.name) == self.printer.as_ref()).or_else(|| self.list.first())
    }

    /// Eine Arbeit im Hintergrund; das Ergebnis steht im nächsten Bild bereit.
    fn spawn<T: Send + 'static>(ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Shared<T> {
        let slot: Shared<T> = Default::default();
        let (to, wake) = (slot.clone(), windows::waker(ctx));
        std::thread::spawn(move || {
            let r = work();
            if let Ok(mut s) = to.lock() {
                *s = Some(r);
            }
            wake();
        });
        slot
    }

    fn poll<T>(slot: &mut Option<Shared<T>>) -> Option<T> {
        let r = slot.as_ref()?.lock().ok()?.take()?;
        *slot = None;
        Some(r)
    }
}

impl Mindfrei {
    /// Ergebnisse aus dem Hintergrund übernehmen (jedes Bild, auch wenn die Druckseite zu ist).
    pub(super) fn print_tick(&mut self) {
        if let Some(r) = PrintUi::poll(&mut self.printing.sending) {
            match r {
                Ok(name) => self.status = format!("An „{name}“ gesendet"),
                Err(e) => self.failed(&format!("Drucken fehlgeschlagen: {}", tr_dyn(&e))),
            }
        }
        if let Some(r) = PrintUi::poll(&mut self.printing.search) {
            (self.printing.list, self.printing.error) = match r {
                Ok(l) => (l, None),
                Err(e) => (Vec::new(), Some(e)),
            };
            if std::mem::take(&mut self.printing.queued) {
                self.print_now(1);
            }
        }
    }

    /// Beim Beenden: Wer gleich nach „Drucken“ schließt, bekommt seinen Ausdruck trotzdem.
    pub(super) fn finish_printing(&mut self, limit: std::time::Duration) {
        let start = std::time::Instant::now();
        while self.printing.busy() && start.elapsed() < limit {
            std::thread::sleep(std::time::Duration::from_millis(20));
            self.print_tick();
        }
    }

    fn find_printers(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        // Tests fragen nie nach echten Druckern
        if cfg!(test) || self.printing.search.is_some() || self.printing.listed.is_some_and(|t| now - t < LIST_AGE) {
            return;
        }
        self.printing.listed = Some(now);
        self.printing.search = Some(PrintUi::spawn(ctx, printer::printers));
    }

    /// Schnelldruck: sendet ein Exemplar ohne Rückfrage an den gewählten Drucker und sucht ihn
    /// vorher, wenn nötig.
    pub(super) fn quick_print(&mut self) {
        let ctx = self.ctx.clone().unwrap_or_default();
        self.find_printers(&ctx);
        if self.printing.search.is_some() {
            self.printing.queued = true;
            self.status = "Suche nach Druckern …".into();
        } else {
            self.print_now(1);
        }
    }

    /// Die Auswahl an den gewählten Drucker senden.
    /// `false`: nichts gesendet, ein Hinweis sagt, warum.
    fn print_now(&mut self, copies: u16) -> bool {
        let Some(to) = self.printing.current().cloned() else {
            self.refuse(Some("Drucken"), "Kein Drucker gefunden");
            return false;
        };
        if self.printing.sending.is_some() {
            self.refuse(Some("Drucken"), "Der letzte Druckauftrag wird noch gesendet");
            return false;
        }
        let pdf = match self.print_pdf() {
            Ok(p) => p,
            Err(e) => {
                self.failed(&format!("Drucken fehlgeschlagen: {}", tr_dyn(&e)));
                return false;
            }
        };
        let job = Job {
            printer: to.name,
            // wie in Word steht der Dateiname in der Warteschlange
            title: self.doc_name(),
            copies,
            sides: self.printing.sides,
            collate: self.printing.collate,
            grey: self.printing.grey,
            paper: self.printing.paper.map(str::to_string),
            fit: self.printing.fit,
        };
        self.status = "Druckauftrag wird gesendet …".into();
        let ctx = self.ctx.clone().unwrap_or_default();
        self.printing.sending = Some(PrintUi::spawn(&ctx, move || printer::submit(&pdf, &job).map(|()| to.label)));
        true
    }

    /// Oberster Teil der Druckseite wie in Word: Knopf „Drucken“ mit Kopien, Drucker und
    /// Einstellungen des Auftrags; `true` = gesendet.
    pub(super) fn printer_block(&mut self, ui: &mut egui::Ui, k: &ribbon::Tok) -> bool {
        self.find_printers(ui.ctx());
        let busy = self.printing.sending.is_some();
        let searching = self.printing.search.is_some();
        // ohne Drucker bleibt der Weg über ein PDF
        let pdf = self.printing.pdf.or_else(|| (self.printing.list.is_empty() && !searching).then_some(PdfTo::Save));
        let to = self.printing.current().filter(|_| pdf.is_none()).cloned();
        let mut sent = false;
        ui.horizontal(|ui| {
            let ready = gate(!busy, "Der vorige Druckauftrag wird noch gesendet").and(to.is_some() || pdf.is_some(), "Die Drucker werden noch gesucht");
            let open = ready.open();
            ui.gated(ready, "Drucken", |ui| {
                let button = backstage::square_button(ui, k, Icon::Print, "Drucken", false);
                if self.printing.focus && open {
                    self.printing.focus = false;
                    if ui.memory(|m| m.focused().is_none()) {
                        button.request_focus();
                    }
                }
                if button.clicked() {
                    match pdf {
                        Some(PdfTo::Save) => self.export("pdf"),
                        Some(PdfTo::Open) => {
                            sent = self.print();
                        }
                        None => {
                            // die Zahl der Kopien gilt nur für diesen Auftrag
                            sent = self.print_now(self.printing.copies);
                            if sent {
                                self.printing.copies = 1;
                            }
                        }
                    }
                }
            });
            ui.add_space(12.0);
            ui.gated(gate(to.is_some(), "Kopien gibt es nur auf einem Drucker, nicht als PDF"), "Kopien", |ui| {
                ui.label(tr("Kopien"));
                syslook::spin(ui, &mut self.printing.copies, 1..=MAX_COPIES, 1.0, 64.0, |d| d);
            });
        });
        ui.add_space(16.0);
        backstage::section(ui, k, "Drucker");
        let p = &mut self.printing;
        let label = |x: &Printer| if x.default { trf("{} (Standard)", &[&x.label]) } else { x.label.clone() };
        let shown = match (pdf, &to) {
            (Some(t), _) => tr(PdfTo::ALL.iter().find(|a| a.0 == t).map_or("", |a| a.1)).to_string(),
            (None, Some(x)) => label(x),
            (None, None) => tr("Suche nach Druckern …").to_string(),
        };
        syslook::combo("pj_printer_name").width(300.0).selected_text(shown).truncate().show_ui(ui, |ui| {
            for x in &p.list {
                if ui.selectable_label(to.as_ref().is_some_and(|t| t.name == x.name), label(x)).clicked() {
                    (p.printer, p.pdf) = (Some(x.name.clone()), None);
                }
            }
            if !p.list.is_empty() {
                ui.separator();
            }
            for (t, name) in PdfTo::ALL {
                if ui.selectable_label(pdf == Some(t), tr(name)).clicked() {
                    p.pdf = Some(t);
                }
            }
        });
        ui.add_space(2.0);
        let state = match &to {
            _ if busy => tr("Druckauftrag wird gesendet …"),
            Some(x) => match x.ready {
                Some(true) => tr("Bereit"),
                Some(false) => tr("Angehalten"),
                None => "",
            },
            None if p.list.is_empty() && !searching => tr("Kein Drucker gefunden"),
            None => "",
        };
        if !state.is_empty() {
            ui.label(egui::RichText::new(state).size(12.0).color(k.dim));
        }
        if let Some(e) = &p.error {
            ui.colored_label(ui.visuals().error_fg_color, tr_dyn(e));
        }
        let Some(to) = to else { return sent };
        if ui.link(tr("Druckereigenschaften")).tip(tr("Einstellungen des Druckers im System öffnen")).clicked() {
            match if cfg!(test) { Ok(()) } else { printer::properties(&to.name) } {
                Ok(()) => devlog::add(Level::Info, Kind::Effect, tr("Einstellungen des Druckers im System geöffnet")),
                Err(e) => self.failed(&e),
            }
        }
        ui.add_space(14.0);
        backstage::section(ui, k, "Druckauftrag");
        self.job_settings(ui);
        sent
    }

    /// Beidseitig, Sortieren, Farbe und Papier; jede Wahl sagt für sich, was sie tut.
    fn job_settings(&mut self, ui: &mut egui::Ui) {
        let p = &mut self.printing;
        egui::Grid::new("pj_printer").num_columns(2).spacing(vec2(12.0, 10.0)).show(ui, |ui| {
            ui.label(tr("Beidseitig drucken"));
            syslook::combo("pj_printer_sides").width(230.0).selected_text(tr(p.sides.name())).show_ui(ui, |ui| {
                for (s, name) in Sides::ALL {
                    ui.selectable_value(&mut p.sides, s, tr(name));
                }
            });
            ui.end_row();
            ui.label(tr("Reihenfolge"));
            let order = |c: bool| tr(if c { "Sortiert (1,2,3  1,2,3)" } else { "Getrennt (1,1  2,2  3,3)" });
            ui.gated(gate(p.copies > 1, "Die Reihenfolge zählt erst ab zwei Kopien"), "Reihenfolge", |ui| {
                syslook::combo("pj_printer_collate").width(230.0).selected_text(order(p.collate)).show_ui(ui, |ui| {
                    for c in [true, false] {
                        ui.selectable_value(&mut p.collate, c, order(c));
                    }
                });
            });
            ui.end_row();
            ui.label(tr("Farbe"));
            let color = |g: bool| tr(if g { "Schwarzweißdruck" } else { "Farbdruck" });
            syslook::combo("pj_printer_color").width(230.0).selected_text(color(p.grey)).show_ui(ui, |ui| {
                for g in [false, true] {
                    ui.selectable_value(&mut p.grey, g, color(g));
                }
            });
            ui.end_row();
            ui.label(tr("Papier im Drucker"));
            let same = tr("Wie die Seiten");
            let name = |id: Option<&str>| id.and_then(|id| crate::page::PAPERS.iter().find(|p| p.id == id)).map_or(same, |p| tr(p.label));
            syslook::combo("pj_printer_paper").width(230.0).selected_text(name(p.paper)).show_ui(ui, |ui| {
                ui.selectable_value(&mut p.paper, None, same);
                for x in crate::page::PAPERS {
                    ui.selectable_value(&mut p.paper, Some(x.id), tr(x.label));
                }
            });
            ui.end_row();
            ui.label(tr("Seitengröße"));
            syslook::combo("pj_printer_fit").width(230.0).selected_text(tr(p.fit.name())).show_ui(ui, |ui| {
                for (f, name) in Fit::ALL {
                    ui.selectable_value(&mut p.fit, f, tr(name));
                }
            });
            ui.end_row();
        });
    }
}

#[cfg(test)]
impl PrintUi {
    /// Zwei Drucker ohne echte Suche.
    pub(super) fn sample() -> Self {
        let p = |name: &str, default| Printer { name: name.into(), label: name.into(), default, ready: Some(true) };
        PrintUi { list: vec![p("Alpha", true), p("Beta", false)], ..PrintUi::new(None, Sides::One, None, Fit::Shrink) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chosen_printer_else_the_default() {
        let mut p = PrintUi::sample();
        assert_eq!(p.current().unwrap().name, "Alpha");
        p.printer = Some("Beta".into());
        assert_eq!(p.current().unwrap().name, "Beta");
        // abgesteckt oder umbenannt: der Standarddrucker, und zwar sichtbar im Feld
        p.printer = Some("Weg".into());
        assert_eq!(p.current().unwrap().name, "Alpha");
        p.list.clear();
        assert!(p.current().is_none());
    }

    #[test]
    fn without_a_printer_nothing_is_sent() {
        let mut a = headless::app(Map::new("Plan"));
        a.run("file.quickPrint");
        assert!(a.printing.sending.is_none() && a.status == "Drucken: Kein Drucker gefunden", "{}", a.status);
        assert!(a.notice.is_some());
    }

    /// Geht der Druck nicht, bleiben die Druckseite und die Zahl der Kopien stehen.
    #[test]
    fn a_failed_print_keeps_the_page_and_the_copies() {
        let mut p = surfaces::start(|_| {});
        p.app.backstage = Some(backstage::Page::Print);
        p.app.printing = PrintUi { copies: 3, ..PrintUi::sample() };
        p.app.export_choice.sheets = output::SheetChoice::Own;
        p.app.export_choice.sheet_list = "99".into();
        p.frames(vec![], 4);
        let at = p.frames(vec![], 1).1.iter().rev().find(|(r, t)| t == "Drucken" && r.left() > 196.0 && r.top() > 90.0).unwrap().0.center();
        p.click(at);
        p.frames(vec![], 2);
        assert!(p.app.printing.sending.is_none() && p.app.notice.is_some(), "{}", p.app.status);
        assert_eq!((p.app.backstage, p.app.printing.copies), (Some(backstage::Page::Print), 3));
    }

    /// Die Suche endet, während die Druckseite offen ist: Der Drucker steht im nächsten Bild da.
    #[test]
    fn search_result_reaches_the_open_print_page() {
        let mut a = headless::app(Map::new("Plan"));
        a.backstage = Some(backstage::Page::Print);
        a.printing.search = Some(Arc::new(Mutex::new(Some(Ok(PrintUi::sample().list)))));
        let ctx = a.ctx.clone().unwrap_or_default();
        let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 860.0))), ..Default::default() }, |root| a.frame_ui(root));
        out.textures_delta.clear();
        let mut texts = Vec::new();
        for s in &out.shapes {
            i18n_check::texts_of(&s.shape, &mut texts);
        }
        assert!(a.printing.search.is_none());
        assert!(texts.iter().any(|t| t == "Alpha (Standard)"), "{texts:?}");
    }

    /// Beim Beenden wartet die App auf den Auftrag, aber nicht ewig.
    #[test]
    fn closing_waits_for_the_print_job() {
        let ms = std::time::Duration::from_millis;
        let mut a = headless::app(Map::new("Plan"));
        a.finish_printing(ms(60_000));
        a.printing.sending = Some(PrintUi::spawn(&egui::Context::default(), move || {
            std::thread::sleep(ms(80));
            Ok("Alpha".into())
        }));
        a.finish_printing(ms(60_000));
        assert!(a.printing.sending.is_none() && a.status == "An „Alpha“ gesendet", "{}", a.status);
        a.printing.sending = Some(Default::default());
        a.finish_printing(ms(40));
        assert!(a.printing.sending.is_some());
    }

    /// Schnelldruck wartet auf die Suche und sendet dann genau einmal.
    #[test]
    fn quick_print_waits_for_the_search() {
        let mut a = headless::app(Map::new("Plan"));
        a.printing.search = Some(Arc::new(Mutex::new(None)));
        a.run("file.quickPrint");
        a.print_tick();
        assert!(a.printing.queued && a.printing.sending.is_none());
        a.printing.search = Some(Arc::new(Mutex::new(Some(Err("Das Drucksystem antwortet nicht.".into())))));
        a.print_tick();
        assert!(!a.printing.queued && a.printing.search.is_none() && a.status == "Drucken: Kein Drucker gefunden", "{}", a.status);
        assert_eq!(a.printing.error.as_deref(), Some("Das Drucksystem antwortet nicht."));
    }
}
