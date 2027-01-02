//! Gruppen des Menübands: Inhalt, Name am unteren Rand, kleiner Pfeil und Trennlinie. Ist das
//! Fenster zu schmal, steht eine Gruppe verkleinert oder als eine Schaltfläche da (siehe `shrink`).

use super::*;

thread_local! {
    /// Gruppen, deren Inhalt in den Gruppennamen darunter ragt (für Tests).
    static TOO_TALL: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Namen der Gruppen, die seit dem letzten Aufruf zu hoch gezeichnet wurden.
#[cfg(test)]
pub fn take_too_tall() -> Vec<String> {
    TOO_TALL.with(|t| std::mem::take(&mut *t.borrow_mut()))
}

/// Befehl hinter dem kleinen Pfeil und sein Infotext
pub(in crate::app) type Launch<'a> = (&'a str, &'a str, Gate);

/// Eine Gruppe mit Namen am unteren Rand und Trennlinie rechts.
pub(in crate::app) fn group(ui: &mut Ui, k: &Tok, name: &str, add: impl FnOnce(&mut Ui)) {
    group_with(ui, k, name, None, add);
}

/// Wie `group`, mit dem kleinen Pfeil rechts unten (Startprogramm für das Dialogfeld in Office).
/// `launch`: Befehl, den er ausführt, und sein Infotext; gibt `true` zurück, wenn er geklickt wurde.
pub(in crate::app) fn group_launch(ui: &mut Ui, k: &Tok, name: &str, launch: Launch, add: impl FnOnce(&mut Ui)) -> bool {
    group_with(ui, k, name, Some(launch), add)
}

/// Breite des kleinen Pfeils rechts unten in der Gruppe
const LAUNCH: f32 = 15.0;

/// Name einer Gruppe in der Sprache der Oberfläche
pub(super) fn group_name(key: &str) -> &str {
    crate::i18n::trc("Gruppe", key)
}

fn group_with(ui: &mut Ui, k: &Tok, name: &str, launch: Option<Launch>, add: impl FnOnce(&mut Ui)) -> bool {
    let x0 = ui.cursor().min.x;
    let top = ui.cursor().min.y;
    let level = begin_group(ui, name);
    let clicked = if level == Level::Button { folded_group(ui, k, name, |ui| body(ui, k, name, launch, add)) } else { body(ui, k, name, launch, add) };
    ui.add_space(6.0);
    let x = ui.cursor().min.x;
    ui.painter().line_segment([pos2(x, top + 4.0), pos2(x, top + BIG_H + 19.0)], Stroke::new(1.0, k.border));
    ui.add_space(7.0);
    end_group(ui, name, level, ui.cursor().min.x - x0);
    clicked
}

/// Inhalt und Name einer Gruppe; `true`, wenn der kleine Pfeil geklickt wurde.
fn body(ui: &mut Ui, k: &Tok, key: &str, launch: Option<Launch>, add: impl FnOnce(&mut Ui)) -> bool {
    let name = group_name(key);
    let top = ui.cursor().min.y;
    let inner = ui.allocate_ui_with_layout(vec2(0.0, BIG_H + 2.0), Layout::left_to_right(Align::Min), |ui| {
        ui.set_min_height(BIG_H + 2.0);
        ui.spacing_mut().item_spacing = vec2(2.0, 1.0);
        add(ui);
    });
    let font = FontId::proportional(11.5);
    let mut r = inner.response.rect;
    let label_y = top + BIG_H + 13.0;
    let size = ui.painter().layout_no_wrap(name.to_string(), font.clone(), k.dim).size();
    // der Inhalt muss über dem Gruppennamen enden
    if r.bottom() > label_y - size.y / 2.0 - 1.0 {
        TOO_TALL.with(|t| t.borrow_mut().push(name.to_string()));
    }
    // der Name bleibt mittig, der Pfeil braucht rechts (und links gleich viel) Platz
    let need = size.x + 8.0 + if launch.is_some() { 2.0 * LAUNCH } else { 0.0 };
    if r.width() < need {
        ui.add_space(need - r.width());
        r.max.x = r.min.x + need;
    }
    ui.painter().text(pos2(r.center().x, label_y), Align2::CENTER_CENTER, name, font, k.dim);
    let arrow = Rect::from_center_size(pos2(r.right() - LAUNCH / 2.0 + 3.0, label_y), vec2(LAUNCH, LAUNCH));
    if let Some((id, ..)) = &launch {
        quick::named(ui, id, arrow);
        if let Some(label) = crate::app::chrome::label_of(id) {
            keytips::register(ui.ctx(), crate::i18n::tr(label), arrow);
        }
    }
    let clicked = launch.is_some_and(|(_, tip, gate)| launcher(ui, k, arrow, name, tip, &gate));
    if clicked {
        command_done();
    }
    clicked
}

/// Der kleine Pfeil: Winkel links oben, Pfeil nach rechts unten – wie in Word.
fn launcher(ui: &Ui, k: &Tok, r: Rect, group: &str, tip: &str, gate: &Gate) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(("launcher", group)), Sense::click());
    paint_fill(ui, r, 3.0, &resp, k, false, gate.open());
    // wie in Word: geht das Fenster gerade nicht, ist der Pfeil blass und sagt, warum
    let c = match (gate.open(), resp.hovered()) {
        (false, _) => k.dim.gamma_multiply(0.5),
        (true, true) => k.text,
        (true, false) => k.dim,
    };
    let s = Stroke::new(1.0, c);
    let p = ui.painter();
    let o = r.center() - vec2(4.0, 4.0);
    p.line_segment([o, o + vec2(5.0, 0.0)], s);
    p.line_segment([o, o + vec2(0.0, 5.0)], s);
    p.line_segment([o + vec2(3.0, 3.0), o + vec2(8.0, 8.0)], s);
    p.line_segment([o + vec2(8.0, 4.0), o + vec2(8.0, 8.0)], s);
    p.line_segment([o + vec2(4.0, 8.0), o + vec2(8.0, 8.0)], s);
    let open = gate.open();
    crate::app::syslook::explain(resp, gate, Some(group_name(group).to_string()), crate::i18n::tr(tip), true).clicked() && open
}
