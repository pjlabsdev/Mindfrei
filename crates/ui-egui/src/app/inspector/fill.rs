//! Seite „Füllung und Linie“: Füllung, Rand des Themas und die Linie zu ihm.

use super::pages::SPIN;
use super::*;
use crate::app::shared_look::{given, number_in, MIXED};
use crate::app::colors_ui::{ColorTarget, MenuOpts};
use crate::app::syslook::SysUi as _;
use crate::i18n::tr;
use crate::model::{P_BORDER, P_FILL, P_LINE};
use crate::more::{kv, kv_get};
use egui::Ui;

#[derive(Clone, Copy, PartialEq)]
enum Fill {
    None,
    Solid,
    Gradient,
    Pattern,
    Auto,
}

#[derive(Clone, Copy, PartialEq)]
enum Line {
    None,
    Solid,
    Auto,
}

const DASHES: [(&str, &str); 3] = [("Durchgezogen", "solid"), ("Gestrichelt", "dashed"), ("Gepunktet", "dotted")];
const GRADIENTS: [(&str, &str); 3] = [("Senkrecht", "vertical"), ("Waagrecht", "horizontal"), ("Kreis", "radial")];
const PATTERNS: [(&str, &str); 3] = [("Streifen", "stripes"), ("Punkte", "dots"), ("Gitter", "grid")];

/// Wert aus der Liste, der zu `now` gehört, sonst der erste; keiner, wenn die Auswahl sich unterscheidet
fn known(items: &[(&'static str, &'static str)], now: Option<&str>) -> &'static str {
    if now == Some(MIXED) {
        return MIXED;
    }
    items.iter().find(|i| Some(i.1) == now).unwrap_or(&items[0]).1
}

/// Untereinander stehende Auswahl wie in Office; liefert die neue Wahl.
/// Ohne gemeinsame Wahl ist keine angekreuzt.
fn radios<T: Copy + PartialEq>(ui: &mut Ui, now: Option<T>, items: &[(&str, T)]) -> Option<T> {
    let mut picked = None;
    for &(name, v) in items {
        if ui.sys_radio(now == Some(v), tr(name)).clicked() && now != Some(v) {
            picked = Some(v);
        }
    }
    ui.add_space(4.0);
    picked
}

fn fill_kind(n: &crate::model::Node) -> Fill {
    let look = kv(n.prop(P_FILL));
    let own = |key: &str| kv_get(&look, key).is_some_and(|v| v != "none");
    match n.background.as_deref() {
        _ if own("gradient") => Fill::Gradient,
        _ if own("pattern") => Fill::Pattern,
        c if theme::is_no_color(c) => Fill::None,
        Some(_) => Fill::Solid,
        None => Fill::Auto,
    }
}

fn line_kind(n: &crate::model::Node) -> Line {
    let look = kv(n.prop(P_BORDER));
    match () {
        _ if kv_get(&look, "none") == Some("true") => Line::None,
        _ if look.is_empty() => Line::Auto,
        _ => Line::Solid,
    }
}

impl Mindfrei {
    pub(super) fn fill_page(&mut self, ui: &mut Ui, id: NodeId) {
        section(ui, "Füllung", Sec::open(), |ui| self.fill_section(ui, id));
        section(ui, "Linie", Sec::open(), |ui| self.outline_section(ui, id));
        if self.s.map.depth(id) > 0 {
            section(ui, "Astlinie", Sec::open(), |ui| self.branch_section(ui, id));
        }
    }

