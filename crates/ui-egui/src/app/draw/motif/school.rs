//! Designs für die Schule: Verteilung. Bilder der Mitte in `school/desk` (Papier und Bücher),
//! `school/room` (Tafel, Tisch, Schulhaus) und `school/tools`, Linien in `school/edges`,
//! Hintergründe in `school/ground`.

use super::*;
use mindfrei_core::edraw::own::School;

mod desk;
mod edges;
mod ground;
mod room;
mod tools;

/// Was das Bild der Mitte über den Punkt hinaus braucht: links, oben, rechts, unten.
pub(super) fn reach(o: School, w: f32, h: f32, z: f32) -> (f32, f32, f32, f32) {
    let k = w.min(h) / 2.0;
    let (l, u, r, d) = match o {
        School::Planner => (14.0, 52.0, 30.0, 18.0),
        School::Register => (34.0, 20.0, 22.0, 50.0),
        School::Marking => (30.0, 24.0, 46.0, 40.0),
        School::Blackboard => (20.0, 20.0, 20.0, 34.0),
        School::StaffRoom => (46.0, 46.0, 46.0, 46.0),
        School::Subjects => (34.0, 66.0, 34.0, 74.0),
        School::Notebook => (40.0, 46.0, 30.0, 50.0),
        School::Maths => (22.0, 40.0, 22.0, 116.0),
        School::FirstDay => (72.0, 104.0, 72.0, 64.0),
        School::Learning => return (0.5 * k, 0.5 * k, 0.5 * k, 0.72 * k),
        School::Science => return (0.42 * k, 1.0 * k, 0.42 * k, 0.4 * k),
    };
    (l * z, u * z, r * z, d * z)
}

impl Scene<'_> {
    pub(super) fn school_node(&self, pen: &mut dyn Pen, o: School, p: &Plate) {
        if p.depth == 0 {
            match o {
                School::Planner => self.planner(pen, p),
                School::Register => self.register(pen, p),
                School::Marking => self.marked_sheet(pen, p),
                School::Notebook => self.notebook(pen, p),
                School::Blackboard => self.slate(pen, p),
                School::StaffRoom => self.round_table(pen, p),
                School::FirstDay => self.school_house(pen, p),
                School::Subjects => self.satchel(pen, p),
                School::Learning => self.bulb(pen, p),
                School::Maths => self.calculator(pen, p),
                School::Science => self.round_flask(pen, p),
            }
            return p.stroke(pen);
        }
        self.pill(pen, p);
        let r = p.r.height().min(46.0 * self.z) * 0.62;
        self.badge(pen, Motif::School(o), p, r, 0.4);
    }

    /// Farbe der Mitte, wie eingestellt.
    fn center_fill(&self, p: &Plate) -> Color32 {
        p.fill.unwrap_or(self.theme.background)
    }
}

/// Rechteck, dessen Seiten um links, oben, rechts, unten nach außen rücken.
fn wider(r: Rect, z: f32, l: f32, u: f32, e: f32, d: f32) -> Rect {
    Rect::from_min_max(r.min - vec2(l, u) * z, r.max + vec2(e, d) * z)
}
