//! Zeichen der Hauptäste für Urwald und Blumen.

use super::*;

/// Fensterblatt von `a` (Stiel) nach `b` (Spitze); die Schlitze zeigen `gap`.
pub(super) fn monstera(i: &mut Ink, a: (f32, f32), b: (f32, f32), col: Color32, gap: Color32) {
    let (p, q) = (i.at(a.0, a.1), i.at(b.0, b.1));
    let (d, k) = ((q - p).normalized(), p.distance(q));
    let c = p.lerp(q, 0.5);
    let n = normal(d);
    let at = |x: f32, y: f32| c + d * x * k + n * y * k;
    let mut v = bezier_points([at(-0.34, 0.0), at(-0.62, 0.34), at(-0.2, 0.66), at(0.12, 0.42)], 14);
    v.extend(bezier_points([at(0.12, 0.42), at(0.34, 0.26), at(0.44, 0.1), at(0.5, 0.0)], 10).into_iter().skip(1));
    v.extend(bezier_points([at(0.5, 0.0), at(0.44, -0.1), at(0.34, -0.26), at(0.12, -0.42)], 10).into_iter().skip(1));
    v.extend(bezier_points([at(0.12, -0.42), at(-0.2, -0.66), at(-0.62, -0.34), at(-0.34, 0.0)], 14).into_iter().skip(1));
    v.pop();
    i.pen.fill_shape(&v, col);
    for s in [-1.0, 1.0] {
        for (x, far, w) in [(-0.2, 0.62, 0.036), (0.0, 0.6, 0.04), (0.18, 0.46, 0.034)] {
            i.pen.polygon(&[at(x + 0.02, 0.14 * s), at(x + 0.12 - w, far * s), at(x + 0.12 + w, far * s)], gap);
        }
    }
    i.pen.polyline(&[at(-0.5, 0.0), at(0.4, 0.0)], 0.034 * k, mix(col, Color32::WHITE, 0.35), false);
}

pub(super) fn butterfly(i: &mut Ink, col: Color32, edge: Color32) {
    for s in [-1.0, 1.0] {
        i.tilt(edge, 0.54 * s, -0.34, 0.66, 0.44, -38.0 * s);
        i.tilt(col, 0.52 * s, -0.33, 0.5, 0.3, -38.0 * s);
        i.tilt(edge, 0.4 * s, 0.44, 0.5, 0.34, 48.0 * s);
        i.tilt(col, 0.39 * s, 0.42, 0.35, 0.21, 48.0 * s);
        i.dot(Color32::WHITE, 0.74 * s, -0.5, 0.09);
        i.curve(edge, 0.05, [(0.0, -0.5), (0.1 * s, -0.8), (0.2 * s, -0.96), (0.34 * s, -1.02)]);
    }
    i.oval(h(0x2b2320), 0.0, 0.06, 0.1, 0.6);
}

