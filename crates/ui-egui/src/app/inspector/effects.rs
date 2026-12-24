//! Seite „Effekte“: Schatten und Leuchten.

use super::*;
use crate::app::colors_ui::{ColorTarget, MenuOpts};
use egui::Ui;
use mindfrei_core::effects::{Glow, Shadow, BLUR_MAX, DISTANCE_MAX, GLOW_MAX};

/// Schatten nach Richtung: Name, Winkel in Grad (0 = rechts, im Uhrzeigersinn) und Abstand
pub(in crate::app) const SHADOWS: [(&str, f32, f32); 6] = [("Unten rechts", 45.0, 5.0), ("Unten", 90.0, 5.0), ("Unten links", 135.0, 5.0), ("Oben rechts", 315.0, 5.0), ("Oben", 270.0, 5.0), ("Rundum", 0.0, 0.0)];
pub(in crate::app) const GLOWS: [(&str, f32); 4] = [("Leicht", 5.0), ("Mittel", 10.0), ("Stark", 18.0), ("Sehr stark", 30.0)];

/// Parameter für `node.shadow` zu einer Zeile aus [`SHADOWS`]
pub(in crate::app) fn shadow_preset(i: usize) -> serde_json::Value {
    let (_, angle, distance) = SHADOWS[i];
    json!({"shadow": true, "angle": angle, "distance": distance, "blur": 8, "transparency": 65})
}

impl Mindfrei {
    pub(super) fn effects_page(&mut self, ui: &mut Ui, id: NodeId) {
        section(ui, "Schatten", Sec::open(), |ui| self.shadow_section(ui, id));
        section(ui, "Leuchten", Sec::open(), |ui| self.glow_section(ui, id));
    }

    fn shadow_section(&mut self, ui: &mut Ui, id: NodeId) {
        let on = Shadow::of(&self.s.map.nodes[id]);
        let preset = on.as_ref().map(|s| SHADOWS.iter().position(|p| p.1 == s.angle && p.2 == s.distance));
        let mut items = vec![("Kein Schatten", None)];
        items.extend(SHADOWS.iter().enumerate().map(|(i, p)| (p.0, Some(Some(i)))));
        if preset == Some(None) {
            items.push(("Eigene", Some(None)));
        }
        match self.list(ui, "Voreinstellung", preset, &items) {
            Some(Some(Some(i))) => return self.exec_sel("node.shadow", shadow_preset(i)),
            Some(None) => return self.exec_sel("node.shadow", json!({"shadow": false})),
            _ => {}
        }
        let Some(s) = on else { return };
        self.color_field(ui, "Farbe", ColorTarget::Sel("node.shadow", "color"), Some(&s.color), parse_hex(&s.color).unwrap_or(Color32::BLACK), MenuOpts::default());
        for (label, key, v, hi, unit) in [
            ("Transparenz", "transparency", s.transparency, 100.0, " %"),
            ("Weichzeichnen", "blur", s.blur, BLUR_MAX, " pt"),
            ("Winkel", "angle", s.angle, 360.0, "°"),
            ("Abstand", "distance", s.distance, DISTANCE_MAX, " pt"),
        ] {
            self.slide(ui, label, ("node.shadow", key), v, 0.0..=hi, unit);
        }
    }

    fn glow_section(&mut self, ui: &mut Ui, id: NodeId) {
        let on = Glow::of(&self.s.map.nodes[id]);
        let preset = on.as_ref().map(|g| GLOWS.iter().position(|p| p.1 == g.size));
        let mut items = vec![("Kein Leuchten", None)];
        items.extend(GLOWS.iter().enumerate().map(|(i, p)| (p.0, Some(Some(i)))));
        if preset == Some(None) {
            items.push(("Eigene", Some(None)));
        }
        match self.list(ui, "Voreinstellung", preset, &items) {
            Some(Some(Some(i))) => return self.exec_sel("node.glow", json!({"size": GLOWS[i].1})),
            Some(None) => return self.exec_sel("node.glow", json!({"size": null, "color": null, "transparency": null})),
            _ => {}
        }
        let Some(g) = on else { return };
        let hue = draw::branch_color(&self.s.map, self.theme(), id);
        self.color_field(ui, "Farbe", ColorTarget::Sel("node.glow", "color"), g.color.as_deref(), g.color.as_deref().and_then(parse_hex).unwrap_or(hue), MenuOpts { auto: Some("Wie der Ast"), ..Default::default() });
        self.slide(ui, "Größe", ("node.glow", "size"), g.size, 1.0..=GLOW_MAX, " pt");
        self.slide(ui, "Transparenz", ("node.glow", "transparency"), g.transparency, 0.0..=100.0, " %");
    }
}
