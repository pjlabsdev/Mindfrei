//! Schalter zum Aussehen der ganzen Map: Jeder ändert in jeder Anordnung und jedem Design das
//! Bild, sonst ist er ausgegraut und nennt den Grund.

use super::*;
use crate::engine::Session;
use crate::model::{LayoutKind, LineStyle, Map, Shape};
use serde_json::{json, Value};

const LINES: [LineStyle; 6] = [LineStyle::Curve, LineStyle::Taper, LineStyle::Elbow, LineStyle::RoundElbow, LineStyle::Arc, LineStyle::Straight];

/// Vorlagen unter Datei › Neu: nur Hauptthemen, Hauptthemen mit Unterthemen
const TEMPLATES: [usize; 2] = [1, 16];

/// Die Vorlage ohne Symbole, Notizen, Termine, Links und Tabellen: Deren kleine Zeichen nehmen immer die Farbe
/// des Asts an und wackeln handgezeichnet mit, hier geht es um Themen und Linien.
fn template(t: usize) -> Map {
    let mut m = crate::templates::template(t);
    for n in &mut m.nodes {
        (n.note, n.icons, n.attributes, n.table, n.link) = Default::default();
    }
    m
}

struct Look {
    app: Mindfrei,
    plain: Theme,
}

impl Look {
    fn new() -> Self {
        let app = Mindfrei::with_settings(&egui::Context::default(), Settings { auto_update: false, ..Settings::default() });
        Look { app, plain: crate::theme::themes().into_iter().next().expect("Farbthema") }
    }

    /// Map öffnen und so anordnen, wie die Arbeitsfläche es täte.
    fn open(&mut self, map: &Map) {
        let l = crate::layout::compute(map, map.style.layout, &|_, _| (120.0, 30.0));
        self.app.s = Session::new(map.clone());
        self.app.last_layout = Some(l.into());
    }

    fn picture(&self, map: &Map) -> String {
        let own = draw::design_of(map).map(|(d, p)| d.theme(p));
        draw::standalone_svg(map, own.as_ref().unwrap_or(&self.plain), &draw::NoImages)
    }

    /// Bild der Map nach `style.set`
    fn with(&self, map: &Map, p: Value) -> String {
        let mut s = Session::new(map.clone());
        s.execute("style.set", p).expect("style.set");
        self.picture(&s.map)
    }

    /// Alle Schalter, die nichts tun und es nicht sagen, oder ausgegraut sind und doch etwas täten
    fn check(&mut self, name: &str, map: &Map) -> Vec<String> {
        self.open(map);
        let st = &map.style;
        let before = self.picture(map);
        let mut bad = Vec::new();
        let mut verdict = |what: &str, changed: bool, open: bool| {
            if changed != open {
                bad.push(format!("{name}: {what} {}", if changed { "ist ausgegraut, täte aber etwas" } else { "tut nichts" }));
            }
        };
        let mut turn = |what: &str, p: Value, open: bool| verdict(what, self.with(map, p) != before, open);
        turn("Regenbogen", json!({"rainbow": !st.rainbow}), self.app.gate("style.rainbow").open());
        turn("Farbige Linien", json!({"coloredLines": !st.colored_lines}), self.app.gate("style.coloredLines").open());
        turn("Kompakt", json!({"spacing": 0.7}), true);
        turn("Weit", json!({"spacing": 1.4}), true);
        turn("Nummerierung", json!({"numbering": !st.numbering}), true);
        // Form und Linie unterscheiden sich je zwei und zwei
        let differ = |all: Vec<String>| all.iter().enumerate().all(|(i, a)| !all[..i].contains(a));
        verdict("Form", differ(Shape::ALL.iter().map(|s| self.with(map, json!({"shape": s.id()}))).collect()), true);
        verdict("Linienform", differ(LINES.iter().map(|l| self.with(map, json!({"line": l.id()}))).collect()), self.app.gate("style.line.arc").open());
        verdict("Handgezeichnet", self.canvas(map, json!({"handDrawn": true})) != before, self.app.gate("style.handDrawn").open() && !st.hand_drawn);
        self.check_lines(name, map, &before, &mut bad);
        bad
    }

    fn canvas(&self, map: &Map, p: Value) -> String {
        let mut s = Session::new(map.clone());
        s.execute("style.canvas", p).expect("style.canvas");
        self.picture(&s.map)
    }

    /// Astlinie und Astfarbe eines Hauptthemas und eines Unterthemas
    fn check_lines(&mut self, name: &str, map: &Map, before: &str, bad: &mut Vec<String>) {
        let main = map.nodes[map.root].children[1];
        for id in std::iter::once(main).chain(map.nodes[main].children.first().copied()) {
            (self.app.s.sel, self.app.multi) = (id, Default::default());
            for (cmd, p) in [("node.line", json!({"width": 9})), ("node.line", json!({"dash": "dashed"})), ("node.line", json!({"arrow": true})), ("format.branchColor", json!({"color": "#123456"}))] {
                let what = format!("{cmd} {p}, Ebene {}", map.depth(id));
                let mut s = Session::new(map.clone());
                s.sel = id;
                s.execute(cmd, p).expect(cmd);
                if (self.picture(&s.map) != before) != self.app.gate(cmd).open() {
                    bad.push(format!("{name}: {what} passt nicht zum Knopf"));
                }
            }
        }
    }
}

fn check_all(cases: &[(String, Map)]) {
    let found = buttons::each(cases, |(name, m)| Look::new().check(name, m));
    assert!(found.is_empty(), "{} Funde:\n{}", found.len(), found.join("\n"));
}

#[test]
fn every_switch_works_in_every_layout_or_says_why() {
    let mut cases = Vec::new();
    for t in TEMPLATES {
        for kind in LayoutKind::ALL {
            let mut m = template(t);
            m.style.layout = kind;
            let mut bare = m.clone();
            (bare.style.design, bare.style.theme) = (None, None);
            cases.push((format!("Vorlage {t}, {}", kind.label()), m));
            cases.push((format!("Vorlage {t}, {}, ohne Design", kind.label()), bare));
        }
        for shape in Shape::ALL {
            let mut m = template(t);
            m.style.colored_lines = false;
            (m.style.shape, m.style.main_shape) = (shape, Some(shape));
            cases.push((format!("Vorlage {t}, graue Linien, {}", shape.label()), m));
        }
    }
    check_all(&cases);
}

#[test]
fn every_switch_works_in_every_design_or_says_why() {
    let mut cases = Vec::new();
    for t in TEMPLATES {
        for d in crate::theme::designs() {
            let mut s = Session::new(template(t));
            s.execute("style.design", json!({"name": d.name})).expect("Design");
            let mut grey = s.map.clone();
            grey.style.colored_lines = false;
            cases.push((format!("Vorlage {t}, {}", d.name), s.map));
            cases.push((format!("Vorlage {t}, {}, graue Linien", d.name), grey));
        }
    }
    check_all(&cases);
}