pub(super) fn jungle(i: &mut Ink, k: usize) {
    match k {
        // Frosch
        0 => {
            let g = h(0x3f9a3a);
            for s in [-1.0, 1.0] {
                i.tilt(mix(g, Color32::BLACK, 0.2), 0.76 * s, 0.6, 0.36, 0.22, 30.0 * s);
                i.dot(g, 0.48 * s, -0.56, 0.36);
                i.dot(h(0xf0452f), 0.48 * s, -0.58, 0.25);
                i.oval(h(0x20160f), 0.48 * s, -0.58, 0.08, 0.2);
            }
            i.oval(g, 0.0, 0.14, 0.98, 0.74);
            i.oval(h(0xe4f2b4), 0.0, 0.5, 0.62, 0.36);
            i.curve(h(0x1f5a22), 0.07, [(-0.62, 0.04), (-0.3, 0.34), (0.3, 0.34), (0.62, 0.04)]);
        }
        // Tukan
        1 => {
            let ink = h(0x24262b);
            i.blob(ink, (-0.1, -0.98), &[[(0.5, -1.0), (0.72, -0.5), (0.7, 0.0)], [(0.7, 0.6), (0.3, 1.0), (0.1, 1.16)], [(-0.3, 0.8), (-0.5, 0.2), (-0.42, -0.4)], [(-0.42, -0.8), (-0.3, -0.96), (-0.1, -0.98)]]);
            i.blob(h(0xfff6e0), (-0.3, -0.62), &[[(0.1, -0.76), (0.36, -0.5), (0.3, -0.16)], [(0.2, 0.2), (-0.2, 0.26), (-0.42, 0.0)], [(-0.44, -0.3), (-0.4, -0.5), (-0.3, -0.62)]]);
            i.blob(h(0xf28a1f), (-0.2, -0.78), &[[(-0.7, -0.96), (-1.16, -0.6), (-1.14, 0.02)], [(-0.9, -0.24), (-0.5, -0.3), (-0.22, -0.3)], [(-0.16, -0.5), (-0.16, -0.66), (-0.2, -0.78)]]);
            i.curve(h(0xffd34f), 0.13, [(-0.3, -0.66), (-0.66, -0.76), (-0.94, -0.5), (-1.02, -0.24)]);
            i.dot(h(0x3fa3d6), 0.06, -0.54, 0.18);
            i.dot(ink, 0.06, -0.54, 0.1);
        }
        // Orchidee
        2 => {
            for (t, w) in [(-90.0f32, 0.26), (30.0, 0.24), (150.0, 0.24)] {
                let d = dir(t.to_radians()) * 1.08;
                i.leaf(h(0xf6c3d0), (0.0, 0.0), (d.x, d.y), w);
            }
            for s in [-1.0, 1.0] {
                i.tilt(h(0xe8527a), 0.52 * s, -0.24, 0.52, 0.4, -20.0 * s);
            }
            i.blob(h(0xa81f4f), (0.0, 0.0), &[[(-0.5, 0.2), (-0.4, 0.8), (0.0, 0.7)], [(0.4, 0.8), (0.5, 0.2), (0.0, 0.0)]]);
            i.dot(h(0xffd34f), 0.0, 0.08, 0.15);
        }
        // Schmetterling
        3 => butterfly(i, h(0x3fa8e0), h(0x16405a)),
        // Affe
        4 => {
            let (fur, face) = (h(0x7a4a2c), h(0xf0c79a));
            for s in [-1.0, 1.0] {
                i.dot(fur, 0.86 * s, -0.02, 0.32);
                i.dot(face, 0.86 * s, -0.02, 0.18);
            }
            i.dot(fur, 0.0, -0.06, 0.88);
            i.dot(face, -0.28, -0.14, 0.36);
            i.dot(face, 0.28, -0.14, 0.36);
            i.oval(face, 0.0, 0.36, 0.6, 0.46);
            for s in [-1.0, 1.0] {
                i.dot(h(0x2b1d14), 0.27 * s, -0.12, 0.12);
                i.dot(h(0x7a4a2c), 0.08 * s, 0.22, 0.045);
            }
            i.curve(h(0x7a3a24), 0.07, [(-0.3, 0.44), (-0.14, 0.64), (0.14, 0.64), (0.3, 0.44)]);
        }
        // Tiger
        _ => {
            let (fur, ink) = (h(0xf09a2a), h(0x2b1d14));
            for s in [-1.0, 1.0] {
                i.dot(fur, 0.62 * s, -0.66, 0.3);
                i.dot(h(0xffe9c8), 0.62 * s, -0.64, 0.15);
            }
            i.oval(fur, 0.0, 0.06, 0.94, 0.86);
            for s in [-1.0, 1.0] {
                i.oval(h(0xfff6e4), 0.24 * s, 0.44, 0.32, 0.26);
                for (y, x) in [(-0.1, 0.46), (0.14, 0.52), (0.38, 0.56)] {
                    i.poly(ink, &[(0.94 * s, y - 0.09), (0.94 * s, y + 0.07), (x * s, y + 0.03)]);
                }
                i.poly(ink, &[(0.16 * s, -0.8), (0.32 * s, -0.76), (0.18 * s, -0.4)]);
                i.dot(ink, 0.36 * s, -0.1, 0.12);
                i.dot(Color32::WHITE, 0.36 * s + 0.04, -0.14, 0.04);
            }
            i.poly(ink, &[(-0.07, -0.82), (0.07, -0.82), (0.0, -0.34)]);
            i.poly(h(0xc8485a), &[(-0.15, 0.2), (0.15, 0.2), (0.0, 0.36)]);
            i.curve(ink, 0.06, [(-0.26, 0.5), (-0.14, 0.6), (-0.02, 0.56), (0.0, 0.36)]);
            i.curve(ink, 0.06, [(0.26, 0.5), (0.14, 0.6), (0.02, 0.56), (0.0, 0.36)]);
        }
    }
}

/// Blüte aus `n` Blättern um (x, y), Radius `k`.
pub(super) fn bloom(i: &mut Ink, at: (f32, f32), k: f32, n: usize, wide: f32, petal: Color32, eye: Color32) {
    for m in 0..n {
        let d = dir(m as f32 / n as f32 * TAU + 0.2) * k;
        i.leaf(if m % 2 == 0 { petal } else { mix(petal, Color32::WHITE, 0.18) }, at, (at.0 + d.x, at.1 + d.y), k * wide);
    }
    i.dot(eye, at.0, at.1, k * 0.3);
}

