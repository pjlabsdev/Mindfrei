//! Bereich „Regeln“: Aussehen nach Bedingung, etwa überfällige Aufgaben rot. Die oberste Regel hat Vorrang.

use super::*;
use crate::app::colors_ui::{ColorTarget, MenuOpts};
use crate::app::icons::Icon;
use crate::app::ribbon::{small, Tok};
use crate::app::syslook::{self, pane_button_if, pane_menu, pane_title, pane_toggle_icon, SysUi as _};
use egui::{RichText, Ui};
use mindfrei_core::rules::Rule;

#[derive(Default)]
pub(in crate::app) struct Editor {
    /// aufgeklappte Regel und ihr Entwurf; ohne Nummer ist sie noch neu
    open: Option<(Option<usize>, Rule)>,
    /// So stand die aufgeklappte Regel in der Mindmap, als der Entwurf entstand
    base: Option<Rule>,
}

const INCOMPLETE: &str = "Eine Regel braucht eine Bedingung und ein Aussehen";

fn name_of(r: &Rule) -> String {
    if r.name.is_empty() { tr("Regel ohne Namen").into() } else { crate::i18n::tr_dyn(&r.name) }
}

impl Mindfrei {
    fn put_rules(&mut self, all: &[Rule]) -> bool {
        self.commit_edit();
        self.exec("rules.set", json!({"rules": all})).is_some()
    }

