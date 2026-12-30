//! Eigene Designvorlagen, die jeweils ein einzelnes Gericht sind; in der Galerie bei den kreativen.

use super::*;

/// Bildidee eines Gerichte-Designs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snack {
    /// Burger, dessen Fleisch den Text trägt; jeder Hauptast eine Zutat, Ketchup und Senf als Linien
    Burger,
    /// Pizza, Stücke mit verschiedenem Belag, Käsefäden
    Pizza,
    /// Spiegelei mit dem Text im Dotter, kleine Eier an den Hauptästen
    Egg,
    /// Wassermelone mit Schale und Kernen
    Melon,
}

pub(super) const NAMED: [(Motif, &str); 4] = [
    (Motif::Snack(Snack::Burger), "Lexend"),
    (Motif::Snack(Snack::Pizza), "Merriweather"),
    (Motif::Snack(Snack::Egg), "Outfit"),
    (Motif::Snack(Snack::Melon), "Comic Neue"),
];

const BARK: P = c(0x3f2a1c);
const DOUGH: P = c(0xfbead0);
const YOLK: P = c(0x4a2c08);
const SEED: P = c(0x3a1820);

pub(super) static DESIGNS: [D; 4] = [
    d(1046, "Burger", 6, c(0xfdf3e1), [l(1, c(0x5e3725), P::NONE, 0.0, 12.0, WHITE), l(11, A, P::NONE, 0.0, 0.0, BARK), plain(BARK), plain(c(0x6b5440)), l(11, A, P::NONE, 0.0, 0.0, BARK)], [3.6, 2.4, 1.8], c(0xd2402f)),
    d(1047, "Pizza", 6, c(0x4a3327), [l(4, c(0xffe2a0), P::NONE, 0.0, 0.0, c(0x4a2310)), l(11, A, P::NONE, 0.0, 0.0, c(0x3a2015)), plain(DOUGH), plain(c(0xdcc7ac)), l(11, A, P::NONE, 0.0, 0.0, c(0x3a2015))], [4.6, 3.0, 2.2], c(0xffd06a)),
    d(1048, "Spiegelei", 5, c(0xd3eaf2), [l(3, c(0xffc42e), P::NONE, 0.0, 0.0, YOLK), l(11, c(0xfffefb), A, 1.0, 0.0, c(0x3a2f22)), plain(c(0x26414c)), plain(c(0x48626d)), l(11, c(0xfffefb), A, 1.0, 0.0, c(0x3a2f22))], [4.4, 3.0, 2.2], A),
    d(1049, "Wassermelone", 6, c(0xeaf7ec), [l(4, c(0xee4b63), c(0x2c7a3a), 3.0, 0.0, WHITE), l(11, A, c(0x3a8a45), 2.6, 0.0, SEED), plain(c(0x24382a)), plain(c(0x4b6152)), l(11, A, c(0x3a8a45), 2.6, 0.0, SEED)], [4.4, 3.0, 2.2], c(0x3a8a45)),
];

pub(super) static PALETTES: [Pal; 4] = [
    p(246, "Burger", "Burger", [0xb5651d, 0xf28f7c, 0xbcd46a, 0xffd257, 0xdcaed6, 0x93d3a0, 0xebb676, 0xf7b267, 0xa9d6c8, 0xf4a6a0]),
    p(247, "Pizza", "Pizza", [0xffd06a, 0xef8a6a, 0xa9c97a, 0xead2ac, 0xf4c552, 0xd8b6cf, 0xdba06c, 0xf2a65a, 0xbfd8a6, 0xe9b7a0]),
    p(248, "Spiegelei", "Fried egg", [0xffc42e, 0xffb01f, 0xf58a2e, 0xffd23f, 0xe9742b, 0xf2a93a, 0xffc65c, 0xf79a4a, 0xf4b942, 0xe88a3c]),
    p(249, "Wassermelone", "Watermelon", [0xee4b63, 0xff8a98, 0xffb968, 0xffe271, 0xf9b4c2, 0xffa184, 0xffcdb0, 0xff9fb0, 0xffd08a, 0xf7c9a0]),
];
