//! Designs für Sport, Bühne, Natur und Länder: Verteilung. Bilder der Mitte in `worlds/arena`,
//! `worlds/stage` und `worlds/lands`, Zeichen der Hauptäste in `worlds/*_things`, Linien in
//! `worlds/edges`, Hintergründe in `worlds/bg_*`.

use super::*;
use mindfrei_core::edraw::own::World;

mod arena;
mod ball_things;
mod bg_arena;
mod bg_lands;
mod bg_stage;
mod east_things;
mod edges;
mod land_things;
mod lands;
mod nature_things;
mod sport_things;
mod stage;
mod stage_things;
mod tech_things;
mod twigs;
mod wild_things;

/// Platz für das Zeichen am Linienende vor einem Text.
pub(super) fn mark(o: World, z: f32) -> f32 {
    z * match o {
        World::Football | World::Tennis | World::Flowers | World::Japan | World::Azores => 5.0,
        World::Computer | World::Movie | World::Running => 4.2,
        _ => 4.8,
    }
}

/// Was das Bild der Mitte über den Punkt hinaus braucht: links, oben, rechts, unten.
pub(super) fn reach(o: World, w: f32, h: f32, z: f32) -> (f32, f32, f32, f32) {
    let k = w.min(h) / 2.0;
    let (l, u, r, d) = match o {
        World::Bodybuilding => (0.06, 0.66, 0.06, 0.12),
        World::Tennis | World::Football => (0.04, 0.04, 0.04, 0.16),
        World::Triathlon => (0.36, 0.36, 0.36, 0.36),
        World::Singing => (0.12, 0.12, 0.12, 0.7),
        World::Dancing => (0.4, 0.4, 0.4, 0.4),
        World::Forest => (0.3, 0.2, 0.3, 0.26),
        World::Palms => (0.7, 0.72, 0.7, 0.16),
        World::Jungle => (0.4, 0.4, 0.4, 0.4),
        World::Flowers => (0.56, 0.56, 0.56, 0.56),
        World::Azores => (0.4, 0.4, 0.4, 0.4),
        World::China => (0.12, 0.42, 0.12, 0.84),
        World::Japan => (0.24, 0.3, 0.3, 0.2),
        World::Skiing => return (44.0 * z, 20.0 * z, 44.0 * z, 22.0 * z),
        World::Running => return (38.0 * z, 38.0 * z, 38.0 * z, 38.0 * z),
        World::Computer => return (16.0 * z, 16.0 * z, 16.0 * z, 74.0 * z),
        World::Movie => return (14.0 * z, 62.0 * z, 26.0 * z, 14.0 * z),
        World::Theater => return (52.0 * z, 50.0 * z, 52.0 * z, 34.0 * z),
        World::Pyramids => return (20.0 * z, 92.0 * z, 20.0 * z, 20.0 * z),
    };
    (l * k, u * k, r * k, d * k)
}

/// Mehrere gleichlaufende Linien, je mit Versatz, Breite und Farbe.
fn tracks(pen: &mut dyn Pen, at: &[(Pos2, egui::Vec2)], v: &[(f32, f32, Color32)]) {
    for (d, w, c) in v {
        let line: Vec<Pos2> = at.iter().map(|(p, t)| *p + normal(*t) * *d).collect();
        pen.polyline(&line, *w, *c, false);
    }
}

impl Scene<'_> {
    pub(super) fn world_node(&self, pen: &mut dyn Pen, o: World, p: &Plate) {
        if p.depth == 0 {
            return match o {
                World::Skiing | World::Bodybuilding | World::Running | World::Tennis | World::Football | World::Triathlon => self.arena(pen, o, p),
                World::Singing | World::Dancing | World::Computer | World::Movie | World::Theater => self.stage(pen, o, p),
                _ => self.land(pen, o, p),
            };
        }
        self.pill(pen, p);
        let r = p.r.height().min(46.0 * self.z) * 0.62;
        let kind = self.nearest(p.fill, 6);
        world_thing(&mut Ink { pen, c: p.stem(-r * 0.4), r }, o, kind);
    }

    pub(super) fn world_backdrop(&self, pen: &mut dyn Pen, o: World, area: Rect) {
        match o {
            World::Skiing => self.bg_slope(pen, area),
            World::Bodybuilding => self.bg_gym(pen, area),
            World::Running => self.bg_steps(pen, area),
            World::Tennis => self.bg_court(pen, area),
            World::Football => self.bg_pitch(pen, area),
            World::Triathlon => self.bg_three(pen, area),
            World::Singing => self.bg_staves(pen, area),
            World::Dancing => self.bg_dance(pen, area),
            World::Computer => self.bg_desktop(pen, area),
            World::Movie => self.bg_cinema(pen, area),
            World::Theater => self.bg_damask(pen, area),
            World::Forest => self.bg_forest(pen, area),
            World::Palms => self.bg_palms(pen, area),
            World::Jungle => self.bg_jungle(pen, area),
            World::Flowers => self.bg_meadow(pen, area),
            World::Azores => self.bg_ocean(pen, area),
            World::Pyramids => self.bg_dunes(pen, area),
            World::China => self.bg_clouds(pen, area),
            World::Japan => self.bg_seigaiha(pen, area),
        }
    }
}

/// Zeichen Nr. `k` eines Designs.
fn world_thing(i: &mut Ink, o: World, k: usize) {
    match o {
        World::Skiing => sport_things::skiing(i, k),
        World::Bodybuilding => sport_things::bodybuilding(i, k),
        World::Running => sport_things::running(i, k),
        World::Tennis => ball_things::tennis(i, k),
        World::Football => ball_things::football(i, k),
        World::Triathlon => ball_things::triathlon(i, k),
        World::Singing => stage_things::singing(i, k),
        World::Dancing => stage_things::dancing(i, k),
        World::Computer => tech_things::computer(i, k),
        World::Movie => tech_things::movie(i, k),
        World::Theater => stage_things::theater(i, k),
        World::Forest => nature_things::forest(i, k),
        World::Palms => nature_things::palms(i, k),
        World::Jungle => wild_things::jungle(i, k),
        World::Flowers => wild_things::flowers(i, k),
        World::Azores => land_things::azores(i, k),
        World::Pyramids => land_things::pyramids(i, k),
        World::China => east_things::china(i, k),
        World::Japan => east_things::japan(i, k),
    }
}
