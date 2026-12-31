//! Fenster des Registers „Daten“: Summen, Wert, Reihe, Ansichten, Vorlage, Eigenschaften, Kennwort zum Ändern.

use super::sources::{SourceDlg, Zotero};
use super::*;
use crate::app::dialog::{self, Dialog, Role};
use crate::app::syslook::{self, SysUi as _};
use egui::{RichText, TextEdit, Ui};
use mindfrei_core::props::{self, DocProps, FIELDS};
use mindfrei_core::rollup::{Sum, HOWS};
use mindfrei_core::series;

pub(super) enum Dlg {
    Sums(Vec<Sum>),
    Value { ids: Vec<NodeId>, name: String, value: Option<String> },
    Series { ids: Vec<NodeId>, count: usize },
    /// Name der neuen Ansicht oder der, die ihn bekommt
    ViewName { old: Option<String>, name: String, error: Option<String> },
    Views { renamed: Option<String> },
    Template { name: String, error: Option<String> },
    DropTemplate(String),
    DropDesign(String),
    Properties(Box<DocProps>),
    Guard { pw: String, again: String },
    Unlock { pw: String, error: Option<String> },
    Source(Box<SourceDlg>),
    Zotero(Zotero),
}

/// Diese Fenster öffnet auch der Kern, wenn einem Befehl die Angaben fehlen.
impl Mindfrei {
    pub(in crate::app) fn open_data_dialog(&mut self, name: &str) -> bool {
        self.commit_edit();
        self.data.dlg = Some(match name {
            "properties" => Dlg::Properties(Box::new(DocProps::of(&self.s.map))),
            "modifyPassword" => Dlg::Guard { pw: String::new(), again: String::new() },
            "unlock" => Dlg::Unlock { pw: String::new(), error: None },
            "sources" => {
                self.import_sources();
                return true;
            }
            "template" => Dlg::Template { name: DocProps::title_of(&self.s.map).chars().take(60).collect(), error: None },
            _ => return false,
        });
        true
    }

    pub(super) fn open_sums(&mut self) {
        self.commit_edit();
        let mut v = rollup::of(&self.s.map);
        if v.is_empty() {
            let known = filter::choices(&self.s.map).numbers;
            v.push(Sum { name: known.into_iter().max_by_key(|n| n.1).map(|n| n.0).unwrap_or_default(), ..Default::default() });
        }
        self.data.dlg = Some(Dlg::Sums(v));
    }

    pub(super) fn open_value(&mut self) {
        self.commit_edit();
        let ids = self.targets();
        // der erste Name, der an diesem Punkt oder in der Map schon vorkommt
        let names = filter::choices(&self.s.map).numbers;
        let name = rollup::of(&self.s.map).into_iter().map(|s| s.name).chain(names.into_iter().map(|x| x.0)).find(|x| !x.is_empty()).unwrap_or_else(|| tr("Kosten").into());
        let value = self.shared_value(&ids, &name);
        self.data.dlg = Some(Dlg::Value { ids, name, value });
    }

    /// Der Wert der Punkte; `None`, wenn sie sich unterscheiden: Das Feld bleibt leer, und „OK“ lässt
    /// ihnen ihre Werte, solange niemand etwas eingibt.
    fn shared_value(&self, ids: &[NodeId], name: &str) -> Option<String> {
        let mut all = ids.iter().map(|&i| self.s.map.nodes[i].attr(name).unwrap_or_default());
        let first = all.next().unwrap_or_default();
        all.all(|v| v == first).then(|| first.to_string())
    }

    pub(super) fn open_series(&mut self) {
        self.commit_edit();
        let ids = self.targets();
        if let Err(e) = series::preview(&self.s, &ids, 1) {
            return self.refuse(Some("Reihe fortsetzen"), &e);
        }
        self.data.dlg = Some(Dlg::Series { ids, count: 3 });
    }

    pub(super) fn open_view_name(&mut self, old: Option<String>) {
        self.commit_edit();
        let all = saved::of(&self.s.map);
        let free = (1..).map(|i| trf("Ansicht {}", &[&i])).find(|n| !all.iter().any(|v| v.name == *n)).unwrap_or_default();
        self.data.dlg = Some(Dlg::ViewName { name: old.clone().unwrap_or(free), old, error: None });
    }

