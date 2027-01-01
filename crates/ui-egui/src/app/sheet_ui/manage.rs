//! „Normblatt-Vorlagen“ verwalten, aufgebaut wie „Vorlagen verwalten“ in Office:
//! Werkzeugleiste mit Suche oben, Navigation links, Galerie mit Blattvorschau in der Mitte,
//! Eigenschaften der gewählten Vorlage rechts. Umbenennen und Löschen fragen in eigenen Fenstern.

use super::super::dialog::{hint, Dialog, Role};
use super::super::icons::Icon;
use super::office::{band, nav_item, sheet_tile, tool_button, tool_separator, warning_icon};
use super::*;
use egui::{RichText, Ui};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Filter {
    All,
    Builtin,
    User,
}

/// Kleines Fenster über der Verwaltung
pub(in crate::app) enum Sub {
    Rename(String),
    Delete,
}

pub(in crate::app) struct Manager {
    list: Vec<SheetTemplate>,
    default: Option<String>,
    sel: Option<String>,
    filter: Filter,
    search: String,
    msg: Option<String>,
    pub(in crate::app) sub: Option<Sub>,
}

enum Act {
    Apply,
    Default,
    Export,
    Import,
    Rename(String),
    Delete,
}

const TILE: egui::Vec2 = egui::vec2(132.0, 118.0);
const BODY_H: f32 = 430.0;
const UNDER_ANOTHER: &str = "Zuerst das Fenster darüber schließen";

impl Manager {
    pub(super) fn new(list: Vec<SheetTemplate>, default: Option<String>, sel: Option<String>) -> Self {
        Manager { list, default, sel, filter: Filter::All, search: String::new(), msg: None, sub: None }
    }

    fn visible(&self, t: &SheetTemplate) -> bool {
        let f = match self.filter {
            Filter::All => true,
            Filter::Builtin => t.builtin,
            Filter::User => !t.builtin,
        };
        let q = self.search.trim().to_lowercase();
        f && (q.is_empty() || template_name(t).to_lowercase().contains(&q) || tr_dyn(&t.description).to_lowercase().contains(&q))
    }

