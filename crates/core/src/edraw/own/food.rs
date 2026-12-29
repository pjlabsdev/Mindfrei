//! Eigene Designvorlagen rund um Lebensmittel und Ernährung. In der Galerie stehen sie bei den
//! kreativen; die Nummern folgen auf die Projektmanagement-Designs, damit alte Dateien gelten.

use super::*;

/// Bildidee eines Ernährungs-Designs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Food {
    /// Erntekorb in der Mitte, jeder Hauptast ein anderes Gemüse
    Harvest,
    /// Zitrusscheiben und Safttropfen
    Citrus,
    /// Speisetafel mit Kreidezeichnungen
    Chalkboard,
    /// gedeckter Tisch: Teller, Besteck, Holzbrettchen auf Karostoff
    Table,
}

pub(super) const NAMED: [(Motif, &str); 4] = [
    (Motif::Food(Food::Harvest), "Nunito"),
    (Motif::Food(Food::Citrus), "Poppins"),
    (Motif::Food(Food::Chalkboard), "Patrick Hand"),
    (Motif::Food(Food::Table), "Zilla Slab"),
];

const SOIL: P = c(0x3d3222);
const PEEL: P = c(0x40280f);
const CHALK: P = c(0xf4f1e6);
const BOARD: P = c(0x2f3734);
const CRUST: P = c(0x35220f);
const CARD: P = c(0xfffdf7);

pub(super) static DESIGNS: [D; 4] = [
    d(1038, "Erntezeit", 6, c(0xfbf6e8), [l(1, c(0x8d5a2b), P::NONE, 0.0, 12.0, c(0xfffaf0)), l(11, A, P::NONE, 0.0, 0.0, WHITE), plain(SOIL), plain(c(0x64573f)), l(11, A, P::NONE, 0.0, 0.0, WHITE)], [4.6, 2.6, 1.8], c(0x5f8a38)),
    d(1039, "Zitrusfrisch", 6, c(0xfffbea), [l(4, c(0xfffaf0), A, 3.0, 0.0, PEEL), l(11, A, P::NONE, 0.0, 0.0, PEEL), plain(PEEL), plain(c(0x6b5334)), l(11, A, P::NONE, 0.0, 0.0, PEEL)], [5.0, 3.0, 2.0], A),
    d(1040, "Bistrotafel", 6, c(0x29302d), [l(1, BOARD, CHALK, 2.2, 10.0, CHALK), l(1, BOARD, A, 1.8, 4.0, CHALK), plain(CHALK), plain(c(0xd3d3c8)), l(1, BOARD, A, 1.8, 4.0, CHALK)], [3.2, 2.2, 1.7], A),
    d(1041, "Gedeckter Tisch", 5, c(0xfdfefe), [l(4, WHITE, A, 2.0, 0.0, CRUST), l(1, A, P::NONE, 0.0, 9.0, CRUST), l(1, CARD, A, 1.0, 4.0, CRUST), l(1, CARD, A, 0.8, 4.0, CRUST), l(1, A, P::NONE, 0.0, 9.0, CRUST)], [3.6, 2.6, 2.0], c(0xc23b33)),
];

pub(super) static PALETTES: [Pal; 4] = [
    p(238, "Erntezeit", "Harvest time", [0x8d5a2b, 0xcf3a2b, 0xd96a16, 0x67397a, 0x5c8a2a, 0xa82c5a, 0x2f7446, 0xb58a1c, 0x7a4b2a, 0x4f6b3a]),
    p(239, "Zitrusfrisch", "Fresh citrus", [0xf59a1b, 0xffa630, 0xb4d64a, 0xff9080, 0xffd83b, 0xff8b4a, 0x8fcf6a, 0xffc06a, 0xe8e05a, 0xffb3a0]),
    p(240, "Bistrotafel", "Bistro board", [0xf4f1e6, 0xffd878, 0xffa58f, 0xa9e0a0, 0x9fd6f2, 0xf5b5d8, 0xffc48a, 0xcdbcf5, 0xe6ee9c, 0x9ce8d6]),
    p(241, "Gedeckter Tisch", "Set table", [0x2f6da3, 0xe5bf88, 0xd59a62, 0xcf9474, 0xdcb566, 0xc58f5e, 0x6fa348, 0xd9584a, 0xe2ae45, 0x8f6a45]),
];
