//! Ein Thread als Karte wie in Word: Bild mit Anfangsbuchstaben, Name, Zeit, Text, Antworten,
//! darunter das Feld „Antworten“. Dieselbe Karte steht im Kommentarbereich und neben dem Punkt.

use super::draft::Slot;
use super::*;
use crate::app::icons::{self, Icon};
use crate::app::inspector::land;
use crate::app::ribbon::{small, Tok};
use crate::app::syslook::{gate, icon_item, pane_button, popup, Gated as _, Tips as _};
use crate::i18n::{tr, trf};
use egui::{Label, RichText, Sense, TextEdit, Ui};
use mindfrei_core::comments::{Comment, Thread};

/// Was ein Klick auf einer Karte auslöst; ausgeführt wird es nach dem Zeichnen.
#[derive(Clone, Copy)]
pub enum Act {
    Pick(NodeId, usize),
    Post(NodeId, Slot),
    Cancel(NodeId, Slot),
    Edit(NodeId, usize),
    Resolve(NodeId, usize, bool),
    Remove(NodeId, usize),
}

/// Zeichnet Karten; alles, was dafür aus der App gebraucht wird.
pub struct Cards<'a> {
    pub review: &'a mut Review,
    pub map: &'a Map,
    pub author: String,
    pub k: Tok,
    /// erster Kommentar des gewählten Threads
    pub active: Option<(NodeId, usize)>,
    pub act: Option<Act>,
}

/// Farben der Namensbilder; weiße Schrift ist auf allen zu lesen.
const FACES: [u32; 8] = [0x1E6FD9, 0xA4373A, 0x2E7D4F, 0x8A3D9B, 0xA85A00, 0x0B7285, 0x5C5FC4, 0xB0306A];

fn initials(name: &str) -> String {
    let mut words = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric()));
    let first = words.next();
    first.into_iter().chain(words.next_back()).flat_map(char::to_uppercase).collect()
}

/// Farbe eines Verfassers: sein Namensbild und die Linie zum Punkt.
fn face_color(name: &str) -> Color32 {
    let sum = name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let c = FACES[(sum ^ (sum >> 13)) as usize % FACES.len()];
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn face(ui: &mut Ui, name: &str, size: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().circle_filled(r.center(), size / 2.0, face_color(name));
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, initials(name), FontId::proportional(size * 0.42), Color32::WHITE);
}

fn bold(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(FontId::new(size, draw::ui_bold())).color(color)
}