    pub(super) fn rules_pane(&mut self, ui: &mut Ui, k: &Tok, e: &mut Editor) -> bool {
        let mut all = rules::of(&self.s.map);
        let closed = pane_title(ui, "Regeln", (!all.is_empty()).then_some(all.len()), "Regeln schließen", |_, _| {});
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Regeln ändern das Aussehen passender Punkte von selbst, etwa überfällige Aufgaben rot. Die oberste Regel hat Vorrang.")).size(12.0).color(k.dim));
        ui.add_space(6.0);
        let b = pane_menu(ui, tr("Neue Regel"));
        syslook::popup(&b).show(|ui| {
            for (_, r) in rules::presets() {
                let there = all.iter().any(|x| x.when == r.when && x.look == r.look);
                if ui.button_if(gate(!there, "Diese Regel gibt es schon"), tr(&r.name)).clicked() {
                    all.push(r);
                    self.put_rules(&all);
                    ui.close();
                }
            }
            ui.separator();
            let now = filter::of(&self.s.map);
            if ui.button_if(gate(now.is_some(), NO_FILTER), tr("Aus dem Filter")).clicked() {
                e.open = Some((None, Rule { when: now.unwrap_or_default(), ..Default::default() }));
                ui.close();
            }
            if ui.button(tr("Eigene Regel")).clicked() {
                e.open = Some((None, Rule::default()));
                ui.close();
            }
        });
        ui.add_space(6.0);
        let ch = filter::choices(&self.s.map);
        let day = crate::model::today_day();
        egui::ScrollArea::vertical().auto_shrink([false, false]).follow(ui, |ui| {
            if let Some((None, mut draft)) = e.open.take_if(|o| o.0.is_none()) {
                ui.label(RichText::new(tr("Neue Regel")).strong());
                self.rule_editor(ui, k, "neu", &mut draft, &ch);
                ui.add_space(6.0);
                let (mut done, mut drop) = (false, false);
                ui.horizontal(|ui| {
                    let ok = gate(!draft.when.is_empty() && !draft.look.is_empty(), INCOMPLETE);
                    done = pane_button_if(ui, ok, None, tr("Hinzufügen"), "").clicked();
                    drop = syslook::pane_button(ui, None, tr("Verwerfen")).clicked();
                });
                ui.separator();
                if done {
                    all.insert(0, draft.clone());
                    done = self.put_rules(&all);
                }
                if !done && !drop {
                    e.open = Some((None, draft));
                }
            }
            let mut change: Option<Vec<Rule>> = None;
            for (i, r) in all.iter().enumerate() {
                let is_open = matches!(&e.open, Some((Some(j), _)) if *j == i);
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        let mut on = !r.off;
                        if ui.sys_checkbox(&mut on, "").accessible_name(name_of(r)).means(|| trf("Regel „{}“", &[&name_of(r)])).changed() {
                            let mut v = all.clone();
                            v[i].off = !on;
                            change = Some(v);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if small(ui, k, Icon::Delete, "", "Regel löschen", false, true).clicked() {
                                let mut v = all.clone();
                                v.remove(i);
                                e.open = None;
                                change = Some(v);
                            }
                            if small(ui, k, Icon::Down, "", "Regel nach unten", false, gate(i + 1 < all.len(), "Die Regel steht schon ganz unten")).clicked() {
                                let mut v = all.clone();
                                v.swap(i, i + 1);
                                e.open = None;
                                change = Some(v);
                            }
                            if small(ui, k, Icon::Up, "", "Regel nach oben", false, gate(i > 0, "Die Regel steht schon ganz oben")).clicked() {
                                let mut v = all.clone();
                                v.swap(i, i - 1);
                                e.open = None;
                                change = Some(v);
                            }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                let n = rules::hits(&self.s.map, r, day).len();
                                let t = RichText::new(format!("{} ({n})", name_of(r)));
                                let t = if r.off { t.color(k.dim) } else { t };
                                if ui.add(egui::Button::selectable(is_open, t).truncate()).tip(tr("Regel ansehen und ändern")).clicked() {
                                    e.open = (!is_open).then(|| (Some(i), r.clone()));
                                }
                            });
                        });
                    });
                    if let Some((Some(j), mut draft)) = e.open.take_if(|o| o.0 == Some(i)) {
                        // anders als beim Aufklappen (Kästchen, Rückgängig, andere Datei): Die Mindmap gilt, nicht der Entwurf
                        if e.base.as_ref() != Some(r) {
                            draft = r.clone();
                            e.base = Some(r.clone());
                        }
                        egui::Frame::new().inner_margin(egui::Margin { left: 12, ..Default::default() }).show(ui, |ui| {
                            let edited = self.rule_editor(ui, k, "offen", &mut draft, &ch);
                            if draft.when.is_empty() || draft.look.is_empty() {
                                ui.label(RichText::new(tr(INCOMPLETE)).color(k.dim));
                            } else if edited {
                                let mut v = all.clone();
                                v[i] = draft.clone();
                                change = Some(v);
                            }
                        });
                        e.open = Some((Some(j), draft));
                        ui.separator();
                    }
                });
            }
            if let Some(v) = change {
                self.put_rules(&v);
            }
        });
        closed
    }

    fn rule_editor(&mut self, ui: &mut Ui, k: &Tok, salt: &str, r: &mut Rule, ch: &filter::Choices) -> bool {
        let mut changed = false;
        ui.label(tr("Name:"));
        let id = egui::Id::unique(("pj_rule_name", salt));
        let mut shown = crate::i18n::tr_dyn(&r.name);
        if condition::settled_field(ui, id, &mut shown, tr("Regel ohne Namen")) {
            r.name = shown;
            changed = true;
        }
        ui.add_space(6.0);
        ui.label(RichText::new(tr("Aussehen")).strong());
        // eine Farbe aus dem Farbmenü landet im nächsten Bild hier
        if let Some((what, c)) = self.data.rule_color.take() {
            match what {
                "fill" => r.look.fill = c,
                "text" => r.look.text = c,
                _ => r.look.branch = c,
            }
            changed = true;
        }
        let plain = MenuOpts { auto: Some("Wie am Punkt"), ..Default::default() };
        for (what, label, cur) in [("fill", "Füllung", r.look.fill.clone()), ("text", "Schrift", r.look.text.clone()), ("branch", "Ast", r.look.branch.clone())] {
            let shown = cur.as_deref().and_then(parse_hex).unwrap_or(Color32::TRANSPARENT);
            self.color_field(ui, label, ColorTarget::Rule(what), cur.as_deref(), shown, plain);
        }
        ui.horizontal(|ui| {
            for (icon, tip, on) in [(Icon::Bold, "Fett", &mut r.look.bold), (Icon::Italic, "Kursiv", &mut r.look.italic), (Icon::Strike, "Durchgestrichen", &mut r.look.strike)] {
                if pane_toggle_icon(ui, *on, icon).tip_icon(tr(tip)).clicked() {
                    *on = !*on;
                    changed = true;
                }
            }
            let label = r.look.icon.as_deref().map_or(tr("Symbol").to_string(), ribbon::icon_label);
            let b = pane_menu(ui, &label);
            syslook::popup(&b).show(|ui| {
                if ui.button(tr("Kein Symbol")).clicked() {
                    r.look.icon = None;
                    changed = true;
                    ui.close();
                }
                egui::ScrollArea::vertical().max_height(320.0).follow(ui, |ui| {
                    for g in mindfrei_core::model::ICON_GROUPS {
                        syslook::menu_head(ui, tr(g.title));
                        syslook::menu_body(ui, |ui| {
                            for row in g.icons.chunks(9) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    for (name, _) in row {
                                        let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                                        if resp.hovered() || r.look.icon.as_deref() == Some(name) {
                                            ui.painter().rect_filled(rect, 4.0, k.hover);
                                        }
                                        draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, name, rect.center(), 15.0);
                                        if resp.tip_icon(ribbon::icon_label(name)).clicked() {
                                            r.look.icon = Some(name.to_string());
                                            changed = true;
                                            ui.close();
                                        }
                                    }
                                });
                            }
                        });
                    }
                });
            });
        });
        changed |= ui.sys_checkbox(&mut r.below, tr("Auch alle Unterpunkte")).changed();
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Gilt für Punkte")).strong());
        ui.add_space(2.0);
        changed | condition::editor(ui, k, salt, &mut r.when, ch)
    }
}
