//! Zeichnen der Symbolleiste: in der Titelleiste oder als eigene Zeile unter dem Menüband.

use super::*;

const BTN: f32 = 32.0;
const BTN_H: f32 = 30.0;
const GAP: f32 = 3.0;
const SWITCH: f32 = 36.0;
const ARROW: f32 = 12.0;
/// Felder für Schriftart und Schriftgröße
const FONT_W: f32 = 142.0;
const SIZE_W: f32 = 58.0;

/// Breite eines Eintrags samt Abstand; `text` misst eine Beschriftung.
fn width(id: &str, labels: bool, autosave_text: bool, text: &dyn Fn(&str) -> f32) -> f32 {
    let label = |id: &str| text(&name_of(id)) + 6.0;
    GAP + match id {
        SEP => 9.0,
        "file.autosave" => SWITCH + 8.0 + if autosave_text { text(crate::i18n::tr("AutoSpeichern")) + 6.0 } else { 0.0 },
        // mit Pfeil für die Rückgängig-Liste
        "edit.undo" => BTN + GAP + 18.0 + if labels { label(id) } else { 0.0 },
        "menu.font" | "menu.mapFont" => FONT_W,
        "menu.fontSize" => SIZE_W,
        _ if id.starts_with("menu.") => BTN + ARROW + if labels { label(id) } else { 0.0 },
        "file.recent" => BTN + ARROW + if labels { label(id) } else { 0.0 },
        _ => BTN + if labels { label(id) } else { 0.0 },
    }
}

/// Wie viele Einträge in `avail` passen; der Rest kommt hinter »  (Platz dafür schon abgezogen).
pub(super) fn fitting(widths: &[f32], avail: f32) -> usize {
    if widths.iter().sum::<f32>() <= avail {
        return widths.len();
    }
    let mut x = BTN + GAP;
    for (i, w) in widths.iter().enumerate() {
        x += w;
        if x > avail {
            return i;
        }
    }
    widths.len()
}

/// Breite, die die ganze Symbolleiste samt „⋯“ in der Titelleiste gern hätte.
pub fn title_width(app: &Mindfrei, autosave_text: bool, text: &dyn Fn(&str) -> f32) -> f32 {
    if app.quick.hidden || app.quick.below {
        return 0.0;
    }
    app.quick.items.iter().map(|i| width(i, false, autosave_text, text)).sum::<f32>() + BTN + GAP
}

/// Zeichnet die Einträge und „⋯“ in höchstens `avail` Breite.
pub fn show(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, avail: f32, labels: bool, autosave_text: bool) {
    let items = app.quick.items.clone();
    let widths: Vec<f32> = {
        let p = ui.painter().clone();
        let text = |t: &str| p.layout_no_wrap(t.to_string(), FontId::proportional(13.0), k.text).size().x;
        items.iter().map(|i| width(i, labels, autosave_text, &text)).collect()
    };
    let n = fitting(&widths, avail - BTN - GAP);
    ui.spacing_mut().item_spacing.x = GAP;
    for (i, id) in items.iter().enumerate().take(n) {
        ui.push_id(("quick", i), |ui| item(app, ui, k, i, id, labels, autosave_text));
    }
    if n < items.len() {
        let more = icon_btn(ui, k, Icon::Next, k.dim, None, "Weitere Steuerelemente");
        syslook::popup(&more).show(|ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (i, id) in items.iter().enumerate().skip(n) {
                    ui.push_id(("quick", i), |ui| item(app, ui, k, i, id, false, false));
                }
            });
        });
    }
    let dots = icon_btn(ui, k, Icon::More, k.dim, None, "Symbolleiste für den Schnellzugriff anpassen");
    syslook::popup(&dots).show(|ui| customize_menu(app, ui));
}

/// Zeile unter dem Menüband („Unter dem Menüband anzeigen“).
pub fn below_bar(app: &mut Mindfrei, root: &mut Ui) {
    if !app.quick.below || app.quick.hidden {
        return;
    }
    let k = Tok::of(app.theme());
    egui::Panel::top("quick_below")
        .exact_size(36.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(k.window).inner_margin(egui::Margin { left: 12, right: 12, top: 0, bottom: 6 }))
        .show(root, |ui| {
            let w = ui.available_width();
            let labels = app.quick.labels;
            ui.horizontal_centered(|ui| show(app, ui, &k, w, labels, true));
        });
}

fn icon_btn(ui: &mut Ui, k: &Tok, icon: Icon, color: Color32, label: Option<&str>, tip: &str) -> egui::Response {
    let font = FontId::proportional(13.0);
    let lw = label.map_or(0.0, |l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), color).size().x + 6.0);
    let (r, resp) = ui.allocate_exact_size(vec2(BTN + lw, BTN_H), Sense::click());
    ribbon::paint_fill(ui, r, 4.0, &resp, k, false, true);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + BTN / 2.0, r.center().y), vec2(19.0, 19.0)), icon, color, color);
    if let Some(l) = label {
        ui.painter().text(pos2(r.left() + BTN - 1.0, r.center().y), Align2::LEFT_CENTER, l, font, color);
    }
    if label.is_some() { resp.tip(keys(tip)) } else { resp.tip_icon(keys(tip)) }
}

