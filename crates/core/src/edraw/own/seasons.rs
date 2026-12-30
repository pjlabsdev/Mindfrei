//! Eigene Designvorlagen für die vier Jahreszeiten; in der Galerie bei den kreativen.

use super::*;

/// Jahreszeit, die das Design zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    /// große Kirschblüte, jeder Hauptast eine andere Frühlingsblume, blühende Zweige
    Spring,
    /// Sonne, Strandsachen und Wellen
    Summer,
    /// Kürbis, Fundstücke aus dem Wald, Zweige mit bunten Blättern
    Autumn,
    /// Schneekugel, verschneite Schilder, Strickschals
    Winter,
}

pub(super) const NAMED: [(Motif, &str); 4] = [
    (Motif::Season(Season::Spring), "Mulish"),
    (Motif::Season(Season::Summer), "Dosis"),
    (Motif::Season(Season::Autumn), "Vollkorn"),
    (Motif::Season(Season::Winter), "Cabin"),
];

const PLUM: P = c(0x5a2740);
const LEAF: P = c(0x2c3d2b);
const SAND: P = c(0x4a3420);
const WOOD: P = c(0x3f2a1a);
const NIGHT: P = c(0x173350);

pub(super) static DESIGNS: [D; 4] = [
    d(1050, "Frühling", 6, c(0xf3faf0), [l(4, c(0xfff5d8), P::NONE, 0.0, 0.0, PLUM), l(11, A, P::NONE, 0.0, 0.0, PLUM), plain(LEAF), plain(c(0x566653)), l(11, A, P::NONE, 0.0, 0.0, PLUM)], [4.0, 2.4, 1.8], c(0x8a6248)),
    d(1051, "Sommer", 6, c(0xfff5dc), [l(4, c(0xffd23f), P::NONE, 0.0, 0.0, c(0x5a3a00)), l(11, A, P::NONE, 0.0, 0.0, SAND), plain(SAND), plain(c(0x70593f)), l(11, A, P::NONE, 0.0, 0.0, SAND)], [4.0, 2.6, 2.0], c(0x2fa3b8)),
    d(1052, "Herbst", 6, c(0xfbf1e0), [l(3, c(0xdf7722), P::NONE, 0.0, 0.0, WHITE), l(11, A, P::NONE, 0.0, 0.0, WOOD), plain(WOOD), plain(c(0x6b5038)), l(11, A, P::NONE, 0.0, 0.0, WOOD)], [4.2, 2.6, 1.9], c(0x7a5234)),
    d(1053, "Winter", 6, c(0x21456a), [l(4, c(0xe4f3fc), P::NONE, 0.0, 0.0, NIGHT), l(11, A, P::NONE, 0.0, 0.0, NIGHT), plain(c(0xeef6fc)), plain(c(0xc9dcec)), l(11, A, P::NONE, 0.0, 0.0, NIGHT)], [4.6, 2.4, 1.8], c(0xe2616a)),
];

pub(super) static PALETTES: [Pal; 4] = [
    p(250, "Frühling", "Spring", [0xf2a2bf, 0xf7a3a0, 0xffe27a, 0xcdb6f0, 0xc9e6b0, 0xb0d6f5, 0xfbcadd, 0xa9dcc8, 0xffd0a0, 0xe0c4ee]),
    p(251, "Sommer", "Summer", [0xffd23f, 0xff9d8a, 0x86d8da, 0xffdd77, 0xffb877, 0xa9dfa4, 0xf9bcd4, 0x9fcdf5, 0xffcf9a, 0xd3e58a]),
    p(252, "Herbst", "Autumn", [0xdf7722, 0xf2a552, 0xdcc07a, 0xec907c, 0xc99a78, 0xc8d07c, 0xe0cbb0, 0xf3cf5b, 0xd98b5a, 0xb9b87a]),
    p(253, "Winter", "Winter", [0x9fd0ee, 0xbcdff5, 0xf5b3ad, 0xc4e6cc, 0xdccff5, 0xffe0a6, 0xf6efe2, 0xa8e0e0, 0xf3c6dc, 0xc5d2f0]),
];