impl Cards<'_> {
    /// Karte um `add`; ein Klick neben die Bedienelemente wählt sie aus.
    fn frame(&mut self, ui: &mut Ui, id: NodeId, salt: Slot, on: bool, add: impl FnOnce(&mut Self, &mut Ui)) -> egui::Response {
        let k = self.k;
        let look = egui::UiBuilder::new().id_salt(("pj_card", id, salt)).sense(Sense::click());
        ui.scope_builder(look, |ui| {
            let hot = ui.response().hovered() || self.review.over == Some(id);
            let (fill, edge) = if on { (k.card, k.accent) } else if hot { (k.hover, k.input_border) } else { (k.card, k.border) };
            egui::Frame::new().fill(fill).stroke(Stroke::new(1.0, edge)).corner_radius(6).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                add(self, ui);
            });
        })
        .response
        .means(|| trf("Kommentar an Punkt {}", &[&id]))
    }

    /// Karte merken, damit die Arbeitsfläche sie mit ihrem Punkt verbindet.
    fn link(&mut self, ui: &Ui, card: Rect, id: NodeId, author: &str, strong: bool) {
        let seen = ui.clip_rect().intersect(card);
        if seen.height() > 8.0 {
            let y = (card.top() + 20.0).clamp(seen.top() + 4.0, seen.bottom() - 4.0);
            self.review.links.push(links::Link { id, from: pos2(card.left(), y), color: face_color(author), strong });
        }
    }

    pub fn thread(&mut self, ui: &mut Ui, t: &Thread) {
        let on = self.active == Some((t.id, t.index));
        let r = self.frame(ui, t.id, Slot::Reply(t.index), on, |c, ui| {
            if t.resolved() && !on {
                return c.folded(ui, t);
            }
            let hot = on || ui.response().contains_pointer();
            for (i, x) in t.entries.iter().enumerate() {
                c.entry(ui, t, t.index + i, x, hot);
                ui.add_space(2.0);
            }
            if t.resolved() {
                ui.horizontal(|ui| {
                    c.resolved_mark(ui);
                    if pane_button(ui, Icon::Undo, tr("Erneut öffnen")).clicked() {
                        c.act = Some(Act::Resolve(t.id, t.index, false));
                    }
                });
            } else if on || c.review.draft(t.id, Slot::Reply(t.index)).is_some() {
                c.field(ui, t.id, Slot::Reply(t.index), "Antworten");
            }
        });
        let strong = on || r.contains_pointer() || self.review.over == Some(t.id);
        // aufgelöste Threads sind erledigt: Linie nur auf Nachfrage
        if strong || !t.resolved() {
            self.link(ui, r.rect, t.id, t.entries.first().map_or("", |c| &c.author), strong);
        }
        if on && std::mem::take(&mut self.review.scroll) {
            ui.scroll_to_rect_animation(r.rect, None, egui::style::ScrollAnimation::none());
        }
        if r.clicked() && !on {
            self.act = Some(Act::Pick(t.id, t.index));
        }
    }

    fn resolved_mark(&self, ui: &mut Ui) {
        let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        icons::paint(ui.painter(), r, Icon::CommentResolve, self.k.dim, self.k.accent);
        ui.add(Label::new(RichText::new(tr("Aufgelöst")).size(12.0).color(self.k.dim)).selectable(false));
    }

    fn date(&self, ui: &mut Ui, date: &str) {
        if !date.is_empty() {
            ui.add(Label::new(RichText::new(crate::i18n::date(date)).size(11.5).color(self.k.dim)).truncate().selectable(false));
        }
    }

    /// Aufgelöster Thread: drei Zeilen, bis man ihn anklickt.
    fn folded(&self, ui: &mut Ui, t: &Thread) {
        let Some(c) = t.entries.first() else { return };
        ui.horizontal(|ui| {
            self.resolved_mark(ui);
            ui.add(Label::new(bold(&c.author, 12.0, self.k.dim)).truncate().selectable(false));
        });
        self.date(ui, &c.date);
        ui.add(Label::new(RichText::new(c.text.lines().next().unwrap_or("")).color(self.k.dim)).truncate().selectable(false));
    }

    /// Ein Kommentar oder eine Antwort, Antworten eingerückt.
    fn entry(&mut self, ui: &mut Ui, t: &Thread, index: usize, c: &Comment, hot: bool) {
        let k = self.k;
        let root = index == t.index;
        let color = if t.resolved() { k.dim } else { k.text };
        ui.horizontal_top(|ui| {
            if !root {
                ui.add_space(14.0);
            }
            face(ui, &c.author, if root { 24.0 } else { 20.0 });
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    self.tools(ui, t, index, hot);
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(Label::new(bold(&c.author, 13.0, color)).truncate().selectable(false)));
                });
                self.date(ui, &c.date);
                ui.add_space(3.0);
                if self.review.draft(t.id, Slot::Edit(index)).is_some() && !t.resolved() {
                    self.field(ui, t.id, Slot::Edit(index), "Kommentar schreiben …");
                } else {
                    // lässt sich markieren und kopieren; ein Klick wählt wie sonst die Karte
                    let r = ui.add(Label::new(RichText::new(&c.text).size(13.0).color(color)).wrap().selectable(true)).means(|| trf("Kommentar an Punkt {}", &[&t.id]));
                    if r.dragged() || r.double_clicked() || r.triple_clicked() {
                        self.review.marked = true;
                    }
                    if r.clicked() && self.active != Some((t.id, t.index)) {
                        self.act = Some(Act::Pick(t.id, t.index));
                    }
                }
            });
        });
    }

    /// Rechts oben: Auflösen und Löschen stehen am Kommentar immer da, alles andere erscheint an der
    /// gewählten Karte und unter dem Zeiger (`hot`).
    fn tools(&mut self, ui: &mut Ui, t: &Thread, index: usize, hot: bool) {
        let k = self.k;
        let (id, root, closed) = (t.id, index == t.index, t.resolved());
        if !root && !hot {
            return;
        }
        let delete = if root { "Thread löschen" } else { "Antwort löschen" };
        let more = small(ui, &k, Icon::More, "", "Weitere Befehle", false, true);
        popup(&more).show(|ui| {
            let mut item = |ui: &mut Ui, icon, label, ok, act| {
                if icon_item(ui, icon, label, gate(ok, gates::THREAD_CLOSED)).clicked() {
                    self.act = Some(act);
                    ui.close();
                }
            };
            item(ui, Icon::Edit, "Kommentar bearbeiten", !closed, Act::Edit(id, index));
            if root && closed {
                item(ui, Icon::Undo, "Erneut öffnen", true, Act::Resolve(id, index, false));
            } else if root {
                item(ui, Icon::CommentResolve, "Thread auflösen", true, Act::Resolve(id, index, true));
            }
            item(ui, Icon::CommentDelete, delete, true, Act::Remove(id, index));
        });
        if small(ui, &k, Icon::Delete, "", delete, false, true).clicked() {
            self.act = Some(Act::Remove(id, index));
        }
        if root && !closed && small(ui, &k, Icon::CommentResolve, "", "Thread auflösen", false, true).clicked() {
            self.act = Some(Act::Resolve(id, index, true));
        }
        if !closed && hot && small(ui, &k, Icon::Edit, "", "Kommentar bearbeiten", false, true).clicked() {
            self.act = Some(Act::Edit(id, index));
        }
    }

    /// Karte für einen neuen Kommentar.
    pub fn new_comment(&mut self, ui: &mut Ui, id: NodeId) {
        let author = self.author.clone();
        let r = self.frame(ui, id, Slot::New, true, |c, ui| {
            ui.horizontal(|ui| {
                face(ui, &author, 24.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.add(Label::new(bold(&author, 13.0, c.k.text)).truncate().selectable(false));
                    // noch nicht abgeschickt: sieht sonst aus wie ein fertiger Kommentar
                    let now = crate::i18n::date(&content_ui::local_now());
                    ui.add(Label::new(RichText::new(format!("{} · {now}", tr("Entwurf"))).size(11.5).color(c.k.dim)).truncate().selectable(false));
                });
            });
            c.field(ui, id, Slot::New, "Kommentar schreiben …");
        });
        self.link(ui, r.rect, id, &author, true);
    }

    /// Textfeld mit „Kommentieren“ (oder „Antworten“, „Speichern“) und „Abbrechen“; ⌘Enter sendet, Esc verlässt es.
    fn field(&mut self, ui: &mut Ui, id: NodeId, slot: Slot, hint: &str) {
        let key = egui::Id::unique(("pj_comment", id, slot));
        let mut text = self.review.draft(id, slot).unwrap_or_default().to_string();
        let focus = self.review.focus.take_if(|f| *f == (id, slot)).is_some();
        let send = ui.memory(|m| m.has_focus(key)) && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
        let rows = if slot == Slot::New { 3 } else { 1 };
        let r = ui.add(TextEdit::multiline(&mut text).id(key).desired_rows(rows).hint_text(tr(hint)).desired_width(f32::INFINITY));
        land(ui, &r, focus, 40.0);
        let blank = text.trim().is_empty();
        if r.changed() {
            if blank && matches!(slot, Slot::Reply(_)) {
                self.review.drop_draft(id, slot);
            } else {
                self.review.set_draft(self.map, id, slot, text);
            }
        }
        if send && !blank {
            self.act = Some(Act::Post(id, slot));
        } else if r.lost_focus() && blank {
            self.act = Some(Act::Cancel(id, slot));
        }
        if blank && matches!(slot, Slot::Reply(_)) {
            return;
        }
        let k = self.k;
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = match slot {
                Slot::New => "Kommentieren",
                Slot::Reply(_) => "Antworten",
                Slot::Edit(_) => "Speichern",
            };
            let (fill, fg) = if blank { (k.card, k.disabled) } else { (k.accent, k.on_accent) };
            let send = egui::Button::new(RichText::new(tr(label)).size(13.0).color(fg)).fill(fill).min_size(vec2(0.0, 24.0));
            let r = ui.add_gated(gate(!blank, "Zuerst den Kommentar schreiben"), label, send);
            if if blank { r } else { r.tip(crate::app::settings::keys(tr("Senden (⌘Enter)"))) }.clicked() {
                self.act = Some(Act::Post(id, slot));
            }
            if pane_button(ui, None, tr("Abbrechen")).clicked() {
                self.act = Some(Act::Cancel(id, slot));
            }
        });
    }
}