    pub(in crate::app) fn data_windows(&mut self, ctx: &egui::Context) {
        let Some(d) = self.data.dlg.take() else { return };
        let keep = match d {
            Dlg::Sums(v) => self.sums_window(ctx, v),
            Dlg::Value { ids, name, value } => self.value_window(ctx, ids, name, value),
            Dlg::Series { ids, count } => self.series_window(ctx, ids, count),
            Dlg::ViewName { old, name, error } => self.view_name_window(ctx, old, name, error),
            Dlg::Views { renamed } => self.views_window(ctx, renamed),
            Dlg::Template { name, error } => self.template_window(ctx, name, error),
            Dlg::DropTemplate(n) => self.drop_template_window(ctx, n),
            Dlg::DropDesign(n) => self.drop_design_window(ctx, n),
            Dlg::Properties(p) => self.properties_window(ctx, p),
            Dlg::Guard { pw, again } => self.guard_window(ctx, pw, again),
            Dlg::Unlock { pw, error } => self.unlock_window(ctx, pw, error),
            Dlg::Source(d) => self.source_window(ctx, d),
            Dlg::Zotero(z) => self.zotero_window(ctx, z),
        };
        // ein Knopf darin kann schon das nächste Fenster geöffnet haben
        if self.data.dlg.is_none() {
            self.data.dlg = keep;
        }
    }

    fn sums_window(&mut self, ctx: &egui::Context, mut v: Vec<Sum>) -> Option<Dlg> {
        let names: Vec<String> = filter::choices(&self.s.map).numbers.into_iter().map(|n| n.0).collect();
        let r = Dialog::new(tr("Zahlen hochrechnen"))
            .id("summen")
            .width(500.0)
            .button("OK", Role::Default)
            .button("Abbrechen", Role::Cancel)
            .button_if("Alle entfernen", Role::Aside, self.gate("sums.clear"))
            .show(ctx, |ui| {
                dialog::hint(ui, tr("An jedem Ast steht, was seine Unterpunkte zusammen ergeben. Die Zahlen kommen aus einem Wert der Punkte oder stehen am Ende ihres Texts, etwa „Miete 800 €“."));
                ui.add_space(8.0);
                let w = dialog::label_width(ui, &["Zahl:", "Rechenart:", "Einheit:"]);
                let mut gone = None;
                let several = v.len() > 1;
                for (i, s) in v.iter_mut().enumerate() {
                    ui.push_id(i, |ui| {
                        if i > 0 {
                            ui.separator();
                        }
                        syslook::field_row(ui, |ui| {
                            syslook::field_label(ui, w, tr("Zahl:"));
                            let shown = if s.name.is_empty() { tr("Zahl im Text").to_string() } else { s.name.clone() };
                            syslook::combo("name").width(230.0).truncate().selected_text(shown).show_ui(ui, |ui| {
                                ui.selectable_value(&mut s.name, String::new(), tr("Zahl im Text"));
                                for n in &names {
                                    ui.selectable_value(&mut s.name, n.clone(), n);
                                }
                            });
                            if several && ui.button(tr("Entfernen")).clicked() {
                                gone = Some(i);
                            }
                        });
                        syslook::field_row(ui, |ui| {
                            syslook::field_label(ui, w, tr("Rechenart:"));
                            let shown = HOWS.iter().find(|h| h.0 == s.how).map_or("", |h| tr(h.2));
                            syslook::combo("how").width(150.0).selected_text(shown).show_ui(ui, |ui| {
                                for h in HOWS {
                                    ui.selectable_value(&mut s.how, h.0, tr(h.2));
                                }
                            });
                            ui.label(tr("Einheit:"));
                            ui.add(TextEdit::singleline(&mut s.unit).desired_width(70.0).char_limit(12).hint_text("€"));
                        });
                        ui.sys_checkbox(&mut s.only_branches, tr("Nur an Punkten mit Unterpunkten zeigen"));
                    });
                }
                if let Some(i) = gone {
                    v.remove(i);
                }
                ui.add_space(6.0);
                if ui.button_if(gate(v.len() < 8, "Höchstens acht Zahlen"), tr("Weitere Zahl")).clicked() {
                    let name = names.iter().find(|n| !v.iter().any(|s| s.name == **n)).cloned().unwrap_or_default();
                    v.push(Sum { name, ..Default::default() });
                }
            });
        if r.is("OK") {
            self.exec("sums.set", json!({"sums": v}));
            return None;
        }
        if r.is("Alle entfernen") {
            self.exec("sums.clear", json!({}));
            return None;
        }
        (!r.cancel).then_some(Dlg::Sums(v))
    }

