//! Eigene Designvorlagen für Projektmanagement: sachlich, wenige Farben, feine Linien, ohne
//! Schmuck. Der Hintergrund bleibt leer oder trägt nur ein kaum sichtbares Raster.

use super::*;

/// Aufbau eines Projektmanagement-Designs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Projektstrukturplan: gefüllte Teilprojekte, umrandete Arbeitspakete mit Farbkante
    Structure,
    /// Phasen in abgestuften Blautönen
    Phases,
    /// Vorlage für Entscheider: nur Schrift und Linien
    Board,
    /// Anlagenbau: Graphit mit einer Signalfarbe
    Plant,
    /// Maschinenbau: Stahlblau, feines Raster, Eckmarken
    Machine,
    /// Fertigung: helle Felder in Petrol
    Shop,
    /// Energie und Umwelt: ruhige Grün- und Blautöne
    Energy,
    /// Bauprojekt: Betongrau mit gedeckten Gewerkefarben
    Site,
    /// Leitstand: dunkel, für Bildschirm und Beamer
    Control,
    /// Konzern: klassisches Blau in drei Stufen
    Corporate,
}

impl Plan {
    /// Trägt das Design ein Raster im Hintergrund?
    pub fn grid(self) -> bool {
        matches!(self, Plan::Machine | Plan::Control)
    }
}

pub(super) const NAMED: [(Motif, &str); 10] = [
    (Motif::Plan(Plan::Structure), "IBM Plex Sans"),
    (Motif::Plan(Plan::Phases), "Source Sans 3"),
    (Motif::Plan(Plan::Corporate), "Open Sans"),
    (Motif::Plan(Plan::Board), "Public Sans"),
    (Motif::Plan(Plan::Plant), "Barlow"),
    (Motif::Plan(Plan::Machine), "Roboto"),
    (Motif::Plan(Plan::Shop), "Noto Sans"),
    (Motif::Plan(Plan::Site), "Archivo"),
    (Motif::Plan(Plan::Energy), "Mulish"),
    (Motif::Plan(Plan::Control), "Inter"),
];

const TEXT: P = c(0x25303b);
const SOFT: P = c(0x4d5964);

pub(super) static DESIGNS: [D; 10] = [
    d(1028, "Projektstrukturplan", 5, c(0xffffff), [l(1, c(0x1c2f42), P::NONE, 0.0, 3.0, WHITE), l(1, A, P::NONE, 0.0, 3.0, WHITE), l(1, WHITE, A, 1.0, 2.0, TEXT), plain(SOFT), l(1, A, P::NONE, 0.0, 3.0, WHITE)], [1.6, 1.3, 1.1], c(0x8b98a5)),
    d(1029, "Phasenplan", 5, c(0xffffff), [l(1, c(0x0f2d4a), P::NONE, 0.0, 4.0, WHITE), l(1, A, P::NONE, 0.0, 4.0, WHITE), plain(TEXT), plain(SOFT), l(1, A, P::NONE, 0.0, 4.0, WHITE)], [2.0, 1.5, 1.2], A),
    d(1030, "Konzern", 1, c(0xffffff), [l(2, c(0x0b2a4a), P::NONE, 0.0, 0.0, WHITE), l(2, A, P::NONE, 0.0, 0.0, WHITE), l(2, c(0xe6edf5), P::NONE, 0.0, 0.0, c(0x16314d)), plain(SOFT), l(2, A, P::NONE, 0.0, 0.0, WHITE)], [1.5, 1.2, 1.0], c(0x7f95ab)),
    d(1031, "Lenkungsausschuss", 1, c(0xffffff), [l(2, A, P::NONE, 0.0, 0.0, WHITE), l(2, WHITE, A, 2.0, 0.0, c(0x14233a)), plain(TEXT), plain(SOFT), l(2, WHITE, A, 2.0, 0.0, c(0x14233a))], [1.2, 1.0, 0.8], c(0x6d7885)),
    d(1032, "Anlagenbau", 1, c(0xf7f8f8), [l(2, c(0x2d3338), A, 0.0, 0.0, WHITE), l(2, c(0x454d54), A, 0.0, 0.0, WHITE), plain(c(0x2d3338)), plain(c(0x565f66)), l(2, c(0x454d54), A, 0.0, 0.0, WHITE)], [1.8, 1.4, 1.1], c(0x7b858d)),
    d(1033, "Maschinenbau", 1, c(0xfbfcfd), [l(2, c(0x2f4a60), P::NONE, 0.0, 0.0, WHITE), l(2, WHITE, A, 1.2, 0.0, c(0x23394b)), l(2, c(0xf0f4f7), c(0xc4d0da), 0.9, 0.0, c(0x2a3a47)), plain(SOFT), l(2, WHITE, A, 1.2, 0.0, c(0x23394b))], [1.5, 1.2, 1.0], A),
    d(1034, "Fertigung", 1, c(0xffffff), [l(1, c(0x0e4a54), P::NONE, 0.0, 6.0, WHITE), l(1, c(0xe7f1f2), A, 1.1, 5.0, c(0x0e3f48)), plain(c(0x24383c)), plain(c(0x4c6166)), l(1, c(0xe7f1f2), A, 1.1, 5.0, c(0x0e3f48))], [1.7, 1.3, 1.1], A),
    d(1035, "Bauprojekt", 5, c(0xf6f5f3), [l(2, c(0x3d3b38), P::NONE, 0.0, 0.0, WHITE), l(2, WHITE, A, 1.0, 0.0, c(0x2e2c29)), l(2, WHITE, c(0xd5d1cb), 0.9, 0.0, c(0x3a3834)), plain(c(0x5c5852)), l(2, WHITE, A, 1.0, 0.0, c(0x2e2c29))], [1.6, 1.3, 1.0], c(0x99938a)),
    d(1036, "Energie und Umwelt", 4, c(0xffffff), [l(1, c(0x17443a), P::NONE, 0.0, 8.0, WHITE), l(1, A, P::NONE, 0.0, 7.0, WHITE), plain(c(0x223a34)), plain(c(0x4b615b)), l(1, A, P::NONE, 0.0, 7.0, WHITE)], [1.9, 1.5, 1.2], A),
    d(1037, "Leitstand", 1, c(0x1e242a), [l(1, c(0x35414c), A, 1.4, 3.0, c(0xf4f7f9)), l(1, c(0x2a333c), A, 0.0, 3.0, c(0xeef2f5)), plain(c(0xdbe2e8)), plain(c(0xafbac3)), l(1, c(0x2a333c), A, 0.0, 3.0, c(0xeef2f5))], [1.4, 1.2, 1.0], c(0x6f7f8c)),
];

