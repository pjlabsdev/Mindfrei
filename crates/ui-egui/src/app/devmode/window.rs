//! Fenster „Protokoll“: die laufenden Zeilen, Filter, Suche und Markierungen.

use super::*;
use crate::app::dialog::{Dialog, Role};
use crate::devlog::Entry;
use std::sync::Arc;

/// Welche Zeilen das Fenster zeigt.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Filter {
    #[default]
    All,
    Actions,
    Problems,
}

impl Filter {
    const ALL: [(Filter, &'static str); 3] = [(Filter::All, "Alle Einträge"), (Filter::Actions, "Bedienung und Wirkung"), (Filter::Problems, "Nur Fehler und nicht Ausgelöstes")];

    fn takes(self, e: &Entry) -> bool {
        match self {
            Filter::All => true,
            Filter::Actions => e.level <= Level::Info && e.kind != Kind::System,
            Filter::Problems => e.level <= Level::Warn || e.kind == Kind::Mark,
        }
    }
}

#[derive(Default)]
pub(in crate::app) struct LogWindow {
    pub(in crate::app) open: bool,
    filter: Filter,
    search: String,
    mark: String,
    /// gelesene Zeilen, die zu Filter und Suche passen
    shown: Vec<Arc<Entry>>,
    /// bis zu dieser Nummer gelesen, mit diesem Filter und dieser Suche
    read: u64,
    asked: (Filter, String),
    rect: Option<(egui::LayerId, Rect)>,
    /// der letzte Klick ging in dieses Fenster: Ein Menü, das jetzt offen ist, gehört dazu
    inside: bool,
}

impl LogWindow {
    /// Liegt das Protokoll an dieser Stelle?
    pub(super) fn covers(&self, ctx: &egui::Context, at: Pos2) -> bool {
        self.open && self.rect.is_some_and(|(l, r)| r.contains(at) && dialog::layer_at(ctx, at) == Some(l))
    }

    /// Die Ebene des offenen Fensters.
    pub(super) fn layer(&self) -> Option<egui::LayerId> {
        self.rect.filter(|_| self.open).map(|r| r.0)
    }

    /// Gehört ein Klick an dieser Stelle zum Protokoll selbst?
    pub(super) fn holds(&mut self, ctx: &egui::Context, at: Pos2) -> bool {
        let menu = self.inside && dialog::layer_at(ctx, at).is_some_and(|l| l.order != egui::Order::Background && state::window_title(ctx, l).is_none());
        self.inside = self.covers(ctx, at) || (self.open && menu);
        self.inside
    }

    /// Ein neues Protokoll zählt wieder von vorn.
    pub(super) fn restart(&mut self) {
        self.shown.clear();
        self.read = 0;
    }

    fn update(&mut self) {
        let ask = (self.filter, self.search.trim().to_lowercase());
        if self.asked != ask {
            self.asked = ask;
            self.restart();
        }
        if devlog::last_seq() == self.read {
            return;
        }
        let (filter, find) = &self.asked;
        for e in devlog::entries(self.read) {
            self.read = e.seq;
            if filter.takes(&e) && matches(&e, find) {
                self.shown.push(e);
            }
        }
        let extra = self.shown.len().saturating_sub(5000);
        self.shown.drain(..extra);
    }
}

/// `#12` sucht genau diese Handlung, alles andere im Text der Zeile.
fn matches(e: &Entry, find: &str) -> bool {
    match find.strip_prefix('#').and_then(|n| n.parse::<u64>().ok()) {
        Some(n) => e.action == Some(n),
        None => find.is_empty() || e.line().to_lowercase().contains(find),
    }
}

/// Eine Zeile in Spalten: Uhrzeit, Nummer, Art, Text. Ein Klick sucht ihre Handlung.
fn row(ui: &mut egui::Ui, k: &ribbon::Tok, e: &Entry, height: f32) -> bool {
    let font = FontId::monospace(12.0);
    let text = ui.painter().layout_no_wrap(e.text.clone(), font.clone(), color(ui, e));
    let columns = [0.0, 92.0, 138.0, 258.0];
    let width = (columns[3] + text.size().x + 8.0).max(ui.available_width());
    let sense = if e.action.is_some() { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(width, height), sense);
    if e.action.is_some() && resp.hovered() {
        ui.painter().rect_filled(r, 3.0, k.hover);
    }
    let p = ui.painter();
    let at = |x: f32| pos2(r.left() + x, r.center().y);
    p.text(at(columns[0]), Align2::LEFT_CENTER, e.clock(), font.clone(), k.dim);
    if let Some(n) = e.action {
        p.text(at(columns[1]), Align2::LEFT_CENTER, format!("#{n}"), font.clone(), k.dim);
    }
    p.text(at(columns[2]), Align2::LEFT_CENTER, tr(e.kind.name()), font, color(ui, e));
    p.galley(at(columns[3]) - vec2(0.0, text.size().y / 2.0), text, k.text);
    e.action.is_some() && resp.tip(tr("Klicken zeigt nur, was zu dieser Handlung gehört")).clicked()
}

fn color(ui: &egui::Ui, e: &Entry) -> Color32 {
    let v = ui.visuals();
    match (e.level, e.kind) {
        (Level::Error, _) => v.error_fg_color,
        (Level::Warn, _) => v.warn_fg_color,
        (_, Kind::Click | Kind::Drag | Kind::Key | Kind::Mark) => v.hyperlink_color,
        (Level::Debug, _) => v.weak_text_color(),
        _ => v.text_color(),
    }
}

impl Mindfrei {
    pub(in crate::app) fn log_window(&mut self, ctx: &egui::Context) {
        if !self.dev.win.open {
            self.dev.win.rect = None;
            return;
        }
        let mut win = std::mem::take(&mut self.dev.win);
        win.update();
        let (mut run, mut folder, mut mail) = (None, None, false);
        let size = ctx.content_rect().size();
        let width = (size.x - 80.0).clamp(300.0, 780.0);
        let r = Dialog::new(tr("Protokoll")).id("devlog").modeless().no_enter().width(width).button("Kopieren", Role::Aside).button("Schließen", Role::Cancel).show(ctx, |ui| {
            let k = ribbon::Tok::of(self.theme());
            ui.horizontal_wrapped(|ui| {
                syslook::combo("pj_log_filter").width(230.0).selected_text(tr(Filter::ALL.iter().find(|f| f.0 == win.filter).map_or("", |f| f.1))).show_ui(ui, |ui| {
                    for (f, name) in Filter::ALL {
                        ui.selectable_value(&mut win.filter, f, tr(name));
                    }
                }).response.accessible_name(tr("Anzeigen"));
                ui.add(egui::TextEdit::singleline(&mut win.search).hint_text(tr("Im Protokoll suchen")).desired_width(190.0));
                #[cfg(not(target_arch = "wasm32"))]
                if let Some(p) = devlog::path() {
                    if ui.button(tr("Logdatei öffnen")).clicked() {
                        run = Some(p.clone());
                    }
                    if ui.button(tr("Ordner öffnen")).clicked() {
                        folder = Some(p);
                    }
                    mail = ui.button(tr("Per E-Mail senden")).tip(trf("Packt alle Protokolle in eine Zip-Datei und öffnet damit eine fertige E-Mail an {}", &[&mail::TO])).clicked();
                }
            });
            ui.add_space(4.0);
            let height = 18.0;
            let h = (size.y - 330.0).clamp(90.0, 380.0);
            egui::Frame::new().fill(k.card).stroke(Stroke::new(1.0, k.border)).corner_radius(4).inner_margin(6).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::both().id_salt("pj_log").max_height(h).min_scrolled_height(h).auto_shrink(false).stick_to_bottom(true).show_rows(ui, height, win.shown.len(), |ui, rows| {
                    focus_shown::reveal(ui, |ui| {
                        for e in win.shown.get(rows).unwrap_or_default() {
                            if row(ui, &k, e, height) {
                                win.search = e.action.map_or(String::new(), |n| format!("#{n}"));
                            }
                        }
                    });
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let field = ui.add(egui::TextEdit::singleline(&mut win.mark).hint_text(tr("Was ist gerade passiert?")).desired_width(300.0));
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if ui.button(tr("Markierung setzen")).clicked() || enter {
                    devlog::add(Level::Warn, Kind::Mark, if win.mark.trim().is_empty() { "—".to_string() } else { std::mem::take(&mut win.mark) });
                }
            });
            if let Some(e) = devlog::trouble() {
                ui.colored_label(ui.visuals().error_fg_color, trf("Die Logdatei lässt sich nicht schreiben: {}", &[&e]));
            }
            win.rect = Some((ui.layer_id(), ui.max_rect().expand2(vec2(24.0, 70.0))));
        });
        if r.is("Kopieren") {
            ctx.copy_text(win.shown.iter().map(|e| e.line() + "\n").collect());
        }
        win.open = !r.cancel;
        self.dev.win = win;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = run {
            self.open_outside(&p);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = folder {
            self.show_in_folder(&p);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if mail {
            self.run("dev.mail");
        }
        #[cfg(target_arch = "wasm32")]
        let _: (Option<PathBuf>, Option<PathBuf>, bool) = (run, folder, mail);
    }
}