/// Knopf eines Befehls mit seinem Symbol
fn command_btn(ui: &mut Ui, k: &Tok, id: &str, gate: &Gate, label: Option<&str>) -> egui::Response {
    let color = if gate.open() { k.dim } else { k.disabled };
    let resp = blank_btn(ui, k, color, label, 0.0);
    paint_command(ui.painter(), icon_rect(resp.rect), id, color, color);
    let t = tip(id);
    let t = if t.is_empty() { name_of(id) } else { keys(t) };
    syslook::explain(resp, gate, Some(name_of(id)), &t, label.is_none())
}

fn icon_rect(r: Rect) -> Rect {
    Rect::from_center_size(pos2(r.left() + BTN / 2.0, r.center().y), vec2(20.0, 20.0))
}

/// Fläche und Beschriftung eines Knopfs, `extra` = Platz rechts (Winkel)
fn blank_btn(ui: &mut Ui, k: &Tok, color: Color32, label: Option<&str>, extra: f32) -> egui::Response {
    let font = FontId::proportional(13.0);
    let lw = label.map_or(0.0, |l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), color).size().x + 6.0);
    let (r, resp) = ui.allocate_exact_size(vec2(BTN + lw + extra, BTN_H), Sense::click());
    ribbon::paint_fill(ui, r, 4.0, &resp, k, false, true);
    if let Some(l) = label {
        ui.painter().text(pos2(r.left() + BTN - 1.0, r.center().y), Align2::LEFT_CENTER, l, font, color);
    }
    resp
}

/// Knopf mit Winkel, der ein Menü des Menübands öffnet
pub(super) fn menu_btn(ui: &mut Ui, k: &Tok, id: &str, label: Option<&str>, tip: &str, on: bool, gate: &Gate) -> egui::Response {
    let color = if gate.open() { k.dim } else { k.disabled };
    let bg = ui.painter().add(egui::Shape::Noop);
    let resp = blank_btn(ui, k, color, label, ARROW);
    if on {
        ui.painter().set(bg, egui::Shape::rect_filled(resp.rect, 4.0, k.pressed));
    }
    paint_command(ui.painter(), icon_rect(resp.rect), id, color, color);
    syslook::chevron(ui.painter(), pos2(resp.rect.right() - 9.0, resp.rect.center().y), color);
    let tip = if tip.is_empty() { name_of(id) } else { keys(crate::i18n::tr(tip)) };
    syslook::explain(resp, gate, Some(name_of(id)), &tip, label.is_none())
}

/// Hinweis eines Befehls mit Tastenkürzel, wo es eins gibt (deutscher Schlüssel)
fn tip(id: &str) -> &'static str {
    match id {
        "file.save" => "Speichern (⌘S)",
        "edit.undo" => "Rückgängig (⌘Z)",
        "edit.redo" => "Wiederholen (⇧⌘Z)",
        "edit.copy" => "Kopieren (⌘C) – auch als Text für andere Programme",
        "edit.cut" => "Ausschneiden (⌘X)",
        "node.bold" => "Fett (⌘B)",
        "node.italic" => "Kursiv (⌘I)",
        "node.underline" => "Unterstrichen (⌘U)",
        "file.backstage" => "Startseite",
        _ => "",
    }
}

fn item(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, index: usize, id: &str, labels: bool, autosave_text: bool) {
    if id == SEP {
        let (r, resp) = ui.allocate_exact_size(vec2(9.0, BTN_H), Sense::click());
        ui.painter().line_segment([pos2(r.center().x, r.top() + 6.0), pos2(r.center().x, r.bottom() - 6.0)], Stroke::new(1.0, k.input_border));
        egui::Popup::context_menu(&resp).show(|ui| item_menu(app, ui, index));
        return;
    }
    if id == "file.autosave" {
        let resp = autosave_switch(app, ui, k, autosave_text);
        egui::Popup::context_menu(&resp).show(|ui| item_menu(app, ui, index));
        return;
    }
    let (on, gate) = (app.command_on(id), app.gate(id));
    let label = labels.then(|| name_of(id));
    let label = label.as_deref();
    if id.starts_with("menu.") {
        let r = ui.scope(|ui| if gate.open() { show_menu(app, ui, k, id, label) } else { drop(menu_btn(ui, k, id, label, "", false, &gate)) }).response;
        // Felder und Menüs behalten ihren Linksklick; der Rechtsklick zählt auf der ganzen Fläche
        let open = ui.input(|i| i.pointer.secondary_clicked() && i.pointer.interact_pos().is_some_and(|p| r.rect.contains(p)));
        egui::Popup::from_response(&r).id(r.id.with("anpassen")).open_memory(open.then_some(egui::SetOpenCommand::Bool(true))).at_pointer_fixed().kind(egui::PopupKind::Menu).layout(egui::Layout::top_down_justified(egui::Align::Min)).show(|ui| item_menu(app, ui, index));
        return;
    }
    if id == "file.recent" {
        recent_button(app, ui, k, index, label, &gate);
        return;
    }
    let bg = ui.painter().add(egui::Shape::Noop);
    let resp = command_btn(ui, k, id, &gate, label);
    if on {
        ui.painter().set(bg, egui::Shape::rect_filled(resp.rect, 4.0, k.pressed));
    }
    if resp.clicked() && gate.open() {
        app.run(id);
    }
    egui::Popup::context_menu(&resp).show(|ui| item_menu(app, ui, index));
    if id == "edit.undo" {
        undo_list(app, ui, k);
    }
}

