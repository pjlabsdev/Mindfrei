//! Bedingungen der Gruppe „Linie“: Was die Anordnung oder das Design nicht zeigt, sagt warum.

use super::*;
use crate::model::Shape;

const NO_FORM: &str = "Diese Anordnung hat nur gerade Linien, Achsen, Klammern oder Zellen. Die Linienform wirkt zum Beispiel bei Mindmap, Rechts, Baum und Organigramm.";
const ONE_COLOR: &str = "Hier gibt es nur die gemeinsame Linie des zentralen Themas. Farbige Linien erscheinen, sobald die Hauptthemen Unterthemen haben.";
const DESIGN_COLORS: &str = "Die Themen dieser Designvorlage sind einfarbig. Zuerst „Farbige Linien“ einschalten oder ein anderes Design wählen.";
const NOTHING_COLORED: &str = "Themen ohne Füllung und graue Linien zeigen keine Farbe. Zuerst „Farbige Linien“ einschalten oder eine andere Form wählen.";

const NO_OWN_LINE: &str = "In dieser Anordnung führt keine eigene Linie zu diesem Thema, nur eine Achse, Klammer oder Zelle";
const OWN_DRAWING: &str = "Diese Designvorlage zeichnet ihre Themen und Linien selbst. Handgezeichnet geht mit einem anderen Design.";

const ONLY_CELLS: &str = "Das Sonnendiagramm hat mit dieser Designvorlage keine Linien, die sich von Hand zeichnen ließen. Handgezeichnet geht mit einer anderen Anordnung.";

impl Mindfrei {
    /// Die gezeichnete Anordnung, solange sie zur Map passt
    fn shown_layout(&self) -> Option<&crate::layout::Layout> {
        let m = &self.s.map;
        self.last_layout.as_deref().filter(|l| l.kind == m.style.layout && l.placed.iter().all(|p| p.id < m.nodes.len()))
    }

    /// Was die Linien der gerade gezeigten Map annehmen; `None`: noch nicht angeordnet oder noch
    /// ohne Themen, dann steht alles offen.
    fn line_use(&self) -> Option<draw::LineUse> {
        Some(draw::line_use(&self.s.map, self.shown_layout()?)).filter(|u| u.any)
    }

    /// Stärke, Strichart und Pfeil der Linie zu den ausgewählten Themen
    pub(super) fn branch_line_gate(&self) -> Gate {
        let (m, ids) = (&self.s.map, self.targets());
        let drawn = |l: &crate::layout::Layout| ids.iter().filter_map(|&i| l.get(i)).any(|p| draw::own_line(m, l, p));
        gate(ids.iter().any(|&i| m.depth(i) >= 1), NO_BRANCH).and(self.shown_layout().is_none_or(drawn), NO_OWN_LINE)
    }

    pub(in crate::app) fn hand_drawn_gate(&self) -> Gate {
        use mindfrei_core::edraw::own::{motif, Motif};
        let m = &self.s.map.style;
        // ohne Schraffur ändern sich nur Linien und Ränder, die Zellen des Sonnendiagramms haben
        // mit einem Design keine
        let cells = m.design.is_some() && m.layout == crate::model::LayoutKind::Sunburst && m.sketch_fill.as_deref().is_none_or(|f| f == "solid");
        gate(m.hand_drawn || !matches!(m.design.and_then(motif), Some(Motif::Folded | Motif::Pixel)), OWN_DRAWING).and(m.hand_drawn || !cells, ONLY_CELLS)
    }

    pub(in crate::app) fn line_form_gate(&self) -> Gate {
        gate(self.line_use().is_none_or(|u| u.form), NO_FORM)
    }

    pub(in crate::app) fn line_color_gate(&self) -> Gate {
        gate(self.line_use().is_none_or(|u| u.color), ONE_COLOR)
    }

    /// Farbe eines Asts; ein Thema mit eigener Form, eigenem Bild oder einer Tabelle zeigt sie immer.
    pub(super) fn branch_color_gate(&self) -> Gate {
        let (m, ids) = (&self.s.map, self.targets());
        if !ids.iter().any(|&i| m.depth(i) >= 1) {
            return Gate::closed(NO_BRANCH);
        }
        let own = |i: &NodeId| m.nodes[*i].prop(crate::model::P_SHAPE).is_some() || m.nodes[*i].image.is_some() || (m.depth(*i) >= 2 && m.nodes[*i].table.is_some());
        if ids.iter().any(own) { Gate::OPEN } else { self.rainbow_gate() }
    }

    /// Zeigt die Map die Farben der Äste? Die anderen Ansichten tun es immer.
    pub(in crate::app) fn rainbow_gate(&self) -> Gate {
        if self.view != View::Map {
            return Gate::OPEN;
        }
        let st = &self.s.map.style;
        match draw::design_of(&self.s.map) {
            Some((d, _)) => {
                let m = &self.s.map;
                let deepest = m.nodes.iter().enumerate().filter(|(_, n)| n.alive).map(|(i, _)| m.depth(i)).max().unwrap_or(0);
                // eine für die Map gewählte Form ersetzt die Hauptthemen des Designs und nimmt die Farbe
                // ihres Asts; ohne Kasten bleibt nur, was die Unterthemen zeigen
                let shaped = st.main_shape.is_some_and(|s| s != Shape::Plain);
                let from = if st.main_shape.is_some() { 2 } else { 1 };
                gate(shaped || st.colored_lines && !d.edges[0].col.is_none() || d.takes_rainbow(from, deepest), DESIGN_COLORS)
            }
            None => gate(st.colored_lines || st.one_shape() != Some(Shape::Plain), NOTHING_COLORED),
        }
    }
}