    /// Gibt zurück, ob die Verwaltung offen bleibt.
    pub(super) fn window(&mut self, app: &mut Mindfrei, ctx: &egui::Context) -> bool {
        let k = ribbon::Tok::of(app.theme());
        let ps = app.page_setup();
        let current = self.sel.as_ref().and_then(|s| self.list.iter().find(|t| &t.id == s)).cloned();
        let mut act: Option<Act> = None;

        let blocked = self.sub.is_some();
        let some = || gate(current.is_some(), "Zuerst eine Vorlage anklicken");
        let own = |why| some().and(current.as_ref().is_some_and(|t| !t.builtin), why);
        let is_def = current.as_ref().is_some_and(|t| self.default.as_deref() == Some(t.id.as_str()));
        let r = Dialog::new(tr("Normblatt-Vorlagen")).width(880.0).passive(blocked).button_if("Anwenden", Role::Default, some().and(!blocked, UNDER_ANOTHER)).button_if("Schließen", Role::Cancel, gate(!blocked, UNDER_ANOTHER)).show(ctx, |ui| {
            if blocked {
                // ohne Hinweis: Die Rückfrage darüber will zuerst eine Antwort
                ui.disable();
            }
            // Werkzeugleiste
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if tool_button(ui, &k, Icon::Import, tr("Importieren …"), tr("Vorlagendatei (.normblatt) in die eigenen Vorlagen aufnehmen"), true).clicked() {
                    act = Some(Act::Import);
                }
                if tool_button(ui, &k, Icon::Export, tr("Exportieren …"), tr("Vorlage als Datei speichern, z. B. zum Weitergeben"), some()).clicked() {
                    act = Some(Act::Export);
                }
                tool_separator(ui, &k);
                if tool_button(ui, &k, Icon::Edit, tr("Umbenennen …"), "", own("Nur eigene Vorlagen lassen sich umbenennen")).clicked() {
                    self.sub = current.as_ref().map(|t| Sub::Rename(t.name.clone()));
                }
                if tool_button(ui, &k, Icon::Delete, tr("Löschen"), "", own("Nur eigene Vorlagen lassen sich löschen")).clicked() {
                    self.sub = Some(Sub::Delete);
                }
                tool_separator(ui, &k);
                let label = tr(if is_def { "Standard aufheben" } else { "Als Standard festlegen" });
                if tool_button(ui, &k, Icon::Home, label, tr("Neue Maps bekommen diese Vorlage"), some()).clicked() {
                    act = Some(Act::Default);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(tr("Vorlagen suchen")).desired_width(190.0));
                });
            });
            ui.add_space(4.0);
            let w = ui.available_width();
            let (line, _) = ui.allocate_exact_size(vec2(w, 1.0), Sense::hover());
            ui.painter().rect_filled(line, 0.0, k.border);
            ui.add_space(6.0);

            ui.allocate_ui_with_layout(vec2(880.0, BODY_H), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.set_height(BODY_H);
                // Navigation
                ui.vertical(|ui| {
                    ui.set_width(190.0);
                    let n_b = self.list.iter().filter(|t| t.builtin).count();
                    let n_u = self.list.len() - n_b;
                    for (f, icon, name, n) in [(Filter::All, Icon::Grid, "Alle Vorlagen", self.list.len()), (Filter::Builtin, Icon::Paper, "Mitgeliefert", n_b), (Filter::User, Icon::Save, "Eigene Vorlagen", n_u)] {
                        if nav_item(ui, &k, icon, tr(name), n, self.filter == f).clicked() {
                            self.filter = f;
                        }
                    }
                });
                vline(ui, &k);
                // Galerie
                ui.vertical(|ui| {
                    ui.set_width(426.0);
                    egui::ScrollArea::vertical().id_salt("pj_sheet_gallery").max_height(BODY_H).auto_shrink([false, false]).follow(ui, |ui| {
                        for (head, builtin) in [("Mitgeliefert", true), ("Eigene Vorlagen", false)] {
                            if (builtin && self.filter == Filter::User) || (!builtin && self.filter == Filter::Builtin) {
                                continue;
                            }
                            band(ui, &k, tr(head));
                            ui.add_space(6.0);
                            let items: Vec<&SheetTemplate> = self.list.iter().filter(|t| t.builtin == builtin && self.visible(t)).collect();
                            if items.is_empty() {
                                let empty = if !builtin && self.search.trim().is_empty() { "Noch keine – „Als Vorlage speichern“ oder „Importieren“." } else { "Keine passende Vorlage." };
                                ui.label(RichText::new(tr(empty)).size(12.0).color(k.dim));
                            }
                            for chunk in items.chunks(3) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                                    for t in chunk {
                                        let mut preview = ps.clone();
                                        t.apply(&mut preview);
                                        let selected = self.sel.as_deref() == Some(t.id.as_str());
                                        let is_default = self.default.as_deref() == Some(t.id.as_str());
                                        let resp = sheet_tile(ui, &k, TILE, &template_name(t), selected, (is_default, t.matches(&ps)), |p, r| paint_title_preview(p, r, &preview, &k)).tip(tr_dyn(&t.description));
                                        if resp.clicked() {
                                            self.sel = Some(t.id.clone());
                                            self.msg = None;
                                        }
                                        if resp.double_clicked() {
                                            act = Some(Act::Apply);
                                        }
                                    }
                                });
                                ui.add_space(6.0);
                            }
                            ui.add_space(10.0);
                        }
                    });
                });
                vline(ui, &k);
                // Eigenschaften
                ui.vertical(|ui| {
                    ui.set_width(230.0);
                    details(ui, &k, current.as_ref(), &ps, is_def, self.msg.as_deref());
                });
            });
        });
        // Rückfragen nach der Verwaltung: sie liegen obenauf und bekommen Esc und Eingabetaste
        if let (Some(sub), Some(t)) = (self.sub.as_mut(), current.as_ref()) {
            match sub {
                Sub::Rename(name) => {
                    let ok = !name.trim().is_empty();
                    let r = Dialog::new(tr("Vorlage umbenennen")).above().width(320.0).button_if("OK", Role::Default, gate(ok, gates::NO_NAME)).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
                        ui.label(tr("Neuer Name:"));
                        let e = ui.add(egui::TextEdit::singleline(name).desired_width(320.0));
                        if ui.ctx().memory(|m| m.focused().is_none()) {
                            e.request_focus();
                        }
                    });
                    if r.is("OK") {
                        act = Some(Act::Rename(name.trim().to_string()));
                    }
                    if r.cancel || r.is("OK") {
                        self.sub = None;
                    }
                }
                Sub::Delete => {
                    let r = Dialog::new(tr("Vorlage löschen")).above().width(360.0).button("Ja", Role::Default).button("Nein", Role::Cancel).show(ctx, |ui| {
                        ui.horizontal_top(|ui| {
                            warning_icon(ui);
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.label(crate::i18n::trf("Soll die Vorlage „{}“ endgültig gelöscht werden?", &[&t.name]));
                                hint(ui, tr("Das lässt sich nicht rückgängig machen."));
                            });
                        });
                    });
                    if r.is("Ja") {
                        act = Some(Act::Delete);
                    }
                    if r.cancel || r.is("Ja") {
                        self.sub = None;
                    }
                }
            }
        } else if blocked {
            self.sub = None;
        }

        if !blocked && r.is("Anwenden") {
            act = Some(Act::Apply);
        }
        let mut keep = blocked || !r.cancel;
        let Some(a) = act else { return keep };
        let id = self.sel.clone().unwrap_or_default();
        let res: Result<String, String> = match a {
            Act::Apply => {
                app.commit_tb_edit();
                app.tb_sel = None;
                match app.apply_sheet(&id) {
                    Some(_) => {
                        app.status = crate::i18n::trf("Vorlage angewendet: {}", &[&current.as_ref().map(template_name).unwrap_or_default()]);
                        keep = false;
                        Ok(String::new())
                    }
                    None => Err(app.status.clone()),
                }
            }
            Act::Default => {
                let on = !is_def;
                app.s.execute("sheet.setDefault", json!({"id": if on { json!(id) } else { json!(null) }})).map(|_| tr(if on { "Neue Maps bekommen diese Vorlage." } else { "Neue Maps bekommen keine Vorlage." }).to_string())
            }
            Act::Export => {
                app.export_sheet(Some(&id));
                Ok(app.status.clone())
            }
            Act::Rename(n) => app.s.execute("sheet.rename", json!({"id": id, "name": n})).map(|_| tr("Umbenannt.").to_string()),
            Act::Delete => app.s.execute("sheet.delete", json!({"id": id})).map(|_| {
                self.sel = None;
                tr("Gelöscht.").to_string()
            }),
            Act::Import => match app.import_sheet() {
                Some(new_id) => {
                    self.sel = Some(new_id);
                    self.filter = Filter::All;
                    Ok(app.status.clone())
                }
                None => Ok(String::new()),
            },
        };
        let (l, d) = load();
        self.list = l;
        self.default = d;
        if self.sel.as_ref().is_none_or(|s| !self.list.iter().any(|t| &t.id == s)) {
            self.sel = self.list.first().map(|t| t.id.clone());
        }
        self.msg = Some(res.unwrap_or_else(|e| tr_dyn(&e))).filter(|m| !m.is_empty());
        keep
    }
}