pub(super) fn flowers(i: &mut Ink, k: usize) {
    let green = h(0x4f8f45);
    match k {
        // Mohn
        0 => {
            for (x, y, r) in [(-0.42, -0.1, 0.62), (0.42, -0.1, 0.62), (0.0, -0.46, 0.62), (0.0, 0.34, 0.6)] {
                i.dot(h(0xd9342b), x, y, r);
            }
            for t in [40.0, 130.0, 220.0, 310.0] {
                i.arc(h(0xa81f1f), 0.05, 0.0, 0.0, 0.6, (t - 20.0, t + 20.0));
            }
            i.dot(h(0x2b1d24), 0.0, 0.0, 0.32);
            for n in 0..10 {
                let d = dir(n as f32 / 10.0 * TAU) * 0.42;
                i.dot(h(0x2b1d24), d.x, d.y, 0.05);
            }
            i.dot(h(0x8fae62), 0.0, 0.0, 0.16);
        }
        // Rose
        1 => {
            i.leaf(green, (0.3, 0.5), (1.1, 0.86), 0.2);
            i.leaf(green, (-0.3, 0.5), (-1.1, 0.86), 0.2);
            for n in 0..5 {
                let d = dir(n as f32 / 5.0 * TAU + 0.3) * 0.42;
                i.dot(h(0xe0608e), d.x, d.y, 0.54);
            }
            i.dot(h(0xee86aa), 0.0, 0.0, 0.62);
            for (r, a) in [(0.48, 20.0), (0.32, 150.0), (0.16, 280.0)] {
                i.arc(h(0xb83a68), 0.08, 0.0, 0.0, r, (a, a + 230.0));
            }
        }
        // Tulpen
        2 => {
            for (x, t, c) in [(-0.5, -0.16, 0xf28a1f), (0.5, 0.16, 0xf28a1f), (0.0, 0.0, 0xf7b51f)] {
                i.curve(green, 0.1, [(x * 0.2, 1.12), (x * 0.4, 0.6), (x, 0.4), (x, -0.1)]);
                let mut j = i.sub(x, -0.42 + f32::abs(t), 0.44);
                j.blob(h(c), (-0.78, -0.9), &[[(-0.5, -0.6), (-0.3, -0.8), (0.0, -1.16)], [(0.3, -0.8), (0.5, -0.6), (0.78, -0.9)], [(1.0, 0.3), (0.6, 0.9), (0.0, 0.92)], [(-0.6, 0.9), (-1.0, 0.3), (-0.78, -0.9)]]);
                j.leaf(mix(h(c), Color32::WHITE, 0.35), (0.0, 0.8), (0.0, -1.0), 0.3);
            }
            i.leaf(h(0x6fae52), (0.0, 1.12), (-0.8, 0.3), 0.16);
            i.leaf(h(0x6fae52), (0.0, 1.12), (0.8, 0.3), 0.16);
        }
        // Kornblume
        3 => {
            for n in 0..9 {
                let t = n as f32 / 9.0 * TAU;
                let (d, a, b) = (dir(t) * 0.3, dir(t - 0.26) * 1.08, dir(t + 0.26) * 1.08);
                let m = dir(t) * 0.84;
                i.poly(if n % 2 == 0 { h(0x3f66d0) } else { h(0x5f86ea) }, &[(d.x * 0.4, d.y * 0.4), (a.x, a.y), (m.x, m.y), (b.x, b.y)]);
            }
            for n in 0..9 {
                let d = dir(n as f32 / 9.0 * TAU + 0.3) * 0.36;
                i.leaf(h(0x6a3fa8), (0.0, 0.0), (d.x, d.y), 0.07);
            }
            i.dot(h(0x3f2a78), 0.0, 0.0, 0.14);
        }
        // Lavendel
        4 => {
            for (x, lean) in [(-0.44, -0.26), (0.0, 0.0), (0.44, 0.26)] {
                i.curve(green, 0.07, [(x * 0.2, 1.12), (x * 0.5, 0.6), (x, 0.2), (x + lean * 0.6, -0.6)]);
                for n in 0..5 {
                    let t = n as f32 / 4.0;
                    let (px, py) = (x + lean * t * 0.9, 0.12 - 1.0 * t);
                    for s in [-1.0, 1.0] {
                        i.tilt(if n % 2 == 0 { h(0x7a55c8) } else { h(0x9a7ae0) }, px + 0.1 * s, py, 0.15, 0.1, 40.0 * s);
                    }
                }
                i.dot(h(0x7a55c8), x + lean * 1.05, -1.04, 0.09);
            }
        }
        // Gerbera
        _ => {
            bloom(i, (0.0, 0.0), 1.12, 16, 0.14, h(0xf2752a), h(0x6b3418));
            i.ring(h(0xffc93f), 0.07, 0.0, 0.0, 0.33);
        }
    }
}
