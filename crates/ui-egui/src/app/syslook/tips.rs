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

/// Infotext dessen, was in diesem Bild gedrückt ist: sein Name im Protokoll.
pub fn pressed_tip(ctx: &egui::Context) -> Option<String> {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<(u64, String)>(id())).filter(|t| t.0 == frame).map(|t| t.1)
}

fn show(r: egui::Response, on: bool, text: String) -> egui::Response {
    if (r.clicked() || r.secondary_clicked() || r.is_pointer_button_down_on()) && crate::devlog::on() {
        let named = (r.ctx.cumulative_frame_nr(), text.clone());
        r.ctx.data_mut(|d| d.insert_temp(id(), named));
    }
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