fn vline(ui: &mut Ui, k: &ribbon::Tok) {
    let (r, _) = ui.allocate_exact_size(vec2(13.0, BODY_H), Sense::hover());
    ui.painter().line_segment([pos2(r.center().x, r.top()), pos2(r.center().x, r.bottom())], Stroke::new(1.0, k.separator));
}

/// Rechte Spalte: große Vorschau, Name, Kennzeichen, Beschreibung und Eigenschaften.
fn details(ui: &mut Ui, k: &ribbon::Tok, t: Option<&SheetTemplate>, ps: &crate::page::PageSetup, is_def: bool, msg: Option<&str>) {
    let Some(t) = t else {
        ui.label(RichText::new(tr("Keine Vorlage gewählt.")).color(k.dim));
        return;
    };
    let (rect, _) = ui.allocate_exact_size(vec2(230.0, 165.0), Sense::hover());
    ui.painter().rect_filled(rect, 4.0, k.card);
    let mut preview = ps.clone();
    t.apply(&mut preview);
    paint_sheet_preview(ui.painter(), rect.shrink(6.0), &preview, k);
    ui.add_space(8.0);
    ui.label(RichText::new(template_name(t)).size(15.0).strong().color(k.text));
    let mark = |ui: &mut Ui, glyph: &str, text: &str, c: Color32| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.label(RichText::new(glyph).size(12.0).color(c));
            ui.label(RichText::new(tr(text)).size(12.0).color(c));
        });
    };
    if is_def {
        mark(ui, "★", "Standard für neue Maps", k.link());
    }
    if t.matches(ps) {
        let green = if k.dark { Color32::from_rgb(0x6C, 0xCB, 0x5F) } else { Color32::from_rgb(0x10, 0x7C, 0x10) };
        mark(ui, "✓", "In dieser Map verwendet", green);
    }
    if !t.description.is_empty() {
        ui.add_space(2.0);
        ui.label(RichText::new(tr_dyn(&t.description)).size(12.0).color(k.dim));
    }
    ui.add_space(8.0);
    let yes_no = |b: bool| tr(if b { "Ja" } else { "Nein" }).to_string();
    let mut rows: Vec<(&str, String)> = vec![("Art", tr(if t.builtin { "Mitgeliefert" } else { "Eigene Vorlage" }).to_string()), ("Felder", t.title_block.fields.len().to_string()), ("Größe", format!("{:.0} %", t.title_block.size_pct)), ("Breite", format!("{:.0} mm", t.title_block.box_mm()))];
    match t.frame {
        None => rows.push(("Zeichnungsrahmen", tr("unverändert").to_string())),
        Some(f) => {
            rows.push(("Zeichnungsrahmen", tr(f.kind.name()).to_string()));
            if f.on() {
                rows.push(("Heftrand", yes_no(f.filing)));
            }
            if f.kind == crate::page::FrameKind::Norm {
                rows.push(("Feldeinteilung", yes_no(f.zones)));
            }
        }
    }
    rows.push((
        "Papier",
        match &t.paper {
            None => tr("unverändert").to_string(),
            Some((p, o, _)) => {
                let name = if p == "custom" { tr("Frei").to_string() } else { p.clone() };
                match o {
                    crate::page::Orientation::Portrait => format!("{name}, {}", tr("Hochformat")),
                    crate::page::Orientation::Landscape => format!("{name}, {}", tr("Querformat")),
                    crate::page::Orientation::Auto => name,
                }
            }
        },
    ));
    egui::Grid::new("pj_sheet_props").num_columns(2).spacing(vec2(10.0, 5.0)).show(ui, |ui| {
        for (l, v) in rows {
            ui.label(RichText::new(tr(l)).size(12.0).color(k.dim));
            ui.add(egui::Label::new(RichText::new(v).size(12.0).color(k.text)).wrap());
            ui.end_row();
        }
    });
    if let Some(m) = msg {
        ui.add_space(8.0);
        ui.label(RichText::new(m).size(12.0).color(k.link()));
    }
}