    fn value_window(&mut self, ctx: &egui::Context, ids: Vec<NodeId>, mut name: String, mut value: Option<String>) -> Option<Dlg> {
        let names: Vec<String> = filter::choices(&self.s.map).numbers.into_iter().map(|n| n.0).collect();
        let title = if ids.len() > 1 { trf("Wert für {} Punkte", &[&ids.len()]) } else { tr("Wert eintragen").to_string() };
        let ready = gate(!name.trim().is_empty(), "Zuerst einen Namen eingeben, etwa „Kosten“");
        let r = Dialog::new(title).id("wert").width(360.0).button_if("OK", Role::Default, ready).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            let w = dialog::label_width(ui, &["Name:", "Wert:"]);
            syslook::field_row(ui, |ui| {
                syslook::field_label(ui, w, tr("Name:"));
                let mut changed = ui.add(TextEdit::singleline(&mut name).desired_width(170.0).char_limit(60)).changed();
                if !names.is_empty() {
                    let b = ui.button("▾").means(|| tr("Vorhandene Namen").into());
                    syslook::popup(&b).show(|ui| {
                        for n in &names {
                            if ui.button(n).clicked() {
                                name.clone_from(n);
                                changed = true;
                                ui.close();
                            }
                        }
                    });
                }
                if changed {
                    // ein neuer Name behält, was schon eingegeben ist
                    let own = self.shared_value(&ids, name.trim());
                    if own.as_deref() != Some("") {
                        value = own;
                    }
                }
            });
            syslook::field_row(ui, |ui| {
                syslook::field_label(ui, w, tr("Wert:"));
                let mut text = value.clone().unwrap_or_default();
                let hint = if value.is_some() { "" } else { tr("verschieden") };
                let f = ui.add(TextEdit::singleline(&mut text).hint_text(hint).desired_width(170.0).char_limit(200));
                if f.changed() {
                    value = Some(text);
                }
                dialog::first_field(ui, &f);
            });
            ui.add_space(4.0);
            dialog::hint(ui, tr("Leer entfernt den Wert. Als Summe am Ast erscheint er mit „Hochrechnen“."));
        });
        if r.is("OK") {
            if let Some(value) = value {
                let v = Some(value.trim()).filter(|v| !v.is_empty());
                self.exec_for(&ids, "node.attribute", json!({"name": name.trim(), "value": v}));
            }
            return None;
        }
        (!r.cancel).then_some(Dlg::Value { ids, name, value })
    }

    fn series_window(&mut self, ctx: &egui::Context, ids: Vec<NodeId>, mut count: usize) -> Option<Dlg> {
        let r = Dialog::new(tr("Reihe fortsetzen")).id("reihe").width(360.0).button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            let w = dialog::label_width(ui, &["Anzahl:"]);
            syslook::field_row(ui, |ui| {
                syslook::field_label(ui, w, tr("Anzahl:"));
                syslook::spin(ui, &mut count, 1..=series::MAX_COUNT, 1.0, 80.0, |d| d);
            });
            ui.add_space(6.0);
            ui.label(tr("Es kommen dazu:"));
            let texts = series::preview(&self.s, &ids, count).map(|t| t.1).unwrap_or_default();
            egui::ScrollArea::vertical().max_height(180.0).auto_shrink([false, true]).follow(ui, |ui| {
                for t in &texts {
                    ui.label(RichText::new(t).strong());
                }
            });
        });
        if r.is("OK") {
            if let Some(v) = self.exec("edit.series", json!({"ids": ids, "count": count})) {
                self.multi.clear();
                self.center_on = Some(self.s.sel);
                self.status = crate::i18n::trn(v["ids"].as_array().map_or(0, Vec::len), "1 Punkt angefügt", "{} Punkte angefügt");
            }
            return None;
        }
        (!r.cancel).then_some(Dlg::Series { ids, count })
    }

    fn view_name_window(&mut self, ctx: &egui::Context, old: Option<String>, mut name: String, mut error: Option<String>) -> Option<Dlg> {
        let title = tr(if old.is_some() { "Ansicht umbenennen" } else { "Ansicht speichern" });
        let there = saved::of(&self.s.map).iter().any(|v| v.name.to_lowercase() == name.trim().to_lowercase());
        let r = Dialog::new(title).id("ansicht").width(380.0).button_if("OK", Role::Default, gate(!name.trim().is_empty(), "Zuerst einen Namen eingeben")).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            if old.is_none() {
                dialog::hint(ui, tr("Hält Zoom, Ausschnitt, eingeklappte Äste, Fokus und Filter fest."));
                ui.add_space(6.0);
            }
            name_row(ui, &mut name);
            if there && old.is_none() {
                ui.label(tr("Die Ansicht gibt es schon. „OK“ ersetzt sie."));
            }
            show_error(ui, &error);
        });
        if r.is("OK") {
            let done = match &old {
                Some(o) => self.s.execute("view.rename", json!({"name": o, "newName": name.trim()})),
                None => {
                    let c = -self.pan / self.zoom;
                    self.s.execute("view.save", json!({"name": name.trim(), "zoom": self.zoom, "x": c.x, "y": c.y, "focus": self.view_root, "overwrite": there}))
                }
            };
            match done {
                Ok(_) if old.is_some() => return Some(Dlg::Views { renamed: None }),
                Ok(_) => {
                    self.status = trf("Ansicht „{}“ gespeichert", &[&name.trim()]);
                    return None;
                }
                Err(e) => error = Some(e),
            }
        }
        (!r.cancel).then_some(Dlg::ViewName { old, name, error })
    }

    fn views_window(&mut self, ctx: &egui::Context, renamed: Option<String>) -> Option<Dlg> {
        let all = saved::of(&self.s.map);
        let mut act: Option<(&str, String)> = None;
        let r = Dialog::new(tr("Ansichten")).id("ansichten").width(440.0).button("Schließen", Role::Default).show(ctx, |ui| {
            if all.is_empty() {
                ui.label(tr("Es ist noch keine Ansicht gespeichert."));
            }
            egui::ScrollArea::vertical().max_height(320.0).follow(ui, |ui| {
                for v in &all {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            for b in ["Löschen", "Umbenennen", "Anzeigen"] {
                                if ui.button(tr(b)).means(|| format!("{}: {}", tr(b), v.name)).clicked() {
                                    act = Some((b, v.name.clone()));
                                }
                            }
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(&v.name).truncate()));
                        });
                    });
                }
            });
        });
        match act {
            Some(("Löschen", n)) => {
                self.exec("view.remove", json!({"name": n}));
            }
            Some(("Umbenennen", n)) => {
                self.open_view_name(Some(n));
                return None;
            }
            Some((_, n)) => {
                self.show_view(&n);
                return None;
            }
            None => {}
        }
        (!r.cancel && r.pressed.is_none()).then_some(Dlg::Views { renamed })
    }

    fn template_window(&mut self, ctx: &egui::Context, mut name: String, mut error: Option<String>) -> Option<Dlg> {
        use mindfrei_core::templates::own;
        let there = own::list().iter().any(|t| t.name.to_lowercase() == name.trim().to_lowercase());
        let r = Dialog::new(tr("Als Vorlage speichern")).id("vorlage").width(400.0).button_if("Speichern", Role::Default, gate(!name.trim().is_empty(), "Zuerst einen Namen eingeben")).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            dialog::hint(ui, tr("Die Mindmap steht danach mit Inhalt und Aussehen unter Datei › Neu."));
            ui.add_space(6.0);
            name_row(ui, &mut name);
            if there {
                ui.label(tr("Die Vorlage gibt es schon. „Speichern“ ersetzt sie."));
            }
            show_error(ui, &error);
        });
        if r.is("Speichern") {
            match self.s.execute("template.save", json!({"name": name.trim(), "overwrite": there})) {
                Ok(v) => {
                    self.status = trf("Vorlage „{}“ gespeichert", &[&v["own"].as_str().unwrap_or_default()]);
                    return None;
                }
                Err(e) => error = Some(e),
            }
        }
        (!r.cancel).then_some(Dlg::Template { name, error })
    }

    pub(in crate::app) fn ask_to_drop_template(&mut self, name: &str) {
        self.data.dlg = Some(Dlg::DropTemplate(name.into()));
    }

    fn drop_template_window(&mut self, ctx: &egui::Context, name: String) -> Option<Dlg> {
        let r = Dialog::new(tr("Vorlage löschen")).id("vorlage_weg").width(360.0).button("Löschen", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            let t = dialog::lead(ui, trf("Die Vorlage „{}“ endgültig löschen?", &[&name]));
            ui.label(t);
        });
        if r.is("Löschen") {
            if let Err(e) = self.s.execute("template.delete", json!({"name": name})) {
                self.failed(&e);
            }
            return None;
        }
        (!r.cancel).then_some(Dlg::DropTemplate(name))
    }

    pub(in crate::app) fn ask_to_drop_design(&mut self, name: &str) {
        self.data.dlg = Some(Dlg::DropDesign(name.into()));
    }

    fn drop_design_window(&mut self, ctx: &egui::Context, name: String) -> Option<Dlg> {
        let r = Dialog::new(tr("Design löschen")).id("design_weg").width(360.0).button("Löschen", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            let t = dialog::lead(ui, trf("Das Design „{}“ endgültig löschen?", &[&name]));
            ui.label(t);
        });
        if r.is("Löschen") {
            self.exec("style.delete", json!({"name": name}));
            return None;
        }
        (!r.cancel).then_some(Dlg::DropDesign(name))
    }

    fn properties_window(&mut self, ctx: &egui::Context, mut p: Box<DocProps>) -> Option<Dlg> {
        let placeholder = self.s.map.nodes[self.s.map.root].text.replace('\n', " ");
        let r = Dialog::new(tr("Dokumenteigenschaften")).id("eigenschaften").width(460.0).button("OK", Role::Default).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
            let labels: Vec<String> = FIELDS.iter().map(|f| format!("{}:", tr(f.1))).collect();
            let w = labels.iter().map(|l| ui.painter().layout_no_wrap(l.clone(), egui::TextStyle::Body.resolve(ui.style()), Color32::PLACEHOLDER).size().x).fold(0.0, f32::max).ceil() + 12.0;
            for ((key, _), label) in FIELDS.iter().zip(&labels) {
                let Some(f) = p.field(key) else { continue };
                syslook::field_row(ui, |ui| {
                    syslook::field_label(ui, w, label);
                    let hint = if *key == "title" { placeholder.as_str() } else { "" };
                    let edit = if *key == "comments" { TextEdit::multiline(f).desired_rows(3) } else { TextEdit::singleline(f) };
                    let r = ui.add(edit.hint_text(hint).desired_width(300.0).char_limit(2000));
                    if *key == "title" {
                        dialog::first_field(ui, &r);
                    }
                });
            }
            ui.add_space(4.0);
            dialog::hint(ui, tr("Diese Angaben stehen auch in exportierten Word-, Excel-, PowerPoint-, PDF- und HTML-Dateien."));
        });
        if r.is("OK") {
            if *p != DocProps::of(&self.s.map) {
                self.exec("file.properties", json!({"title": p.title, "author": p.author, "subject": p.subject, "keywords": p.keywords, "category": p.category, "company": p.company, "comments": p.comments}));
            }
            return None;
        }
        (!r.cancel).then_some(Dlg::Properties(p))
    }

    fn guard_window(&mut self, ctx: &egui::Context, mut pw: String, mut again: String) -> Option<Dlg> {
        let on = props::is_guarded(&self.s.map);
        let ready = gate(!pw.is_empty(), "Zuerst ein Kennwort eingeben").and(pw == again, "Die Kennwörter stimmen nicht überein.");
        let r = Dialog::new(tr("Kennwort zum Ändern"))
            .id("aendern")
            .width(400.0)
            .button_if("OK", Role::Default, ready)
            .button("Abbrechen", Role::Cancel)
            .button_if("Schutz aufheben", Role::Aside, gate(on, "Die Datei hat kein Kennwort zum Ändern"))
            .show(ctx, |ui| {
                dialog::hint(ui, tr("Andere können die Datei öffnen, aber nur mit dem Kennwort unter ihrem Namen speichern. Der Inhalt wird dabei nicht verschlüsselt."));
                ui.add_space(8.0);
                let w = dialog::label_width(ui, &["Kennwort:", "Kennwort bestätigen:"]);
                password_row(ui, w, "Kennwort:", &mut pw, true);
                password_row(ui, w, "Kennwort bestätigen:", &mut again, false);
            });
        if r.is("OK") {
            if self.exec("file.protectChanges", json!({"password": pw})).is_some() {
                self.status = tr("Kennwort zum Ändern gesetzt, es gilt ab dem nächsten Speichern").into();
            }
            return None;
        }
        if r.is("Schutz aufheben") {
            if self.exec("file.protectChanges", json!({"remove": true})).is_some() {
                self.status = tr("Kennwort zum Ändern aufgehoben, wirksam ab dem nächsten Speichern").into();
            }
            return None;
        }
        (!r.cancel).then_some(Dlg::Guard { pw, again })
    }

    fn unlock_window(&mut self, ctx: &egui::Context, mut pw: String, mut error: Option<String>) -> Option<Dlg> {
        let r = Dialog::new(tr("Ändern erlauben")).id("freigeben").width(420.0).button_if("OK", Role::Default, gate(!pw.is_empty(), "Zuerst ein Kennwort eingeben")).button("Abbrechen", Role::Cancel).button("Speichern unter …", Role::Aside).show(ctx, |ui| {
            ui.label(tr("Die Datei ist zum Ändern mit einem Kennwort geschützt. Ohne Kennwort lässt sie sich nur unter anderem Namen speichern."));
            ui.add_space(8.0);
            let w = dialog::label_width(ui, &["Kennwort:"]);
            password_row(ui, w, "Kennwort:", &mut pw, true);
            show_error(ui, &error);
        });
        if r.is("OK") {
            match self.s.execute("file.unlock", json!({"password": pw})) {
                Ok(_) => {
                    self.status = tr("Die Datei lässt sich jetzt ändern und speichern").into();
                    return None;
                }
                Err(e) => {
                    error = Some(e);
                    pw.clear();
                }
            }
        }
        if r.is("Speichern unter …") {
            self.save(true);
            return None;
        }
        (!r.cancel).then_some(Dlg::Unlock { pw, error })
    }
}

fn name_row(ui: &mut Ui, name: &mut String) {
    let w = dialog::label_width(ui, &["Name:"]);
    syslook::field_row(ui, |ui| {
        syslook::field_label(ui, w, tr("Name:"));
        let f = ui.add(TextEdit::singleline(name).desired_width(260.0).char_limit(60));
        dialog::first_field(ui, &f);
    });
}

fn password_row(ui: &mut Ui, w: f32, label: &'static str, pw: &mut String, first: bool) {
    syslook::field_row(ui, |ui| {
        syslook::field_label(ui, w, tr(label));
        let f = ui.add(TextEdit::singleline(pw).password(true).desired_width(200.0));
        if first {
            dialog::first_field(ui, &f);
        }
    });
}

pub(super) fn show_error(ui: &mut Ui, e: &Option<String>) {
    if let Some(e) = e {
        ui.add_space(4.0);
        ui.label(RichText::new(crate::i18n::tr_dyn(e)).color(Color32::from_rgb(0xd1, 0x34, 0x38)));
    }
}
