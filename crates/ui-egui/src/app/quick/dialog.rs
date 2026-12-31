//! „Weitere Befehle …“: links alle Befehle nach Gruppen, rechts die Symbolleiste, dazwischen
//! Hinzufügen und Entfernen, daneben die Reihenfolge – wie in den Word-Optionen.

use super::*;
use crate::app::dialog::{Dialog, Role};
use crate::app::syslook::SysUi as _;

const LIST_W: f32 = 270.0;
const LIST_H: f32 = 330.0;
const ROW: f32 = 24.0;
const NO_ROW: &str = "Zuerst rechts einen Befehl auswählen";

/// Zustand der Auswahl: Entwurf der Leiste und die markierten Zeilen.
pub struct Editor {
    pub draft: QuickAccess,
    /// importierte Tastenkürzel, gelten erst mit OK
    pub keys: Option<Vec<(String, String)>>,
    pub source: Source,
    pub filter: String,
    /// markierter Befehl links ([`SEP`] = Trennzeichen)
    pub left: Option<&'static str>,
    /// markierte Zeile rechts
    pub right: Option<usize>,
    pub(super) msg: String,
}

impl Default for Editor {
    fn default() -> Self {
        Editor::new(&QuickAccess::default())
    }
}

impl Editor {
    pub fn new(q: &QuickAccess) -> Self {
        Editor { draft: q.clone(), keys: None, source: Source::Popular, filter: String::new(), left: None, right: None, msg: String::new() }
    }

    pub fn can_add(&self) -> bool {
        self.left.is_some_and(|id| id == SEP || !self.draft.has(id))
    }

    /// Markierten Befehl hinter der markierten Zeile rechts einfügen, sonst am Ende.
    pub fn add(&mut self) {
        let Some(id) = self.left.filter(|_| self.can_add()) else { return };
        let at = self.right.map_or(self.draft.items.len(), |i| (i + 1).min(self.draft.items.len()));
        self.draft.items.insert(at, id.to_string());
        self.right = Some(at);
    }

    pub fn remove(&mut self) {
        let Some(i) = self.right.filter(|i| *i < self.draft.items.len()) else { return };
        self.draft.items.remove(i);
        self.right = (!self.draft.items.is_empty()).then(|| i.min(self.draft.items.len() - 1));
    }

    pub fn shift(&mut self, down: bool) {
        let Some(i) = self.right else { return };
        let j = if down { i + 1 } else { i.wrapping_sub(1) };
        if i < self.draft.items.len() && j < self.draft.items.len() {
            self.draft.items.swap(i, j);
            self.right = Some(j);
        }
    }

