//! Folienmodus: Folienleiste links (Folien anlegen, umbenennen, ordnen, Tiefe, löschen) und die
//! Befehle des Registers „Folien“. Die Folien selbst verwaltet der Kern (`slide.*`).

use super::icons::Icon;
use super::ribbon::Tok;
use super::syslook::{pane_button, pane_button_if};
use super::*;
use egui::{RichText, Ui};
use mindfrei_core::slides;
use serde_json::Value as Json;

/// Zustand der Folienleiste.
#[derive(Default)]
pub struct SlidePanel {
    pub open: bool,
    /// Folie, deren Titel gerade umbenannt wird (Index in der Liste) und der Text
    pub rename: Option<(usize, String)>,
    pub focus_rename: bool,
}

/// Tiefen, die eine Folie zeigen kann (Wert, Beschriftung).
const LEVELS: [(Option<u32>, &str); 5] = [(None, "Alle Ebenen"), (Some(0), "Nur das Thema"), (Some(1), "1 Ebene"), (Some(2), "2 Ebenen"), (Some(3), "3 Ebenen")];

impl Mindfrei {
    pub(super) fn run_slides(&mut self, id: &str) -> bool {
        match id {
            "slide.add" => {
                let sel = self.s.sel;
                if self.exec("slide.add", json!({"id": sel})).is_some() {
                    self.slides.open = true;
                }
            }
            "slide.auto" => {
                if self.exec("slide.auto", json!({})).is_some() {
                    self.slides.open = true;
                }
            }
            "slide.clear" => {
                self.exec("slide.clear", json!({}));
            }
            "view.slides" => self.slides.open = !self.slides.open,
            _ => return false,
        }
        true
    }

    /// Indizes der eigenen Folien, die gezeigt werden (Thema gibt es noch); ohne eigene Folien
    /// die automatische Folge 0, 1, 2 …
    fn slide_indices(&self) -> Vec<usize> {
        let own = slides::slides(&self.s.map);
        if own.is_empty() {
            (0..slides::shown(&self.s.map).len()).collect()
        } else {
            own.iter().enumerate().filter(|(_, s)| slides::node_of(&self.s.map, &s.node).is_some()).map(|(i, _)| i).collect()
        }
    }

    /// Folienleiste: Liste der Folien mit Werkzeugen.
    pub(super) fn slide_panel(&mut self, ui: &mut Ui, k: &Tok) {
        let list = slides::shown(&self.s.map);
        let own = !slides::slides(&self.s.map).is_empty();
        let idx = self.slide_indices();
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::i18n::tr("Folien")).strong().size(15.0));
            ui.label(RichText::new(format!("{}", list.len())).color(k.dim));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pane_button(ui, Icon::Close, "").tip_icon(crate::i18n::tr("Folienleiste schließen")).clicked() {
                    self.slides.open = false;
                }
            });
        });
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
        let sel_slide = slides::slide_of(&self.s.map, &list, self.s.sel);
        let mut action: Option<(&str, Json)> = None;
        let mut present_at = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - 40.0).show(ui, |ui| {
            for (i, sl) in list.iter().enumerate() {
                let Some(&own_i) = idx.get(i) else { continue };
                let on = sel_slide == Some(i);
                let frame = egui::Frame::new()
                    .fill(if on { k.accent_soft } else { k.card })
                    .stroke(Stroke::new(1.0, k.border))
                    .corner_radius(6)
                    .inner_margin(egui::Margin::symmetric(8, 6));
                frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}", i + 1)).color(k.dim).size(12.0));
                        let renaming = self.slides.rename.as_ref().is_some_and(|(r, _)| *r == i);
                        if renaming {
                            let mut done = false;
                            if let Some((_, text)) = self.slides.rename.as_mut() {
                                let r = ui.add(egui::TextEdit::singleline(text).desired_width(150.0));
                                if self.slides.focus_rename {
                                    r.request_focus();
                                    self.slides.focus_rename = false;
                                }
                                if r.lost_focus() {
                                    done = true;
                                }
                            }
                            if done {
                                if let Some((_, text)) = self.slides.rename.take() {
                                    if !ui.input(|i| i.key_pressed(Key::Escape)) {
                                        action = Some(("slide.set", json!({"index": own_i, "title": text})));
                                    }
                                }
                            }
                        } else {
                            let r = ui.add(egui::Label::new(RichText::new(&sl.title).strong()).truncate().sense(Sense::click()));
                            if r.clicked() {
                                self.s.sel = sl.node;
                                self.center_on = Some(sl.node);
                                self.multi.clear();
                            }
                            if r.double_clicked() {
                                self.slides.rename = Some((i, sl.title.clone()));
                                self.slides.focus_rename = true;
                            }
                            r.tip(crate::i18n::tr("Klick zeigt das Thema, Doppelklick benennt um"));
                        }
                    });
                    ui.horizontal(|ui| {
                        let cur = LEVELS.iter().find(|(l, _)| *l == sl.levels).map_or("Alle Ebenen", |(_, n)| n);
                        crate::app::syslook::combo(("slide_levels", i)).width(110.0).selected_text(crate::i18n::tr(cur)).show_ui(ui, |ui| {
                            for (l, name) in LEVELS {
                                if ui.selectable_label(sl.levels == l, crate::i18n::tr(name)).clicked() {
                                    action = Some(("slide.set", json!({"index": own_i, "levels": l})));
                                }
                            }
                        });
                        if pane_button_if(ui, i > 0, Icon::Up, "").tip_icon(crate::i18n::tr("Folie nach vorn")).clicked() {
                            action = Some(("slide.move", json!({"index": own_i, "to": idx[i - 1]})));
                        }
                        if pane_button_if(ui, i + 1 < list.len(), Icon::Down, "").tip_icon(crate::i18n::tr("Folie nach hinten")).clicked() {
                            action = Some(("slide.move", json!({"index": own_i, "to": idx[i + 1]})));
                        }
                        if pane_button(ui, Icon::Present, "").tip_icon(crate::i18n::tr("Präsentation ab dieser Folie")).clicked() {
                            present_at = Some(i);
                        }
                        if pane_button(ui, Icon::Delete, "").tip_icon(crate::i18n::tr("Folie löschen")).clicked() {
                            action = Some(("slide.remove", json!({"index": own_i})));
                        }
                    });
                });
                ui.add_space(4.0);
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
        ui.horizontal(|ui| {
            if pane_button_if(ui, own, Icon::Delete, crate::i18n::tr("Alle löschen")).tip(crate::i18n::tr("Eigene Folien löschen, zurück zur automatischen Folge")).clicked() {
                self.run("slide.clear");
            }
            if pane_button(ui, Icon::Present, crate::i18n::tr("Präsentation")).tip(crate::i18n::tr("Folien im Vollbild zeigen (F5)")).clicked() {
                self.run("view.present");
            }
        });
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
}
