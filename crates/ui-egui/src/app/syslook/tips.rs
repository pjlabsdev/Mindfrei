//! Infotexte, die erscheinen, wenn die Maus länger über einem Bedienelement steht. Für
//! Schaltflächen mit Text ([`Tips::tip`]) und für reine Symbole ([`Tips::tip_icon`]) getrennt
//! abschaltbar (Datei › Einstellungen › Allgemein).

/// Welche Infotexte erscheinen: (Schaltflächen, Symbole)
#[derive(Clone, Copy)]
struct Shown(bool, bool);

fn id() -> egui::Id {
    egui::Id::unique("pj_tips")
}

/// Einstellung übernehmen (in jedem Bild): Schaltflächen, Symbole, Wartezeit in Sekunden.
pub fn set_tips(ctx: &egui::Context, buttons: bool, icons: bool, delay: f32) {
    ctx.data_mut(|d| d.insert_temp(id(), Shown(buttons, icons)));
    let delay = delay.clamp(0.0, 3.0);
    if ctx.global_style().interaction.tooltip_delay != delay {
        ctx.all_styles_mut(|s| s.interaction.tooltip_delay = delay);
    }
}

fn shown(r: &egui::Response) -> Shown {
    r.ctx.data(|d| d.get_temp(id())).unwrap_or(Shown(true, true))
}

/// Was die Bedienelemente, die in einem Bild gedrückt sind, für das Protokoll über sich sagen.
type Said = (u64, Vec<(egui::Id, String)>);

/// Fragt nach dem Namen von etwas, das der Druck nicht erreicht hat, weil ein Fenster davor es sperrt.
pub fn ask_name(ctx: &egui::Context, of: Option<egui::Id>) {
    ctx.data_mut(|d| d.insert_temp(id().with("ask"), of));
}

fn say(r: &egui::Response, key: egui::Id, text: impl FnOnce() -> String) {
    if !crate::devlog::on() {
        return;
    }
    let asked = || r.ctx.data(|d| d.get_temp::<Option<egui::Id>>(id().with("ask"))).flatten() == Some(r.id);
    if r.clicked() || r.secondary_clicked() || r.is_pointer_button_down_on() || asked() {
        let (frame, text) = (r.ctx.cumulative_frame_nr(), text());
        r.ctx.data_mut(|d| {
            let said = d.get_temp_mut_or_default::<Said>(key);
            if said.0 != frame {
                *said = (frame, Vec::new());
            }
            said.1.push((r.id, text));
        });
    }
}

/// Unter einem Druck können zwei Bedienelemente liegen, eins für den Klick und eins für das Ziehen:
/// `by` sagt, welches gemeint ist; `None` nimmt das letzte.
fn said(ctx: &egui::Context, key: egui::Id, by: Option<egui::Id>) -> Option<String> {
    let frame = ctx.cumulative_frame_nr();
    let mut all = ctx.data(|d| d.get_temp::<Said>(key)).filter(|s| s.0 == frame)?.1;
    let at = by.map_or(all.len().checked_sub(1), |by| all.iter().rposition(|s| s.0 == by))?;
    Some(all.swap_remove(at).1)
}

/// Infotext dessen, was in diesem Bild gedrückt ist: sein Name im Protokoll.
pub fn pressed_tip(ctx: &egui::Context, by: Option<egui::Id>) -> Option<String> {
    said(ctx, id(), by)
}

/// Wie sich das Gedrückte selbst nennt ([`Tips::means`]).
pub fn pressed_name(ctx: &egui::Context, by: Option<egui::Id>) -> Option<String> {
    said(ctx, id().with("name"), by)
}

fn show(r: egui::Response, on: bool, text: String) -> egui::Response {
    say(&r, id(), || text.clone());
    if !on || text.is_empty() {
        return r;
    }
    // auch auf ausgegrauten Schaltflächen erklären, wozu sie da sind
    r.on_hover_text(text.as_str()).on_disabled_hover_text(text)
}

pub trait Tips {
    /// Infotext einer Schaltfläche mit Beschriftung
    fn tip(self, text: impl Into<String>) -> Self;
    /// Infotext eines Symbols ohne Beschriftung
    fn tip_icon(self, text: impl Into<String>) -> Self;
    /// Name im Protokoll für etwas, das zu einem Punkt gehört („Balken von Punkt 3“): Die Texte
    /// darauf stammen aus der Mindmap und stehen dort nicht.
    fn means(self, name: impl FnOnce() -> String) -> Self;
}

impl Tips for egui::Response {
    fn tip(self, text: impl Into<String>) -> Self {
        let on = shown(&self).0;
        show(self, on, text.into())
    }
    fn tip_icon(self, text: impl Into<String>) -> Self {
        let on = shown(&self).1;
        show(self, on, text.into())
    }
    fn means(self, name: impl FnOnce() -> String) -> Self {
        say(&self, id().with("name"), name);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2, Rect};

    /// Texte, die erscheinen, während die Maus auf der Schaltfläche (`icon`: auf dem Symbol) ruht.
    fn hover(buttons: bool, icons: bool, delay: f32, icon: bool, enabled: bool) -> bool {
        let ctx = egui::Context::default();
        let mut found = false;
        for i in 0..12 {
            let at = if icon { pos2(20.0, 60.0) } else { pos2(20.0, 20.0) };
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0))),
                time: Some(i as f64 * 0.1),
                events: if i == 0 { vec![egui::Event::PointerMoved(at)] } else { vec![] },
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                set_tips(ui.ctx(), buttons, icons, delay);
                ui.add_enabled_ui(enabled, |ui| {
                    ui.put(Rect::from_min_size(pos2(5.0, 5.0), vec2(60.0, 30.0)), egui::Button::new("A")).tip("Erklärung");
                    ui.put(Rect::from_min_size(pos2(5.0, 45.0), vec2(60.0, 30.0)), egui::Button::new("B")).tip_icon("Erklärung");
                });
            });
            out.textures_delta.clear();
            found = out.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().contains("Erklärung")));
        }
        found
    }

    #[test]
    fn tips_switch_separately_and_wait() {
        assert!(hover(true, true, 0.3, false, true));
        assert!(hover(true, true, 0.3, true, true));
        assert!(!hover(false, true, 0.3, false, true), "Schaltflächen aus");
        assert!(hover(false, true, 0.3, true, true), "Symbole bleiben an");
        assert!(hover(true, false, 0.3, false, true), "Schaltflächen bleiben an");
        assert!(!hover(true, false, 0.3, true, true), "Symbole aus");
        assert!(!hover(true, true, 3.0, false, true), "Wartezeit noch nicht um");
        assert!(hover(true, true, 0.3, false, false), "auch ausgegraut");
    }
}