    /// `h`, `lw` = Höhe und Breite der beiden Listen
    pub fn ui(&mut self, ui: &mut Ui, keys_now: &[(String, String)], h: f32, lw: f32) {
        use crate::i18n::tr;
        let k = Tok::palette(ui.visuals().dark_mode);
        self.right = self.right.filter(|i| *i < self.draft.items.len());
        let mut list_top = 0.0;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(lw);
                ui.label(tr("Befehle auswählen:"));
                syslook::combo("quick_source").width(lw).height(420.0).selected_text(self.source.label()).show_ui(ui, |ui| {
                    for s in Source::all() {
                        if ui.selectable_label(self.source == s, s.label()).clicked() {
                            self.source = s;
                            self.left = None;
                        }
                    }
                }).response.accessible_name(crate::i18n::tr("Befehle auswählen:"));
                ui.add_space(4.0);
                ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(tr("Befehl suchen …")).desired_width(lw - 8.0));
                ui.add_space(4.0);
                let q = self.filter.trim().to_lowercase();
                let mut rows = vec![SEP];
                rows.extend(self.source.commands().into_iter().filter(|id| q.is_empty() || name_of(id).to_lowercase().contains(&q)));
                let mut add = false;
                list_top = list(ui, &k, "quick_left", h, rows.len(), |ui, i, w| {
                    let r = row(ui, &k, w, rows[i], self.left == Some(rows[i]), rows[i] != SEP && self.draft.has(rows[i]));
                    if r.clicked() {
                        self.left = Some(rows[i]);
                    }
                    add |= r.double_clicked();
                });
                if add {
                    self.add();
                }
            });
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.add_space(h * 0.5);
                let size = vec2(112.0, 26.0);
                let add = gate(self.left.is_some(), "Zuerst links einen Befehl auswählen").and(self.can_add(), "Der Befehl steht schon in der Symbolleiste");
                if ui.add_gated(add, "Hinzufügen", egui::Button::new(tr("Hinzufügen »")).min_size(size)).clicked() {
                    self.add();
                }
                ui.add_space(4.0);
                if ui.add_gated(gate(self.right.is_some(), NO_ROW), "Entfernen", egui::Button::new(tr("« Entfernen")).min_size(size)).clicked() {
                    self.remove();
                }
            });
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.set_width(lw);
                ui.label(tr("Symbolleiste für den Schnellzugriff:"));
                let mut remove = false;
                let items = self.draft.items.clone();
                // gleich hoch wie links samt Auswahl und Suchfeld
                let extra = (list_top - ui.cursor().top()).max(0.0);
                list(ui, &k, "quick_right", h + extra, items.len(), |ui, i, w| {
                    let r = row(ui, &k, w, &items[i], self.right == Some(i), false);
                    if r.clicked() {
                        self.right = Some(i);
                    }
                    remove |= r.double_clicked();
                });
                if remove {
                    self.remove();
                }
            });
            ui.vertical(|ui| {
                ui.add_space(h * 0.5);
                let n = self.draft.items.len();
                for (down, icon, tip, why) in [(false, Icon::Up, "Nach oben", "Der Befehl steht schon ganz oben"), (true, Icon::Down, "Nach unten", "Der Befehl steht schon ganz unten")] {
                    let ok = self.right.is_some_and(|i| if down { i + 1 < n } else { i > 0 });
                    if arrow(ui, &k, icon, tip, gate(self.right.is_some(), NO_ROW).and(ok, why)) {
                        self.shift(down);
                    }
                }
            });
        });
        ui.add_space(8.0);
        self.options(ui, keys_now, &k);
    }

    /// Anzeigen, Lage, Beschriftung, Zurücksetzen, Importieren und Exportieren
    fn options(&mut self, ui: &mut Ui, keys_now: &[(String, String)], k: &Tok) {
        use crate::i18n::tr;
        let mut shown = !self.draft.hidden;
        if ui.sys_checkbox(&mut shown, tr("Symbolleiste für den Schnellzugriff anzeigen")).changed() {
            self.draft.hidden = !shown;
        }
        // Beschriftungen auf Höhe der Knöpfe und Auswahlfelder
        ui.spacing_mut().interact_size.y = 26.0;
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Symbolleistenposition:"));
            let name = |below: bool| tr(if below { "Unter dem Menüband" } else { "Über dem Menüband" });
            let on = gate(shown, "Zuerst die Symbolleiste einblenden (Kästchen darüber)");
            ui.gated(on.clone(), "Symbolleistenposition", |ui| {
                syslook::combo("quick_place").width(170.0).selected_text(name(self.draft.below)).show_ui(ui, |ui| {
                    for b in [false, true] {
                        ui.selectable_value(&mut self.draft.below, b, name(b));
                    }
                });
            });
            ui.add_space(8.0);
            let below = on.and(self.draft.below, "Beschriftungen gibt es nur unter dem Menüband");
            ui.gated(below, "Befehlsbezeichnungen immer anzeigen", |ui| ui.sys_checkbox(&mut self.draft.labels, tr("Befehlsbezeichnungen immer anzeigen")));
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(tr("Anpassungen:"));
            let own = gate(self.draft != QuickAccess::default(), "Die Symbolleiste ist schon im Auslieferungszustand");
            if ui.button_if(own, "Zurücksetzen").tip(tr("Nur Symbolleiste für den Schnellzugriff zurücksetzen")).clicked() {
                self.draft = QuickAccess::default();
                self.right = None;
                self.msg.clear();
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let b = syslook::pane_menu(ui, tr("Importieren/Exportieren"));
                syslook::popup(&b).show(|ui| {
                    if ui.button(tr("Anpassungsdatei importieren …")).clicked() {
                        self.import();
                    }
                    if ui.button(tr("Alle Anpassungen exportieren …")).clicked() {
                        self.export(keys_now);
                    }
                });
            }
            #[cfg(target_arch = "wasm32")]
            let _ = keys_now;
            ui.label(RichText::new(&self.msg).size(12.0).color(k.dim));
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn import(&mut self) {
        use crate::app::settings_io::{is_settings, EXT, OLD_EXT};
        use crate::i18n::tr;
        let Some(p) = native::FileDlg::new().add_filter(tr("Mindfrei-Anpassung"), &[EXT, OLD_EXT]).pick_file() else { return };
        let text = mindfrei_core::disk::read_text(&p).unwrap_or_default();
        self.msg = match import_text(&text) {
            Some((q, keys)) => {
                self.draft = q;
                self.keys = Some(keys);
                self.right = None;
                tr("Importiert: Symbolleiste und eigene Tastenkürzel").into()
            }
            None if is_settings(&text) => tr("Diese Datei enthält alle Einstellungen. Importieren Sie sie unter Datei › Einstellungen › Erweitert.").into(),
            None => tr("Das ist keine Anpassungsdatei von Mindfrei.").into(),
        };
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn export(&mut self, keys_now: &[(String, String)]) {
        use crate::app::settings_io::EXT;
        use crate::i18n::tr;
        let Some(p) = native::FileDlg::new().add_filter(tr("Mindfrei-Anpassung"), &[EXT]).set_file_name(format!("Mindfrei-Anpassungen.{EXT}")).save_file() else { return };
        let keys = self.keys.as_deref().unwrap_or(keys_now);
        self.msg = match std::fs::write(&p, export_text(&self.draft, keys)) {
            Ok(()) => format!("{} {}", tr("Exportiert:"), p.file_name().unwrap_or_default().to_string_lossy()),
            Err(e) => crate::i18n::tr_dyn(&mindfrei_core::disk::failed(&p, &e)),
        };
    }
}

fn arrow(ui: &mut Ui, k: &Tok, icon: Icon, tip: &str, gate: Gate) -> bool {
    let enabled = gate.open();
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    ui.painter().rect(r, 4.0, k.card, Stroke::new(1.0, k.input_border), StrokeKind::Inside);
    ribbon::paint_fill(ui, r, 4.0, &resp, k, false, enabled);
    let c = if enabled { k.text } else { k.disabled };
    icons::paint(ui.painter(), r.shrink(6.0), icon, c, c);
    let tip = crate::i18n::tr(tip);
    syslook::explain(resp, &gate, syslook::button_name(tip, ""), tip, true).clicked()
}

/// Umrandete Liste mit Rollbalken; `add(ui, zeile, breite)` zeichnet eine Zeile.
/// Liefert die Oberkante.
pub(in crate::app) fn list(ui: &mut Ui, k: &Tok, id: &str, h: f32, n: usize, mut add: impl FnMut(&mut Ui, usize, f32)) -> f32 {
    let r = egui::Frame::new().fill(k.input_bg).stroke(Stroke::new(1.0, k.input_border)).inner_margin(2.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt(id).max_height(h).min_scrolled_height(h).auto_shrink([false, false]).show_rows(ui, ROW, n, |ui, range| {
            let w = ui.available_width();
            crate::app::focus_shown::reveal(ui, |ui| {
                for i in range {
                    ui.push_id(i, |ui| add(ui, i, w));
                }
            });
        });
    });
    r.response.rect.top()
}

