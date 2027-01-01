//! Folienmodus: Folienleiste links (Folien anlegen, umbenennen, ordnen, Tiefe, löschen) und die
//! Befehle des Registers „Folien“. Die Folien selbst verwaltet der Kern (`slide.*`).

use super::icons::Icon;
use super::ribbon::Tok;
use super::syslook::{pane_button, pane_button_if};
use super::*;
use egui::{RichText, Ui};
use mindfrei_core::slides;
use serde_json::Value as Json;

mod thumbs;

/// Zustand der Folienleiste.
#[derive(Default)]
pub struct SlidePanel {
    pub open: bool,
    /// Folie, deren Titel gerade umbenannt wird (Index in der Liste) und der Text
    pub rename: Option<(usize, String)>,
    pub focus_rename: bool,
    /// angeklickte Folie; gilt, solange ihr Thema ausgewählt ist
    picked: Option<usize>,
    /// Zuletzt wurde in die Folienleiste geklickt: Die Tasten gelten den Folien, nicht den Themen.
    keys: bool,
    /// zuletzt ins Bild gerollte Folie
    shown: Option<usize>,
    /// gezogene Folie
    drag: Option<usize>,
    thumbs: thumbs::Thumbs,
}

/// Platz für die Nummer links neben dem Vorschaubild
const SIDE: f32 = 24.0;

const FIRST: &str = "Die Folie steht schon an erster Stelle";
const LAST: &str = "Die Folie steht schon an letzter Stelle";

/// Tiefen, die eine Folie zeigen kann (Wert, Beschriftung).
const LEVELS: [(Option<u32>, &str); 5] = [(None, "Alle Ebenen"), (Some(0), "Nur das Thema"), (Some(1), "1 Ebene"), (Some(2), "2 Ebenen"), (Some(3), "3 Ebenen")];

impl Mindfrei {
    pub(super) fn run_slides(&mut self, id: &str) -> bool {
        match id {
            "slide.add" => {
                let steps = self.targets_in_order().into_iter().map(|i| (id, json!({"id": i}))).collect();
                if self.run_steps(id, steps).is_some() {
                    self.slides.open = true;
                }
            }
            "slide.auto" => {
                self.exec_or(id, "slide.auto", json!({}), "Es sind schon genau diese Folien");
                self.slides.open = true;
            }
            "slide.clear" => {
                self.exec("slide.clear", json!({}));
            }
            "view.slides" => self.slides.open = !self.slides.open,
            _ => return false,
        }
        true
    }

    /// Nummern der gezeigten Folien für die Befehle `slide.*`. Ohne Markierungen fehlen Folien, deren
    /// Thema als gelöscht markiert ist; die Befehle zählen sie noch mit.
    fn slide_indices(&self, list: &[slides::Shown]) -> Vec<usize> {
        let mut all = slides::shown(&self.s.map).into_iter().enumerate();
        list.iter().map_while(|x| all.find(|(_, y)| x == y).map(|(i, _)| i)).collect()
    }

    fn shown_slides(&self) -> Vec<slides::Shown> {
        slides::shown(self.result_map().as_deref().unwrap_or(&self.s.map))
    }

    /// Steht die Tastatur gerade auf einer Folie der Leiste?
    pub(super) fn slide_chosen(&self) -> bool {
        self.slides.keys && self.slide_has_keys(&self.shown_slides())
    }

    /// Gelten die Tasten der gewählten Folie und nicht der Map?
    fn slide_has_keys(&self, list: &[slides::Shown]) -> bool {
        let picked = self.slides.picked.and_then(|i| list.get(i));
        self.slides.open && self.slides.keys && self.multi.is_empty() && picked.is_some_and(|s| s.node == self.s.sel)
    }

