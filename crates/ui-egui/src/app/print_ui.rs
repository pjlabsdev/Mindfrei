//! Drucken auf der Seite Datei › Drucken: Drucker, Kopien und beidseitiger Druck. Suchen und
//! Senden laufen im Hintergrund (`crate::printer`), die Oberfläche bleibt bedienbar.

use super::*;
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
    /// Auftrag unterwegs; das Ergebnis nennt den Drucker
    sending: Option<Shared<Result<String, String>>>,
}

impl PrintUi {
    pub fn new(printer: Option<String>, sides: Sides, paper: Option<&str>, fit: Fit) -> Self {
        let paper = paper.and_then(|id| crate::page::PAPERS.iter().find(|p| p.id == id)).map(|p| p.id);
        PrintUi { printer, sides, copies: 1, paper, fit, list: Vec::new(), listed: None, error: None, search: None, queued: false, sending: None }
    }

    /// Der Drucker, an den es geht: der gewählte, sonst der erste (Standarddrucker).
    fn current(&self) -> Option<&Printer> {
        self.list.iter().find(|p| Some(&p.name) == self.printer.as_ref()).or_else(|| self.list.first())
    }

    /// Eine Arbeit im Hintergrund; das Ergebnis steht im nächsten Bild bereit.
    fn spawn<T: Send + 'static>(ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Shared<T> {
        let slot: Shared<T> = Default::default();
        let (to, ctx) = (slot.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = work();
            if let Ok(mut s) = to.lock() {
                *s = Some(r);
            }
            ctx.request_repaint();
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
            self.status = match r {
                Ok(name) => format!("An „{name}“ gesendet"),
                Err(e) => format!("Drucken fehlgeschlagen: {}", tr_dyn(&e)),
            };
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
        while (self.printing.sending.is_some() || self.printing.queued) && start.elapsed() < limit {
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
    fn print_now(&mut self, copies: u16) {
        let Some(to) = self.printing.current().cloned() else {
            self.status = "Kein Drucker gefunden".into();
            return;
        };
        if self.printing.sending.is_some() {
            return;
        }
        let pdf = match self.print_pdf() {
            Ok(p) => p,
            Err(e) => {
                self.status = format!("Drucken fehlgeschlagen: {}", tr_dyn(&e));
                return;
            }
        };
        let job = Job {
            printer: to.name,
            title: self.s.map.nodes[self.s.map.root].text.clone(),
            copies,
            sides: self.printing.sides,
            paper: self.printing.paper.map(str::to_string),
            fit: self.printing.fit,
        };
        self.status = "Druckauftrag wird gesendet …".into();
        let ctx = self.ctx.clone().unwrap_or_default();
        self.printing.sending = Some(PrintUi::spawn(&ctx, move || printer::submit(&pdf, &job).map(|()| to.label)));
    }

    /// Oberster Teil der Druckseite: Knopf „Drucken“ und die Wahl des Druckers; `true` = gesendet.
    pub(super) fn printer_block(&mut self, ui: &mut egui::Ui, k: &ribbon::Tok) -> bool {
        self.find_printers(ui.ctx());
        let busy = self.printing.sending.is_some();
        let searching = self.printing.search.is_some();
        let to = self.printing.current().map(|p| p.label.clone());
        let hint = match &to {
            _ if busy => tr("Druckauftrag wird gesendet …").to_string(),
            Some(l) => trf("Sendet an „{}“", &[l]),
            None if searching => tr("Suche nach Druckern …").to_string(),
            None => tr("Kein Drucker gefunden").to_string(),
        };
        let mut sent = false;
        ui.add_enabled_ui(to.is_some() && !busy, |ui| {
            if backstage::tile_row_text(ui, k, Icon::Print, tr("Drucken"), &hint).clicked() {
                // die Zahl der Kopien gilt nur für diesen Auftrag
                let copies = std::mem::replace(&mut self.printing.copies, 1);
                self.print_now(copies);
                sent = true;
            }
        });
        if let Some(e) = &self.printing.error {
            ui.colored_label(ui.visuals().error_fg_color, tr_dyn(e));
        }
        if to.is_none() {
            return sent;
        }
        ui.add_space(8.0);
        let p = &mut self.printing;
        egui::Grid::new("pj_printer").num_columns(2).spacing(vec2(12.0, 10.0)).show(ui, |ui| {
            ui.label(tr("Drucker"));
            let now = p.current().map(|p| p.name.clone());
            let label = |x: &Printer| if x.default { trf("{} (Standard)", &[&x.label]) } else { x.label.clone() };
            let shown = p.current().map(label).unwrap_or_default();
            syslook::combo("pj_printer_name").width(270.0).selected_text(shown).truncate().show_ui(ui, |ui| {
                for x in &p.list {
                    if ui.selectable_label(now.as_ref() == Some(&x.name), label(x)).clicked() {
                        p.printer = Some(x.name.clone());
                    }
                }
            });
            ui.end_row();
            ui.label(tr("Kopien"));
            ui.add(syslook::number_field(&mut p.copies).range(1..=MAX_COPIES));
            ui.end_row();
            ui.label(tr("Beidseitig drucken"));
            syslook::combo("pj_printer_sides").width(270.0).selected_text(tr(p.sides.name())).show_ui(ui, |ui| {
                for (s, name) in Sides::ALL {
                    ui.selectable_value(&mut p.sides, s, tr(name));
                }
            });
            ui.end_row();
            ui.label(tr("Papier im Drucker"));
            let same = tr("Wie die Seiten");
            let name = |id: Option<&str>| id.and_then(|id| crate::page::PAPERS.iter().find(|p| p.id == id)).map_or(same, |p| tr(p.label));
            syslook::combo("pj_printer_paper").width(270.0).selected_text(name(p.paper)).show_ui(ui, |ui| {
                ui.selectable_value(&mut p.paper, None, same);
                for x in crate::page::PAPERS {
                    ui.selectable_value(&mut p.paper, Some(x.id), tr(x.label));
                }
            });
            ui.end_row();
            ui.label(tr("Seitengröße"));
            syslook::combo("pj_printer_fit").width(270.0).selected_text(tr(p.fit.name())).show_ui(ui, |ui| {
                for (f, name) in Fit::ALL {
                    ui.selectable_value(&mut p.fit, f, tr(name));
                }
            });
            ui.end_row();
        });
        sent
    }
}

#[cfg(test)]
impl PrintUi {
    /// Zwei Drucker ohne echte Suche.
    pub(super) fn sample() -> Self {
        let p = |name: &str, default| Printer { name: name.into(), label: name.into(), default };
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
        assert!(a.printing.sending.is_none() && a.status == "Kein Drucker gefunden");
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
        assert!(texts.iter().any(|t| t == "Sendet an „Alpha“"), "{texts:?}");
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
        assert!(!a.printing.queued && a.printing.search.is_none() && a.status == "Kein Drucker gefunden", "{}", a.status);
        assert_eq!(a.printing.error.as_deref(), Some("Das Drucksystem antwortet nicht."));
    }
}