pub(super) static PALETTES: [Pal; 10] = [
    p(228, "Projektstrukturplan", "Work breakdown", [0x1c2f42, 0x2b5c8a, 0x2f7070, 0x6b5b95, 0x9a5b2c, 0x4f6272, 0x3f7a4f, 0x8f3f4a, 0x7a6a2a, 0x5a6470]),
    p(229, "Phasenplan", "Phase plan", [0x0f2d4a, 0x17406b, 0x1f5286, 0x2a659c, 0x3673ab, 0x3d78ad, 0x2f6f86, 0x3f6a7f, 0x4f6f9a, 0x5a6f84]),
    p(230, "Konzern", "Corporate", [0x1f5c99, 0x0b2a4a, 0x4a7fb5, 0x5f7488, 0x2f7f8f, 0x7a8896, 0x3f5f8f, 0x8a6f3a, 0x8f4f4f, 0x4f7f5f]),
    p(231, "Lenkungsausschuss", "Steering committee", [0x1b365d, 0x5a6b80, 0x8c6b2f, 0x7a2f3a, 0x2f6a5a, 0x4a4a4a, 0x3f6f9f, 0x6a5a7f, 0x8a5a3a, 0x7f8a94]),
    p(232, "Anlagenbau", "Plant engineering", [0xe07b1a, 0x454d54, 0x3f6f8f, 0xb8452f, 0x4f7f5a, 0xc79a1f, 0x6f7a82, 0x8a5a3a, 0x5a5f8a, 0x2f7f7f]),
    p(233, "Maschinenbau", "Mechanical engineering", [0x4a6f8c, 0x2f4a60, 0xa8552f, 0x5f7f5a, 0x8a7430, 0x6a6f8f, 0x3f7f86, 0x8f4f55, 0x7a8894, 0x55606a]),
    p(234, "Fertigung", "Manufacturing", [0x1d7480, 0x0e4a54, 0xc0692a, 0x5a7f3f, 0x8a6a1f, 0x4f6a9a, 0x8a4a5a, 0x5f7378, 0x3f8f7a, 0x6f5f8a]),
    p(235, "Bauprojekt", "Construction project", [0x3d3b38, 0xb5762a, 0x4f6f86, 0x8a4b3a, 0x64784a, 0x7a7168, 0x3f7a78, 0x9a8a3a, 0x6a5a78, 0x55524e]),
    p(236, "Energie und Umwelt", "Energy and environment", [0x17443a, 0x2f7a5f, 0x2b6c86, 0x5f7a2f, 0x3f8080, 0x8a7a2a, 0x4a6a9a, 0x9a5f3a, 0x5a6f66, 0x7a5a7a]),
    p(237, "Leitstand", "Control room", [0x5fb3c8, 0x8fa3b3, 0xd9a24a, 0x7fb88a, 0xd9796a, 0x9a94cf, 0x6fa0d9, 0xc9b86a, 0xb58fb0, 0xaab4bc]),
];