    /// Tasten der Folienleiste wie in PowerPoint, solange zuletzt dort geklickt wurde: Pfeile und
    /// Bild↑/↓ blättern, Entf löscht die Folie (nicht das Thema), F2 benennt um, Strg+Pfeil ordnet.
    pub(super) fn slide_keys(&mut self, ctx: &egui::Context) {
        if !self.slides.open || !self.slides.keys || self.slides.rename.is_some() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let list = self.shown_slides();
        // eine andere Auswahl auf der Map nimmt der Leiste die Tasten
        let Some(i) = self.slides.picked.filter(|_| self.slide_has_keys(&list)) else {
            self.slides.keys = false;
            return;
        };
        let last = list.len() - 1;
        let take = |m: Modifiers, k: Key| ctx.input_mut(|x| exact::take(x, m, k));
        let any = |m: Modifiers, keys: &[Key]| keys.iter().any(|&k| take(m, k));
        let (none, cmd) = (Modifiers::NONE, Modifiers::COMMAND);
        let idx = self.slide_indices(&list);
        let mut to = None;
        if any(none, &[Key::ArrowUp, Key::ArrowLeft, Key::PageUp]) {
            to = Some(i.saturating_sub(1));
        } else if any(none, &[Key::ArrowDown, Key::ArrowRight, Key::PageDown]) {
            to = Some((i + 1).min(last));
        } else if take(none, Key::Home) {
            to = Some(0);
        } else if take(none, Key::End) {
            to = Some(last);
        } else if take(none, Key::F2) {
            self.slides.rename = Some((i, list[i].title.clone()));
            self.slides.focus_rename = true;
        } else if any(none, &[Key::Delete, Key::Backspace]) {
            if let Some(&own) = idx.get(i) {
                self.exec("slide.remove", json!({"index": own}));
            }
            to = Some(i);
        } else {
            let all = cmd | Modifiers::SHIFT;
            let target = if take(cmd, Key::ArrowUp) {
                i.saturating_sub(1)
            } else if take(cmd, Key::ArrowDown) {
                (i + 1).min(last)
            } else if take(all, Key::ArrowUp) {
                0
            } else if take(all, Key::ArrowDown) {
                last
            } else {
                return;
            };
            if let (true, Some(from), Some(at)) = (target != i, idx.get(i), idx.get(target)) {
                self.exec("slide.move", json!({"index": from, "to": at}));
                to = Some(target);
            }
        }
        // nach dem Löschen rückt die nächste Folie nach
        if let Some(to) = to {
            let list = self.shown_slides();
            if let Some(s) = list.get(to.min(list.len().saturating_sub(1))) {
                self.go_to(s.node);
                self.slides.picked = Some(to.min(list.len() - 1));
            }
        }
    }

