//! Wer mit dem Tabulator durch Fenster, Menüband und Leisten geht, sieht wie in Word immer, wo er steht:
//! ein Rahmen um das Bedienelement, und Rollflächen holen es ins Bild. Was nur mit der Maus geht (Ränder
//! und Griffe zum Ziehen), ist kein Halt: `Sense::DRAG` statt `Sense::drag()`.

use super::*;
use egui::{containers::scroll_area::ScrollAreaOutput, FocusDirection, ScrollArea};

fn jumped() -> egui::Id {
    egui::Id::unique("pj_focus_jumped")
}

/// Eine Taste setzt den Fokus selbst, etwa F6: Der Rahmen zeigt ihn wie nach dem Tabulator.
pub(super) fn jump(ctx: &egui::Context, to: egui::Id) {
    ctx.memory_mut(|m| m.request_focus(to));
    ctx.data_mut(|d| d.insert_temp(jumped(), to));
}

/// Das mit der Tastatur angesteuerte Element; nach einem Klick keins.
fn by_key(ctx: &egui::Context) -> Option<egui::Id> {
    let (id, via) = ctx.memory(|m| (m.focused(), m.focused_via()));
    let id = id?;
    (via.is_some_and(|d| d != FocusDirection::None) || ctx.data(|d| d.get_temp(jumped())) == Some(id)).then_some(id)
}

/// Rahmen um das angesteuerte Element. Eingabefelder zeigen es selbst, Menüs tönen ihren Eintrag.
pub(super) fn ring(ctx: &egui::Context, k: &ribbon::Tok) {
    let Some(id) = by_key(ctx) else { return };
    if ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
        return;
    }
    let Some(w) = ctx.viewport(|v| v.this_pass.widgets.get(id).copied()) else { return };
    let (screen, r) = (ctx.content_rect(), w.interact_rect);
    // die Arbeitsfläche zeigt ihre Auswahl
    if !r.is_positive() || (r.width() > screen.width() * 0.5 && r.height() > screen.height() * 0.5) {
        return;
    }
    let color = if cfg!(target_os = "macos") { k.accent } else { k.text };
    ctx.layer_painter(w.layer_id).rect_stroke(r.expand(2.0).intersect(screen), 5.0, Stroke::new(2.0, color), egui::StrokeKind::Inside);
}

pub(super) trait Follow {
    /// Wie `show`; dazu rollt, was der Tabulator außerhalb des Sichtbaren ansteuert, ins Bild.
    fn follow<R>(self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> ScrollAreaOutput<R>;
}

impl Follow for ScrollArea {
    fn follow<R>(self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> ScrollAreaOutput<R> {
        self.show(ui, |ui| reveal(ui, add))
    }
}

/// Inhalt einer Rollfläche, für `show_rows`: Was der Tabulator darin gerade angesteuert hat, rollt ins Bild.
pub(super) fn reveal<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let (ctx, layer) = (ui.ctx().clone(), ui.layer_id());
    let before = ctx.viewport(|v| v.this_pass.widgets.get_layer(layer).count());
    let out = add(ui);
    if let Some(id) = by_key(&ctx).filter(|id| !ctx.memory(|m| m.had_focus_last_frame(*id))) {
        // nur was hier hineingehört, nicht die Leiste darunter
        if let Some(r) = ctx.viewport(|v| v.this_pass.widgets.get_layer(layer).skip(before).find(|w| w.id == id).map(|w| w.rect)) {
            ui.scroll_to_rect(r.expand(4.0), None);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Der Tabulator führt nie an eine Stelle, die man nicht sieht: Rollflächen holen sie herein.
    /// Alle Flächen: `SURFACE=alle`.
    #[test]
    fn tab_always_shows_where_it_is() {
        let only = std::env::var("SURFACE").unwrap_or_default();
        let few = ["Alle Designs", "Normblätter", "Seitenleiste Punkt", "Weitere Befehle"];
        let list: Vec<_> = surfaces::SURFACES.iter().filter(|(n, _)| if only.is_empty() { few.contains(n) } else { only == "alle" || n.contains(&only) }).collect();
        assert!(!list.is_empty());
        let failed: std::sync::Mutex<Vec<String>> = Default::default();
        shots::each(&list, |(name, setup)| {
            let mut p = surfaces::start(*setup);
            p.size = vec2(1300.0, 760.0);
            p.still();
            let mut seen = Vec::new();
            for _ in 0..if only.is_empty() { 60 } else { 160 } {
                p.frame(vec![egui::Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
                p.frames(vec![], 14);
                let Some(id) = by_key(&p.ctx) else { continue };
                if seen.contains(&id) {
                    break;
                }
                seen.push(id);
                let Some(w) = p.ctx.viewport(|v| v.prev_pass.widgets.get(id).copied()) else { continue };
                let tall = w.rect.height() > 200.0;
                let shown = w.interact_rect.is_positive() && (tall || w.interact_rect.height() > w.rect.height() * 0.7);
                if !shown {
                    failed.lock().unwrap().push(format!("{name}: {:?} zu sehen {:?} {id:?}", w.rect, w.interact_rect));
                }
            }
        });
        let failed = failed.into_inner().unwrap();
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }

    /// Nach einem Klick stört kein Rahmen, nach dem Tabulator steht genau einer da.
    #[test]
    fn the_frame_is_only_for_the_keyboard() {
        let mut p = surfaces::start(|p| p.app.run("dialog.font"));
        let frames = |p: &buttons::Probe| {
            let color = if cfg!(target_os = "macos") { ribbon::Tok::of(p.app.theme()).accent } else { ribbon::Tok::of(p.app.theme()).text };
            p.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Rect(r) if r.stroke == Stroke::new(2.0, color) && r.fill == Color32::TRANSPARENT)).count()
        };
        p.frames(vec![], 5);
        assert_eq!(frames(&p), 0);
        let mut most = 0;
        for _ in 0..12 {
            p.frame(vec![egui::Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
            p.frames(vec![], 3);
            most = most.max(frames(&p));
        }
        assert_eq!(most, 1);
        p.frames(vec![egui::Event::PointerMoved(pos2(5.0, 500.0))], 2);
        for pressed in [true, false] {
            p.frame(vec![egui::Event::PointerButton { pos: pos2(5.0, 500.0), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
        }
        p.frames(vec![], 3);
        assert_eq!(frames(&p), 0);
    }
}