/// „Zuletzt geöffnete Mindmaps“: der ganze Knopf klappt die Liste auf.
fn recent_button(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, index: usize, label: Option<&str>, gate: &Gate) {
    let id = "file.recent";
    let color = if gate.open() { k.dim } else { k.disabled };
    let font = FontId::proportional(13.0);
    let lw = label.map_or(0.0, |l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), color).size().x + 6.0);
    let (r, resp) = ui.allocate_exact_size(vec2(BTN + lw + ARROW, BTN_H), Sense::click());
    ribbon::paint_fill(ui, r, 4.0, &resp, k, false, true);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + BTN / 2.0, r.center().y), vec2(19.0, 19.0)), icon_of(id), color, color);
    if let Some(l) = label {
        ui.painter().text(pos2(r.left() + BTN - 1.0, r.center().y), Align2::LEFT_CENTER, l, font, color);
    }
    syslook::chevron(ui.painter(), pos2(r.right() - 10.0, r.center().y), color);
    let resp = syslook::explain(resp, gate, Some(name_of(id)), &name_of(id), label.is_none());
    let resp = resp.accessible_name(name_of(id));
    if gate.open() {
        syslook::popup(&resp).show(|ui| app.recent_menu(ui));
    }
    // eigene Kennung, sonst schließt das Kontextmenü die Liste im selben Bild wieder
    egui::Popup::context_menu(&resp).id(resp.id.with("anpassen")).show(|ui| item_menu(app, ui, index));
}

/// Kleiner Pfeil neben Rückgängig: mehrere Schritte auf einmal zurücknehmen.
fn undo_list(app: &mut Mindfrei, ui: &mut Ui, k: &Tok) {
    let (r, list) = ui.allocate_exact_size(vec2(18.0, BTN_H), Sense::click());
    ribbon::paint_fill(ui, r, 4.0, &list, k, false, true);
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(10.0, 10.0)), Icon::Chevron, k.dim, k.dim);
    let list = list.tip_icon(crate::i18n::tr("Rückgängig-Liste"));
    syslook::popup(&list).show(|ui| {
        if app.s.undo.is_empty() {
            ui.label(crate::i18n::tr("Kann nicht rückgängig machen"));
        }
        let labels: Vec<String> = app.s.undo.labels().take(20).map(String::from).collect();
        for (i, l) in labels.iter().enumerate() {
            if ui.button(crate::i18n::trf("{} rückgängig", &[&crate::i18n::tr_dyn(l)])).clicked() {
                for _ in 0..=i {
                    app.undo();
                }
            }
        }
    });
}

/// Schalter „AutoSpeichern“ wie in Word, mit oder ohne Beschriftung.
fn autosave_switch(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, text: bool) -> egui::Response {
    if text {
        ui.label(RichText::new(crate::i18n::tr("AutoSpeichern")).size(13.0).color(k.dim));
        ui.add_space(3.0);
    }
    let on = app.autosave;
    let (r, resp) = ui.allocate_exact_size(vec2(SWITCH, 20.0), Sense::click());
    ui.painter().rect_filled(r, 10.0, if on { k.accent } else { Color32::TRANSPARENT });
    ui.painter().rect_stroke(r, 10.0, Stroke::new(1.2, if on { k.accent } else { k.dim }), StrokeKind::Inside);
    let knob = if on { pos2(r.right() - 10.0, r.center().y) } else { pos2(r.left() + 10.0, r.center().y) };
    ui.painter().circle_filled(knob, 6.5, if on { k.on_accent } else { k.dim });
    let resp = resp.tip(crate::i18n::tr("AutoSpeichern: nach jeder Änderung speichern (Mindmaps mit Datei)"));
    if resp.clicked() {
        app.run("file.autosave");
        app.status = crate::i18n::tr(if app.autosave { "AutoSpeichern ist an" } else { "AutoSpeichern ist aus" }).into();
    }
    ui.add_space(5.0);
    resp
}