/// Zeile einer Liste: Symbol und Name; `used` = steht schon in der Leiste (grau).
fn row(ui: &mut Ui, k: &Tok, w: f32, id: &str, on: bool, used: bool) -> egui::Response {
    use crate::i18n::tr;
    let (r, resp) = ui.allocate_exact_size(vec2(w, ROW), Sense::click());
    if on {
        ui.painter().rect_filled(r, 3.0, k.accent_soft);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 3.0, k.hover);
    }
    let c = if used { k.disabled } else { k.text };
    let font = FontId::proportional(13.0);
    let text = if id == SEP { tr("<Trennzeichen>").to_string() } else { name_of(id) };
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, on, &text));
    if id == SEP {
        ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, text, font, c);
        return resp;
    }
    paint_command(ui.painter(), Rect::from_center_size(pos2(r.left() + 16.0, r.center().y), vec2(20.0, 20.0)), id, c, if used { c } else { k.accent });
    let mut job = egui::text::LayoutJob::simple_singleline(text.clone(), font, c);
    job.wrap = egui::text::TextWrapping::truncate_at_width((w - 38.0).max(20.0));
    let g = ui.painter().layout_job(job);
    let cut = g.elided;
    ui.painter().galley(pos2(r.left() + 32.0, r.center().y - g.size().y / 2.0), g, c);
    if cut { resp.on_hover_text(text) } else { resp }
}

impl Mindfrei {
    pub(in crate::app) fn quick_window(&mut self, ctx: &egui::Context) {
        let Some(mut e) = self.quick_dlg.take() else { return };
        let title = crate::i18n::tr("Symbolleiste für den Schnellzugriff anpassen");
        let h = LIST_H.min((ctx.content_rect().height() - 380.0).max(120.0));
        let r = Dialog::new(title).id("quick").width(2.0 * LIST_W + 180.0).no_enter().button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| e.ui(ui, &self.custom_keys, h, LIST_W));
        if r.is("OK") {
            self.quick = e.draft;
            if let Some(k) = e.keys {
                self.custom_keys = k;
            }
        } else if !r.cancel {
            self.quick_dlg = Some(e);
        }
    }

    /// Dieselbe Auswahl als Seite in Datei › Einstellungen; dort wirkt alles sofort.
    pub(in crate::app) fn quick_options(&mut self, ui: &mut Ui) {
        let mut e = std::mem::take(&mut self.quick_page);
        e.draft = self.quick.clone();
        // zwei Listen, dazwischen Hinzufügen/Entfernen, daneben die Pfeile
        let w = ((ui.available_width() - 180.0) / 2.0).clamp(140.0, LIST_W);
        e.ui(ui, &self.custom_keys, LIST_H, w);
        self.quick = e.draft.clone();
        if let Some(k) = e.keys.take() {
            self.custom_keys = k;
        }
        self.quick_page = e;
    }
}
