//! Eigene Designvorlagen mit Tieren vom Bauernhof; in der Galerie bei den kreativen.

use super::*;

/// Bildidee eines Tier-Designs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Animals {
    /// Henne im Nest, schlüpfende Küken an den Hauptästen, Hühnerspuren als Linien
    Henhouse,
    /// Schweinegesicht, Ferkel und Ringelschwänze zwischen Klee
    Pigs,
    /// Kuh, Fellflecken und Glocken vor Bergen
    Cows,
    /// Scheune, jeder Hauptast ein anderes Tier
    Farm,
}

pub(super) const NAMED: [(Motif, &str); 4] = [
    (Motif::Animals(Animals::Henhouse), "Signika"),
    (Motif::Animals(Animals::Pigs), "Rubik"),
    (Motif::Animals(Animals::Cows), "Bitter"),
    (Motif::Animals(Animals::Farm), "Arvo"),
];

const BARK: P = c(0x3f2a1c);
const PLUM: P = c(0x4d2430);
const HIDE: P = c(0x4a3226);

pub(super) static DESIGNS: [D; 4] = [
    d(1042, "Hühnerhof", 5, c(0xfdf5e0), [l(3, c(0xfffefa), c(0xb98d5f), 1.6, 0.0, BARK), l(11, A, c(0x9b7650), 1.3, 0.0, BARK), plain(BARK), plain(c(0x6b5440)), l(11, A, c(0x9b7650), 1.3, 0.0, BARK)], [3.4, 2.4, 1.8], c(0xd9772f)),
    d(1043, "Glücksschwein", 5, c(0xf2f8e4), [l(4, c(0xf8b4bf), P::NONE, 0.0, 0.0, PLUM), l(11, A, P::NONE, 0.0, 0.0, PLUM), plain(c(0x3d2a2e)), plain(c(0x675157)), l(11, A, P::NONE, 0.0, 0.0, PLUM)], [3.4, 2.4, 1.8], c(0xe0788c)),
    d(1044, "Almwiese", 5, c(0xf5faf3), [l(4, c(0xfffdf9), HIDE, 2.0, 0.0, HIDE), l(1, c(0xfffdf9), HIDE, 1.4, 13.0, c(0x35241b)), plain(c(0x33291f)), plain(c(0x5d5145)), l(1, c(0xfffdf9), HIDE, 1.4, 13.0, c(0x35241b))], [4.4, 3.0, 2.2], A),
    d(1045, "Bauernhof", 6, c(0xf3f8ea), [l(2, c(0xb0392d), c(0xfff8ec), 2.4, 0.0, WHITE), l(11, A, P::NONE, 0.0, 0.0, BARK), plain(BARK), plain(c(0x6b5440)), l(11, A, P::NONE, 0.0, 0.0, BARK)], [4.6, 3.0, 2.2], c(0xb58a58)),
];

pub(super) static PALETTES: [Pal; 4] = [
    p(242, "Hühnerhof", "Henhouse", [0xd9772f, 0xf0cba2, 0xdca273, 0xbcd8d0, 0xf9edd2, 0xcfd09b, 0xe9b98c, 0xa9c8c4, 0xf2dcb8, 0xc98f62]),
    p(243, "Glücksschwein", "Lucky pig", [0xe0788c, 0xf7a8b6, 0xf6c0a4, 0xeb95a5, 0xf9ccd4, 0xdfa793, 0xf4b3c8, 0xeeb09a, 0xf3a0a0, 0xe7c1b0]),
    p(244, "Almwiese", "Alpine pasture", [0xc58a2c, 0xc23a30, 0x2f6fb0, 0x4f8f3a, 0xd9822b, 0x7d4fa0, 0x1f8a86, 0xb8407a, 0x8a6a2c, 0x4a5fa8]),
    p(245, "Bauernhof", "Farmyard", [0xb0392d, 0xf2b872, 0xf6b3bc, 0xcfdbe0, 0xcfdd9f, 0xffd960, 0xdba877, 0xa8cfe0, 0xe8c39a, 0xc9b8dc]),
];
