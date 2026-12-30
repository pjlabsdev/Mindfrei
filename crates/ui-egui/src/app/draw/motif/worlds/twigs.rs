//! Dünne Linien zu den Texten und die kleinen Zeichen an ihrem Ende.

use super::ball_things::{football_at, tennis_ball};
use super::east_things::{cherry, lampion};
use super::*;

impl Scene<'_> {
    pub(super) fn world_twig(&self, pen: &mut dyn Pen, o: World, pts: &[Pos2], w: f32, col: Color32, b: Pos2) {
        let z = self.z;
        match o {
            World::Tennis => dashed_polyline(pen, pts, w * 0.9, col, Some((5.0 * z, 3.6 * z))),
            World::Dancing => pen.polyline(&wave(pts, 1.8 * z, 24.0 * z, 0.0), w * 0.9, col, false),
            World::Bodybuilding => pen.polyline(pts, w * 0.8, h(0x8b919b), false),
            _ => pen.polyline(pts, w * 0.9, col, false),
        }
        // Farbe wechselt mit der Höhe, damit eine Reihe nicht eintönig wird
        let n = (b.y / z * 0.05).rem_euclid(4.0) as usize % 4;
        let i = &mut Ink { pen, c: b, r: z };
        match o {
            World::Skiing => {
                for k in 0..3 {
                    let d = dir(k as f32 / 3.0 * PI + PI / 6.0) * 5.0;
                    i.line(h(0x4f8fbf), 1.2, &[(-d.x, -d.y), (d.x, d.y)]);
                }
                i.dot(h(0x4f8fbf), 0.0, 0.0, 1.6);
            }
            World::Bodybuilding => {
                i.line(h(0xb9c0c9), 1.2, &[(-5.0, 0.0), (5.0, 0.0)]);
                for s in [-1.0, 1.0] {
                    i.bar(h(0xf0452f), (3.4 * s - 1.1, -3.4), (3.4 * s + 1.1, 3.4), 0.5);
                }
            }
            World::Running => {
                i.poly(col, &[(-4.0, -4.0), (0.6, -4.0), (4.6, 0.0), (0.6, 4.0), (-4.0, 4.0), (0.0, 0.0)]);
            }
            World::Tennis => tennis_ball(i, 0.0, 0.0, 4.4),
            World::Football => football_at(i, 0.0, 0.0, 4.6),
            World::Triathlon => {
                let c = [h(0x2c86b8), h(0xef8a2c), h(0x4aa35a), h(0x2c86b8)][n];
                i.dot(c, 0.0, 0.0, 4.0);
                i.dot(Color32::WHITE, 0.0, 0.0, 1.8);
            }
            World::Singing => {
                i.tilt(col, -0.6, 0.6, 3.4, 2.5, -20.0);
                i.line(col, 1.1, &[(2.2, 0.2), (2.2, -7.6), (4.6, -5.6)]);
            }
            World::Dancing => i.heart(h(0xc62f3d), 0.0, 0.0, 4.4),
            World::Computer => {
                i.bar(h(0x5d7186), (-3.8, -3.8), (3.8, 3.8), 1.0);
                i.line(h(0xe8edf3), 1.2, &[(-1.8, 0.2), (-0.4, 1.6), (2.0, -1.4)]);
            }
            World::Movie => i.star(h(0xf7b92c), 0.0, 0.0, 5.0, 5, 0.45),
            World::Theater => {
                i.star(h(0xe0b352), 0.0, 0.0, 5.0, 4, 0.4);
                i.dot(h(0xfff3c4), 0.0, 0.0, 1.3);
            }
            World::Forest => match n {
                0 | 2 => {
                    i.oval(h(0xb87a35), 0.6, 0.6, 3.6, 2.6);
                    i.cap(h(0x6b4a26), -1.6, 0.6, 3.0, (90.0, 270.0));
                }
                1 => i.leaf(h(0x7fae4a), (-4.6, 2.0), (4.6, -2.0), 2.2),
                _ => i.leaf(h(0xd99a35), (-4.6, 2.0), (4.6, -2.0), 2.2),
            },
            World::Palms => {
                i.dot(h(0x6b4226), 0.0, 0.0, 4.4);
                i.dot(h(0xfffdf7), 0.0, 0.0, 3.0);
            }
            World::Jungle => {
                for t in [-0.7f32, 0.0, 0.7] {
                    let d = dir(t) * 7.0;
                    i.leaf(if t == 0.0 { h(0x8fcf5a) } else { h(0x5fae5a) }, (-3.4, 0.0), (-3.4 + d.x, d.y), 1.7);
                }
            }
            World::Flowers => {
                let c = [h(0xe0608e), h(0x5f86ea), h(0xf2952a), h(0x9a7ae0)][n];
                wild_things::bloom(i, (0.0, 0.0), 5.2, 7, 0.24, c, h(0xffe08a));
            }
            World::Azores => {
                let c = [h(0x5f7fd8), h(0x8a8fe8), h(0x74a8ea), h(0x6f8fe0)][n];
                for m in 0..4 {
                    let d = dir((m as f32 + 0.5) / 4.0 * TAU) * 2.4;
                    i.dot(c, d.x, d.y, 2.3);
                }
                i.dot(h(0xfdfbe8), 0.0, 0.0, 1.2);
            }
            World::Pyramids => {
                i.poly(h(0xe3b05c), &[(-4.8, 3.6), (0.0, -4.4), (1.4, 3.6)]);
                i.poly(h(0xb07a34), &[(1.4, 3.6), (0.0, -4.4), (4.8, 3.6)]);
            }
            World::China => lampion(i, 0.0, 0.0, 5.0, h(0xcf2a27), h(0xe3b04a)),
            World::Japan => cherry(i, 0.0, 0.0, 5.4, n as f32, h(0xf28fb0)),
        }
    }
}