    fn fill_section(&mut self, ui: &mut Ui, id: NodeId) {
        let n = self.shared_node();
        let look = kv(n.prop(P_FILL));
        let own = |key: &str| kv_get(&look, key).filter(|v| *v != "none");
        let color = n.background;
        let hue = draw::branch_color(&self.s.map, self.theme(), id);
        let now = self.common(|a, i| fill_kind(&a.s.map.nodes[i]));
        let items = [("Keine Füllung", Fill::None), ("Einfarbige Füllung", Fill::Solid), ("Farbverlauf", Fill::Gradient), ("Musterfüllung", Fill::Pattern), ("Automatisch", Fill::Auto)];
        if let Some(to) = radios(ui, now, &items) {
            // eine Füllung braucht eine Farbe: die bisherige, sonst die des Asts
            let solid = color.filter(|c| given(Some(c)) && !theme::is_no_color(Some(c))).unwrap_or_else(|| to_hex(hue));
            self.exec_sel("node.fill", match to {
                Fill::None => json!({"color": theme::NO_COLOR, "gradient": null, "to": null, "pattern": null, "transparency": null}),
                Fill::Solid => json!({"color": solid, "gradient": null, "to": null, "pattern": null}),
                Fill::Gradient => json!({"color": solid, "gradient": "vertical", "pattern": null}),
                Fill::Pattern => json!({"color": solid, "gradient": null, "to": null, "pattern": "stripes"}),
                Fill::Auto => json!({"color": null, "gradient": null, "to": null, "pattern": null, "transparency": null}),
            });
            return;
        }
        if matches!(now, None | Some(Fill::None)) {
            return;
        }
        let shown = color.as_deref().and_then(parse_hex).unwrap_or(hue);
        self.color_field(ui, "Farbe", ColorTarget::Sel("node.fill", "color"), color.as_deref(), shown, MenuOpts { auto: Some("Wie das Design"), ..Default::default() });
        if now == Some(Fill::Gradient) {
            let to = own("to");
            self.color_field(ui, "Zweite Farbe", ColorTarget::Sel("node.fill", "to"), to, to.and_then(parse_hex).unwrap_or(Color32::WHITE), MenuOpts::default());
            if let Some(g) = self.list(ui, "Richtung", known(&GRADIENTS, own("gradient")), &GRADIENTS) {
                self.exec_sel("node.fill", json!({"gradient": g}));
            }
        }
        if now == Some(Fill::Pattern) {
            if let Some(p) = self.list(ui, "Muster", known(&PATTERNS, own("pattern")), &PATTERNS) {
                self.exec_sel("node.fill", json!({"pattern": p}));
            }
        }
        self.slide(ui, "Transparenz", ("node.fill", "transparency"), number_in(&look, "transparency", 0.0), 0.0..=100.0, " %");
    }

    fn outline_section(&mut self, ui: &mut Ui, id: NodeId) {
        let look = kv(self.shared_node().prop(P_BORDER));
        let hue = draw::branch_color(&self.s.map, self.theme(), id);
        let color = kv_get(&look, "color");
        let now = self.common(|a, i| line_kind(&a.s.map.nodes[i]));
        if let Some(to) = radios(ui, now, &[("Keine Linie", Line::None), ("Einfarbige Linie", Line::Solid), ("Automatisch", Line::Auto)]) {
            self.exec_sel("node.border", match to {
                Line::None => json!({"none": true}),
                Line::Solid => json!({"none": null, "color": color.filter(|c| *c != MIXED).map_or_else(|| to_hex(hue), String::from)}),
                Line::Auto => json!({"none": null, "color": null, "width": null, "dash": null, "transparency": null}),
            });
            return;
        }
        if now != Some(Line::Solid) {
            return;
        }
        self.color_field(ui, "Farbe", ColorTarget::Sel("node.border", "color"), color, color.and_then(parse_hex).unwrap_or(hue), MenuOpts::default());
        self.slide(ui, "Transparenz", ("node.border", "transparency"), number_in(&look, "transparency", 0.0), 0.0..=100.0, " %");
        self.stroke_rows(ui, "node.border", &look);
    }

    fn branch_section(&mut self, ui: &mut Ui, id: NodeId) {
        let look = kv(self.shared_node().prop(P_LINE));
        let color = self.shared_branch_color();
        let hue = draw::branch_color(&self.s.map, self.theme(), id);
        self.color_field(ui, "Farbe", ColorTarget::Sel("format.branchColor", "color"), color.as_deref(), hue, MenuOpts { auto: Some("Automatisch"), none: true, ..Default::default() });
        ui.gated(self.gate("node.line"), "Astlinie", |ui| {
            self.stroke_rows(ui, "node.line", &look);
            let mut arrow = kv_get(&look, "arrow") == Some("true");
            if ui.add(crate::app::syslook::Check::new(&mut arrow, tr("Pfeil am Ende")).mixed(kv_get(&look, "arrow") == Some(MIXED))).changed() {
                self.exec_sel("node.line", json!({"arrow": arrow}));
            }
        });
    }

    /// Breite und Strichart für Rand oder Astlinie.
    fn stroke_rows(&mut self, ui: &mut Ui, cmd: &str, look: &[(String, String)]) {
        let width = number_in(look, "width", 1.6);
        if let Some(w) = pages::field(ui, tr("Stärke"), SPIN, |ui| number(ui, cmd, width, 0.0..=20.0, 0.25, " pt")) {
            self.exec_sel(cmd, json!({"width": w}));
        }
        if let Some(d) = self.list(ui, "Strichart", known(&DASHES, kv_get(look, "dash")), &DASHES) {
            self.exec_sel(cmd, json!({"dash": d}));
        }
    }
}