    /// Folienleiste: Liste der Folien mit Werkzeugen.
    pub(super) fn slide_panel(&mut self, ui: &mut Ui, k: &Tok) {
        let list = self.shown_slides();
        if ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !ui.max_rect().expand(12.0).contains(p))) {
            self.slides.keys = false;
        }
        let own = !slides::slides(&self.s.map).is_empty();
        let idx = self.slide_indices(&list);
        if syslook::pane_title(ui, "Folien", Some(list.len()), "Folienleiste schließen", |_, _| {}) {
            self.slides.open = false;
        }
        if !own {
            ui.label(RichText::new(crate::i18n::tr("Automatische Folge: Übersicht, dann je Hauptast eine Folie. Jede Änderung legt eigene Folien an.")).color(k.dim).size(12.0));
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if pane_button(ui, Icon::Plus, crate::i18n::tr("Folie aus Thema")).tip(crate::i18n::tr("Folie mit dem ausgewählten Thema und seinen Unterpunkten")).clicked() {
                self.run("slide.add");
            }
            if pane_button(ui, None, crate::i18n::tr("Automatisch")).tip(crate::i18n::tr("Folien neu erstellen: Übersicht, dann je Hauptast eine Folie")).clicked() {
                self.run("slide.auto");
            }
        });
        ui.add_space(6.0);
        let near = slides::slide_of(&self.s.map, &list, self.s.sel);
        // dasselbe Thema kann auf mehreren Folien stehen: dann zählt die angeklickte
        let sel_slide = self.slides.picked.filter(|&i| list.get(i).is_some_and(|s| s.node == self.s.sel)).or(near);
        let mut action: Option<(&str, Json)> = None;
        let mut present_at = None;
        // Stelle, an der die gezogene Folie landet (0 = ganz vorn), und die Lage der Folien
        let mut rects: Vec<Rect> = Vec::with_capacity(list.len());
        // auf schmaler Leiste stehen die beiden Knöpfe am Ende untereinander
        let foot_key = egui::Id::unique("pj_slides_foot");
        let foot = ui.data(|d| d.get_temp::<f32>(foot_key)).unwrap_or(30.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - foot - 10.0).follow(ui, |ui| {
            for (i, sl) in list.iter().enumerate() {
                let Some(&own_i) = idx.get(i) else { continue };
                let on = sel_slide == Some(i);
                let all = ui.scope(|ui| {
                    let picture = self.slide_picture(ui, k, i, sl, on);
                    key_menu::show(&picture, on && self.slide_has_keys(&list), |ui| self.slide_menu(ui, i, sl, &idx, &mut action, &mut present_at));
                    self.slide_title(ui, k, i, sl, own_i, &mut action);
                    if on {
                        self.slide_tools(ui, i, sl, &idx, &mut action, &mut present_at);
                    }
                });
                if on && self.slides.shown != sel_slide && self.slides.drag.is_none() {
                    // beim Aufgehen der Leiste ändern sich die Maße noch: rollen, bis die Folie ganz zu sehen ist
                    let r = all.response.rect.shrink(1.0);
                    let view = ui.clip_rect().y_range();
                    if (view.contains(r.top()) && view.contains(r.bottom())) || r.height() > view.span() {
                        self.slides.shown = sel_slide;
                    }
                    ui.scroll_to_rect_animation(all.response.rect, None, egui::style::ScrollAnimation::none());
                }
                rects.push(all.response.rect);
                ui.add_space(8.0);
            }
            if let Some(from) = self.slides.drag {
                self.slide_drop(ui, k, from, &rects, &idx, &mut action);
            }
        });
        if let Some((cmd, p)) = action {
            self.exec(cmd, p);
        }
        if let Some(i) = present_at {
            self.run("view.present");
            self.present = Some(i);
        }
        ui.add_space(4.0);
        let row = ui.horizontal_wrapped(|ui| {
            if pane_button_if(ui, self.gate("slide.clear"), Icon::Delete, crate::i18n::tr("Alle löschen"), crate::i18n::tr("Eigene Folien löschen, zurück zur automatischen Folge")).clicked() {
                self.run("slide.clear");
            }
            if pane_button(ui, Icon::Present, crate::i18n::tr("Präsentation")).tip(crate::i18n::tr("Folien im Vollbild zeigen (F5)")).clicked() {
                self.run("view.present");
            }
        });
        let now = row.response.rect.height();
        if (now - foot).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(foot_key, now));
            ui.ctx().request_repaint();
        }
    }

    /// Nummer und Vorschaubild einer Folie, wie in der Folienleiste von PowerPoint: Klick zeigt das
    /// Thema, Ziehen ordnet, Doppelklick benennt um.
    fn slide_picture(&mut self, ui: &mut Ui, k: &Tok, i: usize, sl: &slides::Shown, on: bool) -> egui::Response {
        let w = ui.available_width() - SIDE - 4.0;
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), (w * 9.0 / 16.0).round()), Sense::hover());
        let r = Rect::from_min_size(all.min + vec2(SIDE, 0.0), vec2(w, all.height()));
        let resp = ui.interact(all, egui::Id::unique(("pj_slide", i)), Sense::click_and_drag()).means(|| crate::i18n::trf("Folie {}", &[&(i + 1)]));
        ui.painter().text(pos2(all.left() + SIDE - 7.0, all.top() + 1.0), Align2::RIGHT_TOP, (i + 1).to_string(), FontId::proportional(12.0), if on { k.link() } else { k.dim });
        if ui.is_rect_visible(r) {
            let painter = ui.painter().clone();
            self.with_result(|app| app.slide_thumb(&painter, r, sl));
        }
        let line = if on { Stroke::new(2.0, k.accent) } else { Stroke::new(1.0, if resp.hovered() { k.accent } else { k.border }) };
        ui.painter().rect_stroke(r, 2.0, line, StrokeKind::Outside);
        if resp.clicked() || resp.secondary_clicked() {
            self.go_to(sl.node);
            self.slides.picked = Some(i);
            self.slides.keys = true;
        }
        if resp.double_clicked() {
            self.slides.rename = Some((i, sl.title.clone()));
            self.slides.focus_rename = true;
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            self.slides.drag = Some(i);
        }
        if self.slides.drag.is_none() {
            return resp.tip_icon(crate::i18n::tr("Klick zeigt das Thema, Doppelklick benennt um, Ziehen ordnet die Folien"));
        }
        resp
    }

    /// Rechtsklick auf eine Folie wie in PowerPoint; dasselbe wie die Werkzeuge darunter.
    fn slide_menu(&mut self, ui: &mut Ui, i: usize, sl: &slides::Shown, idx: &[usize], action: &mut Option<(&str, Json)>, present_at: &mut Option<usize>) {
        use syslook::icon_item;
        syslook::menu_style(ui);
        if icon_item(ui, Icon::Edit, "Umbenennen", true).clicked() {
            self.slides.rename = Some((i, sl.title.clone()));
            self.slides.focus_rename = true;
            ui.close();
        }
        if icon_item(ui, Icon::Present, "Präsentation ab dieser Folie", true).clicked() {
            *present_at = Some(i);
            ui.close();
        }
        ui.separator();
        if icon_item(ui, Icon::Up, "Folie nach vorn", gate(i > 0, FIRST)).clicked() {
            self.slides.picked = Some(i - 1);
            *action = Some(("slide.move", json!({"index": idx[i], "to": idx[i - 1]})));
            ui.close();
        }
        if icon_item(ui, Icon::Down, "Folie nach hinten", gate(i + 1 < idx.len(), LAST)).clicked() {
            self.slides.picked = Some(i + 1);
            *action = Some(("slide.move", json!({"index": idx[i], "to": idx[i + 1]})));
            ui.close();
        }
        ui.separator();
        if icon_item(ui, Icon::Delete, "Folie löschen", true).clicked() {
            *action = Some(("slide.remove", json!({"index": idx[i]})));
            ui.close();
        }
    }

    /// Titel unter dem Vorschaubild oder das Feld zum Umbenennen.
    fn slide_title(&mut self, ui: &mut Ui, k: &Tok, i: usize, sl: &slides::Shown, own_i: usize, action: &mut Option<(&str, Json)>) {
        ui.horizontal(|ui| {
            ui.add_space(SIDE);
            ui.spacing_mut().item_spacing.x = 0.0;
            let Some((_, text)) = self.slides.rename.as_mut().filter(|(r, _)| *r == i) else {
                ui.add(egui::Label::new(RichText::new(&sl.title).size(12.0).color(k.text)).truncate());
                return;
            };
            let r = ui.add(egui::TextEdit::singleline(text).desired_width(ui.available_width() - 6.0));
            if std::mem::take(&mut self.slides.focus_rename) {
                r.request_focus();
            }
            if r.lost_focus() {
                if let Some((_, text)) = self.slides.rename.take().filter(|_| !ui.input(|i| i.key_pressed(Key::Escape))) {
                    *action = Some(("slide.set", json!({"index": own_i, "title": text})));
                }
            }
        });
    }

    /// Werkzeuge der ausgewählten Folie: Tiefe, Reihenfolge, Präsentation ab hier, Löschen.
    fn slide_tools(&mut self, ui: &mut Ui, i: usize, sl: &slides::Shown, idx: &[usize], action: &mut Option<(&str, Json)>, present_at: &mut Option<usize>) {
        let own_i = idx[i];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let cur = LEVELS.iter().find(|(l, _)| *l == sl.levels).map_or("Alle Ebenen", |(_, n)| n);
            // die Tiefe nimmt, was die vier Knöpfe daneben übrig lassen
            let room = (ui.available_width() - 4.0 * 32.0).max(50.0);
            ui.scope(|ui| {
                ui.set_max_width(room);
                crate::app::syslook::combo(("slide_levels", i)).width(50.0).truncate().selected_text(crate::i18n::tr(cur)).show_ui(ui, |ui| {
                    for (l, name) in LEVELS {
                        if ui.selectable_label(sl.levels == l, crate::i18n::tr(name)).clicked() {
                            *action = Some(("slide.set", json!({"index": own_i, "levels": l})));
                        }
                    }
                }).response.accessible_name(crate::i18n::tr("Ebenen"));
            });
            if pane_button_if(ui, gate(i > 0, FIRST), Icon::Up, "", crate::i18n::tr("Folie nach vorn")).clicked() {
                self.slides.picked = Some(i - 1);
                *action = Some(("slide.move", json!({"index": own_i, "to": idx[i - 1]})));
            }
            if pane_button_if(ui, gate(i + 1 < idx.len(), LAST), Icon::Down, "", crate::i18n::tr("Folie nach hinten")).clicked() {
                self.slides.picked = Some(i + 1);
                *action = Some(("slide.move", json!({"index": own_i, "to": idx[i + 1]})));
            }
            if pane_button(ui, Icon::Present, "").tip_icon(crate::i18n::tr("Präsentation ab dieser Folie")).clicked() {
                *present_at = Some(i);
            }
            if pane_button(ui, Icon::Delete, "").tip_icon(crate::i18n::tr("Folie löschen")).clicked() {
                *action = Some(("slide.remove", json!({"index": own_i})));
            }
        });
    }

    /// Gezogene Folie: Strich an der Stelle, an der sie landet; Loslassen ordnet, Esc bricht ab.
    fn slide_drop(&mut self, ui: &mut Ui, k: &Tok, from: usize, rects: &[Rect], idx: &[usize], action: &mut Option<(&str, Json)>) {
        let (down, at, esc) = ui.input_mut(|i| (i.pointer.primary_down(), i.pointer.latest_pos(), i.consume_key(Modifiers::NONE, Key::Escape)));
        let Some(at) = at.filter(|_| !esc && from < rects.len()) else {
            self.slides.drag = None;
            return;
        };
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let slot = rects.iter().filter(|r| r.center().y < at.y).count();
        // vor oder hinter sich selbst bleibt die Folie, wo sie ist
        let to = if slot > from { slot - 1 } else { slot };
        if down {
            let y = rects.get(slot).map_or_else(|| rects[rects.len() - 1].bottom() + 4.0, |r| r.top() - 4.0);
            let x = rects[from].x_range();
            ui.painter().hline(x.min + SIDE..=x.max, y, Stroke::new(2.5, k.accent));
            let area = ui.clip_rect();
            let step = (area.top() + 28.0 - at.y).max(0.0) - (at.y - area.bottom() + 28.0).max(0.0);
            if step != 0.0 {
                ui.scroll_with_delta_animation(vec2(0.0, step.clamp(-28.0, 28.0) * 0.4), egui::style::ScrollAnimation::none());
            }
            ui.ctx().request_repaint();
            return;
        }
        self.slides.drag = None;
        if to != from && to < idx.len() {
            self.slides.picked = Some(to);
            *action = Some(("slide.move", json!({"index": idx[from], "to": idx[to]})));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> Mindfrei {
        let ctx = egui::Context::default();
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        let mut m = Map::new("Plan");
        for t in ["Ziele", "Team", "Zeit"] {
            let b = m.add_child(m.root, t);
            m.add_child(b, &format!("{t} 1"));
        }
        app.s = Session::new(m);
        app
    }

    #[test]
    fn slide_commands_and_present_from_selection() {
        let mut a = app();
        let team = a.s.map.preorder().into_iter().find(|&i| a.s.map.nodes[i].text == "Team").unwrap();
        a.s.sel = team;
        a.run("slide.add");
        assert!(a.slides.open);
        assert_eq!(slides::shown(&a.s.map).len(), 1);
        a.run("slide.auto");
        assert_eq!(slides::shown(&a.s.map).len(), 4);
        // ab Auswahl: „Team 1“ liegt auf der Folie von „Team“ (dritte Folie)
        a.s.sel = a.s.map.nodes[team].children[0];
        a.run("view.presentFrom");
        assert_eq!(a.present, Some(2));
        a.present = None;
        a.run("slide.clear");
        assert!(slides::slides(&a.s.map).is_empty());
        a.run("view.slides");
        assert!(!a.slides.open);
    }

    /// Rechtsklick auf das Vorschaubild: Menü wie in PowerPoint.
    #[test]
    fn a_slide_has_its_own_menu() {
        let mut p = surfaces::start(|_| {});
        p.app.run("slide.auto");
        p.app.slides.open = true;
        p.frames(vec![], 4);
        let before: Vec<_> = slides::shown(&p.app.s.map).iter().map(|s| s.node).collect();
        // vor den Einträgen steht Platz für das Symbol
        let entry = |p: &mut buttons::Probe, t: &str| p.frames(vec![], 3).1.into_iter().rev().find(|(_, s)| s.trim() == t).unwrap_or_else(|| panic!("„{t}“ fehlt")).0.center();
        surfaces::right_click(&mut p, "2");
        for t in ["Umbenennen", "Präsentation ab dieser Folie", "Folie nach hinten"] {
            entry(&mut p, t);
        }
        let at = entry(&mut p, "Folie nach vorn");
        p.click(at);
        p.frames(vec![], 3);
        let after: Vec<_> = slides::shown(&p.app.s.map).iter().map(|s| s.node).collect();
        assert_eq!((after[0], after[1]), (before[1], before[0]));
        surfaces::right_click(&mut p, "1");
        let at = entry(&mut p, "Folie löschen");
        p.click(at);
        p.frames(vec![], 3);
        assert_eq!(slides::shown(&p.app.s.map).len(), before.len() - 1);
    }

    /// Die Übersichtsfolie zeigt das zentrale Thema, das nicht auf der Tafel steht.
    #[test]
    fn a_slide_shows_its_topic() {
        let mut p = surfaces::start(|_| {});
        p.app.run("slide.auto");
        p.app.slides.open = true;
        p.app.view = View::Kanban;
        p.frames(vec![], 4);
        let at = p.frames(vec![], 2).1.iter().find(|(r, t)| t == "1" && r.left() < 60.0).unwrap().0.center();
        p.click(at);
        assert!(p.app.s.sel == p.app.s.map.root && p.app.view == View::Map);
    }

    /// Tasten nach einem Klick in die Leiste gelten den Folien; Entf lässt das Thema stehen.
    #[test]
    fn keys_belong_to_the_slides_after_a_click() {
        let mut p = surfaces::start(|_| {});
        p.app.run("slide.auto");
        p.app.slides.open = true;
        p.frames(vec![], 4);
        let nodes = |p: &buttons::Probe| slides::shown(&p.app.s.map).iter().map(|s| s.node).collect::<Vec<_>>();
        let key = |p: &mut buttons::Probe, key: Key, modifiers: Modifiers| {
            p.frames(vec![egui::Event::ModifiersChanged(modifiers), egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }], 2);
            p.frames(vec![egui::Event::ModifiersChanged(Modifiers::NONE)], 2);
        };
        let (before, topics) = (nodes(&p), p.app.s.map.count());
        assert_eq!(before.len(), 3);
        let at = p.frames(vec![], 2).1.iter().find(|(r, t)| t == "1" && r.left() < 60.0).unwrap().0.center();
        p.click(at);
        assert_eq!(p.app.s.sel, before[0]);
        key(&mut p, Key::ArrowDown, Modifiers::NONE);
        assert_eq!(p.app.s.sel, before[1]);
        key(&mut p, Key::ArrowDown, Modifiers::COMMAND);
        assert_eq!((nodes(&p), p.app.s.sel), (vec![before[0], before[2], before[1]], before[1]));
        key(&mut p, Key::Home, Modifiers::NONE);
        key(&mut p, Key::ArrowDown, Modifiers::NONE);
        key(&mut p, Key::Delete, Modifiers::NONE);
        assert_eq!((nodes(&p), p.app.s.sel, p.app.s.map.count()), (vec![before[0], before[1]], before[1], topics), "die Folie geht, das Thema bleibt");
        // Klick auf die Arbeitsfläche: Entf gilt wieder dem Thema
        let c = p.app.canvas_rect.unwrap().left_bottom() + vec2(30.0, -30.0);
        p.click(c);
        p.app.pick_topic(before[1]);
        key(&mut p, Key::Delete, Modifiers::NONE);
        assert!(p.app.s.map.count() < topics);
    }

    /// Die Menütaste öffnet das Menü der gewählten Folie und nicht das des Themas auf der Map; danach
    /// blättern die Pfeile wieder in der Leiste.
    #[test]
    fn the_menu_key_opens_the_menu_of_the_slide() {
        let mut p = surfaces::start(|p| {
            p.app.slides.open = true;
            p.frames(vec![], 20);
        });
        let key = |p: &mut crate::app::buttons::Probe, key: Key| {
            p.frames(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }], 3);
        };
        let id = egui::Id::unique(("pj_slide", 1usize));
        let at = p.ctx.viewport(|v| v.prev_pass.widgets.get(id).map(|w| w.rect)).expect("zweite Folie ist zu sehen").center();
        p.click(at);
        assert_eq!(p.app.slides.picked, Some(1));
        assert!(p.app.slide_chosen());
        key(&mut p, Key::Menu);
        let has = |p: &mut crate::app::buttons::Probe, t: &str| p.frames(vec![], 1).1.iter().any(|x| x.1.trim() == t);
        assert!(has(&mut p, "Präsentation ab dieser Folie") && !has(&mut p, "Text bearbeiten"));
        key(&mut p, Key::ArrowDown);
        assert_eq!(p.app.slides.picked, Some(1));
        key(&mut p, Key::Escape);
        assert!(!egui::Popup::is_any_open(&p.ctx));
        key(&mut p, Key::ArrowUp);
        assert_eq!(p.app.slides.picked, Some(0));
    }
}
