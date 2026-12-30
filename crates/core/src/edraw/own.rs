//! Eigene Designvorlagen von Mindfrei: jede erzählt eine kleine Bildidee (Linienplan, Sternbild,
//! Leiterplatte, Buntglas …). Formen, Farben und Schriften stehen hier; was darüber hinausgeht
//! – Hintergrundbild, besondere Linien und Ränder –, zeichnet die Oberfläche nach dem [`Motif`].

use super::{B, D, E, L, P, Pal};

mod animals;
mod business;
mod food;
mod ideas;
mod project;
mod school;
mod seasons;
mod snacks;
mod worlds;
pub use animals::Animals;
pub use business::Office;
pub use food::Food;
pub use ideas::Idea;
pub use project::Plan;
pub use school::School;
pub use seasons::Season;
pub use snacks::Snack;
pub use worlds::World;

/// Bildidee eines eigenen Designs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motif {
    /// Liniennetzplan mit Stationen und Fluss
    Metro,
    /// Sternbild am Nachthimmel
    Stars,
    /// technische Zeichnung mit Maßlinien
    Drafting,
    /// Leiterplatte mit Chips und Lötaugen
    Circuit,
    /// gepresste Pflanzen: Ranken mit Blättern
    Herbarium,
    /// Zweifarbdruck mit versetzten Farben und Rasterpunkten
    Riso,
    /// mit Gold geflickte Keramik
    Kintsugi,
    /// gefaltetes Papier
    Folded,
    /// Leuchtröhren vor einer Ziegelwand
    Neon,
    /// Wanderkarte mit Höhenlinien und Wegweisern
    Contours,
    /// Stoff, Flicken und Garn
    Stitched,
    /// Bleiglasfenster
    Glass,
    /// Luftblasen und Wellen unter Wasser
    DeepSea,
    /// Korkwand mit Zetteln, Nadeln und Schnur
    Pinboard,
    /// Pixelgrafik
    Pixel,
    /// eines der Business-Designs
    Office(Office),
    /// eines der Projektmanagement-Designs
    Plan(Plan),
    /// eines der Designs für Lebensmittel und Ernährung
    Food(Food),
    /// eines der Designs mit Tieren vom Bauernhof
    Animals(Animals),
    /// eines der Designs, die ein einzelnes Gericht sind
    Snack(Snack),
    /// eine der vier Jahreszeiten
    Season(Season),
    /// eines der Designs für Feste, Ausflüge und Orte
    Idea(Idea),
    /// eines der Designs für Sport, Bühne, Natur und Länder
    World(World),
    /// eines der Designs für Lehrkräfte, Schülerinnen und Schüler
    School(School),
}

/// Erste Nummer der eigenen Designs; darunter liegen die übrigen Vorlagen.
const FIRST: u16 = 1001;

const NAMED: [(Motif, &str); 15] = [
    (Motif::Metro, "Barlow"),
    (Motif::Stars, "Josefin Sans"),
    (Motif::Glass, "Alegreya"),
    (Motif::Circuit, "JetBrains Mono"),
    (Motif::Pinboard, "Kalam"),
    (Motif::Riso, "Space Grotesk"),
    (Motif::DeepSea, "Quicksand"),
    (Motif::Herbarium, "Lora"),
    (Motif::Neon, "Comfortaa"),
    (Motif::Contours, "Overpass"),
    (Motif::Folded, "Urbanist"),
    (Motif::Kintsugi, "Spectral"),
    (Motif::Stitched, "Shantell Sans"),
    (Motif::Drafting, "IBM Plex Mono"),
    (Motif::Pixel, "Space Mono"),
];

fn entry(id: u16) -> Option<&'static (Motif, &'static str)> {
    NAMED.iter().chain(&business::NAMED).chain(&project::NAMED).chain(&food::NAMED).chain(&animals::NAMED).chain(&snacks::NAMED).chain(&seasons::NAMED).chain(&ideas::NAMED).chain(&worlds::NAMED).chain(&school::NAMED).nth(id.checked_sub(FIRST)? as usize)
}

/// Bildidee eines Designs; None bei den übrigen Vorlagen.
pub fn motif(id: u16) -> Option<Motif> {
    entry(id).map(|e| e.0)
}

/// Gruppen der Galerie in ihrer Reihenfolge; „Klassisch“ sind die übrigen Vorlagen.
pub const GROUPS: [&str; 12] = ["Kreativ", "Essen", "Tiere", "Natur", "Feste", "Reisen und Orte", "Sport", "Bühne und Technik", "Schule", "Business", "Projektmanagement", "Klassisch"];

/// Gruppe eines eigenen Designs in der Galerie, eine aus [`GROUPS`].
pub fn group(id: u16) -> Option<&'static str> {
    motif(id).map(|m| match m {
        Motif::Office(_) => "Business",
        Motif::Plan(_) => "Projektmanagement",
        Motif::Food(_) | Motif::Snack(_) => "Essen",
        Motif::Animals(_) => "Tiere",
        Motif::Season(_) => "Natur",
        Motif::Idea(i) => match i {
            Idea::Easter | Idea::Christmas | Idea::Wedding | Idea::Party | Idea::Concert | Idea::Festival => "Feste",
            Idea::Hiking | Idea::Mountains | Idea::Seaside | Idea::Sunrise | Idea::Sunset | Idea::Countryside | Idea::River => "Natur",
            Idea::Travel | Idea::Church | Idea::Mosque | Idea::City => "Reisen und Orte",
        },
        Motif::World(w) => match w {
            World::Skiing | World::Bodybuilding | World::Running | World::Tennis | World::Football | World::Triathlon => "Sport",
            World::Singing | World::Dancing | World::Computer | World::Movie | World::Theater => "Bühne und Technik",
            World::Forest | World::Palms | World::Jungle | World::Flowers => "Natur",
            World::Azores | World::Pyramids | World::China | World::Japan => "Reisen und Orte",
        },
        Motif::School(_) => "Schule",
        _ => "Kreativ",
    })
}

/// Bringt das Design einen eigenen Hintergrund mit? Die meisten sachlichen lassen die Fläche leer.
pub fn backdrop(id: u16) -> bool {
    motif(id).is_some_and(|m| !matches!(m, Motif::Plan(o) if !o.grid()))
}

/// Alle eigenen Designs: erst die kreativen, dann die für Geschäftliches und Projekte.
pub(super) fn designs() -> impl Iterator<Item = &'static D> {
    DESIGNS.iter().chain(&business::DESIGNS).chain(&project::DESIGNS).chain(&food::DESIGNS).chain(&animals::DESIGNS).chain(&snacks::DESIGNS).chain(&seasons::DESIGNS).chain(&ideas::DESIGNS).chain(&worlds::DESIGNS).chain(&school::DESIGNS)
}

pub(super) fn palettes() -> impl Iterator<Item = &'static Pal> {
    PALETTES.iter().chain(&business::PALETTES).chain(&project::PALETTES).chain(&food::PALETTES).chain(&animals::PALETTES).chain(&snacks::PALETTES).chain(&seasons::PALETTES).chain(&ideas::PALETTES).chain(&worlds::PALETTES).chain(&school::PALETTES)
}

/// Schrift, die ein eigenes Design mitbringt.
pub fn font(id: u16) -> Option<&'static str> {
    entry(id).map(|e| e.1)
}

/// Farbe des Hauptasts (bzw. Akzent 1)
const A: P = P::t(3, 0, 0);
const WHITE: P = P::fixed(0xffff_ffff);

const fn c(rgb: u32) -> P {
    P::fixed(0xff00_0000 | rgb)
}

/// Ebene: Form, Füllung, Rand, Randstärke, Eckenradius, Schrift
const fn l(shape: u8, fill: P, line: P, lw: f32, round: f32, text: P) -> L {
    L { shape, fill, fill2: P::NONE, line, lw, round, text, hand: false, shadow: false }
}

/// Text ohne Fläche
const fn plain(text: P) -> L {
    l(6, P::NONE, A, 2.0, 0.0, text)
}

#[allow(clippy::too_many_arguments)]
const fn d(id: u16, name: &'static str, cycle: u8, bg: P, levels: [L; 5], w: [f32; 3], line: P) -> D {
    D {
        id,
        name,
        palette: id - 800,
        rainbow: cycle > 1,
        cycle,
        bg,
        paper: false,
        levels,
        // Linienart 10 = Kurve; das Motiv führt sie selbst weiter aus
        edges: [E { style: 10, taper: false, w: w[0], col: line }, E { style: 10, taper: false, w: w[1], col: line }, E { style: 10, taper: false, w: w[2], col: line }],
        boundary: B { fill: A, line: A, lw: 2.0, round: 10.0, dash: true },
        sum_line: B { fill: P::NONE, line: A, lw: 2.5, round: 8.0, dash: false },
        sum_topic: levels[1],
        callout: levels[1],
        relation: B { fill: P::NONE, line: levels[2].text, lw: 2.0, round: 3.0, dash: true },
        fonts: [22.0, 16.0, 13.0, 15.0, 13.0],
    }
}

const NAVY: P = c(0x1d2b3a);
const INK: P = c(0x26231f);

static DESIGNS: &[D] = &[
    d(1001, "Liniennetz", 8, c(0xf7f5ef), [l(11, WHITE, NAVY, 5.0, 0.0, NAVY), l(11, WHITE, A, 4.0, 0.0, NAVY), plain(NAVY), plain(NAVY), l(1, NAVY, P::NONE, 0.0, 4.0, WHITE)], [7.0, 5.0, 3.5], A),
    d(1002, "Sternbild", 6, c(0x0b1030), [l(4, A, P::NONE, 0.0, 0.0, c(0x2a2140)), l(11, c(0x1a2252), A, 1.4, 0.0, c(0xf4f2ff)), plain(c(0xe2e6ff)), plain(c(0xc3cbf5)), l(11, c(0x1a2252), A, 1.4, 0.0, c(0xf4f2ff))], [1.6, 1.2, 1.0], A),
    d(1003, "Buntglas", 7, c(0xfaf6ec), [l(10, A, NAVY, 5.0, 0.0, WHITE), l(1, A, NAVY, 4.0, 6.0, WHITE), plain(INK), plain(INK), l(1, A, NAVY, 4.0, 6.0, WHITE)], [7.0, 5.0, 4.0], A),
    d(1004, "Platine", 5, c(0x0b3a2d), [l(1, c(0x14191b), c(0x3a4448), 1.5, 4.0, c(0xf2f5f0)), l(1, c(0x1d2527), c(0x3a4448), 1.2, 3.0, c(0xf2f5f0)), plain(c(0xe4f3ea)), plain(c(0xc2dccd)), l(1, c(0x1d2527), A, 1.2, 3.0, c(0xf2f5f0))], [4.0, 3.0, 2.2], A),
    d(1005, "Pinnwand", 5, c(0xdcb788), [l(1, c(0xfffdf5), P::NONE, 0.0, 2.0, INK), l(1, A, P::NONE, 0.0, 1.0, INK), l(1, c(0xfffaf0), P::NONE, 0.0, 1.0, INK), l(1, c(0xfffaf0), P::NONE, 0.0, 1.0, INK), l(1, A, P::NONE, 0.0, 1.0, INK)], [2.4, 1.8, 1.4], c(0xb8322a)),
    d(1006, "Risodruck", 3, c(0xfbf5e6), [l(1, A, c(0x2a3a8c), 2.0, 8.0, WHITE), l(1, A, c(0x2a3a8c), 1.6, 6.0, c(0x1c2456)), plain(c(0x1c2456)), plain(c(0x1c2456)), l(1, A, c(0x2a3a8c), 1.6, 6.0, c(0x1c2456))], [4.5, 3.0, 2.0], A),
    d(1007, "Tiefsee", 5, c(0x0e6480), [l(4, c(0x0b3f63), A, 2.4, 0.0, WHITE), l(11, c(0x0a3556), A, 1.8, 0.0, WHITE), plain(c(0xe9fbff)), plain(c(0xcdeef7)), l(11, c(0x0a3556), A, 1.8, 0.0, WHITE)], [5.0, 3.2, 2.2], A),
    d(1008, "Herbarium", 5, c(0xf7f1df), [l(3, A, c(0x2b3d2a), 1.5, 0.0, c(0xfbf6e6)), l(24, A, P::NONE, 0.0, 0.0, WHITE), plain(c(0x33402c)), plain(c(0x5a6350)), l(1, c(0xfffbee), A, 1.4, 3.0, c(0x33402c))], [3.6, 2.2, 1.6], c(0x5f7a45)),
    d(1009, "Leuchtreklame", 6, c(0x1b1522), [l(11, c(0x241b30), A, 3.0, 0.0, WHITE), l(1, c(0x211929), A, 2.4, 10.0, WHITE), plain(c(0xf3ecff)), plain(c(0xcfc3e0)), l(1, c(0x211929), A, 2.0, 10.0, WHITE)], [3.0, 2.2, 1.7], A),
    d(1010, "Höhenlinien", 1, c(0xeef0dd), [l(11, c(0x2f5d43), c(0xfbfaf0), 2.0, 0.0, WHITE), l(2, A, c(0x2b2b26), 1.5, 0.0, c(0x23231f)), plain(c(0x2f3527)), plain(c(0x4c5341)), l(2, A, c(0x2b2b26), 1.5, 0.0, c(0x23231f))], [3.2, 2.4, 1.8], c(0xc2412d)),
    d(1011, "Faltpapier", 7, c(0xf1ece4), [l(9, A, P::NONE, 0.0, 0.0, WHITE), l(2, A, P::NONE, 0.0, 0.0, WHITE), plain(c(0x37323c)), plain(c(0x5b5561)), l(2, A, P::NONE, 0.0, 0.0, WHITE)], [8.0, 5.0, 3.5], A),
    d(1012, "Kintsugi", 1, c(0x20272b), [l(1, c(0x7c2d2a), A, 2.2, 16.0, c(0xfdf3dd)), l(1, c(0x344147), A, 1.5, 9.0, c(0xf6efe0)), plain(c(0xefe7d6)), plain(c(0xcfc8b8)), l(1, c(0x344147), A, 1.5, 9.0, c(0xf6efe0))], [3.2, 2.2, 1.5], A),
    d(1013, "Stickerei", 6, c(0xeee5d4), [l(3, A, P::NONE, 0.0, 0.0, WHITE), l(1, A, P::NONE, 0.0, 9.0, WHITE), plain(c(0x43382f)), plain(c(0x65584c)), l(1, A, P::NONE, 0.0, 9.0, WHITE)], [3.4, 2.6, 2.0], A),
    d(1014, "Konstruktionsplan", 1, c(0x15457d), [l(2, c(0x0f3769), A, 2.2, 0.0, WHITE), l(2, c(0x123d72), A, 1.5, 0.0, WHITE), l(5, P::NONE, A, 1.0, 0.0, c(0xe6f1ff)), l(5, P::NONE, A, 0.8, 0.0, c(0xc9defa)), l(2, c(0x123d72), A, 1.2, 0.0, WHITE)], [1.8, 1.3, 1.0], A),
    d(1015, "Pixelwelt", 6, c(0xbfe7fb), [l(2, A, c(0x1f1d36), 4.0, 0.0, WHITE), l(2, A, c(0x1f1d36), 4.0, 0.0, c(0x1f1d36)), l(2, WHITE, c(0x1f1d36), 2.0, 0.0, c(0x1f1d36)), l(2, WHITE, c(0x1f1d36), 2.0, 0.0, c(0x1f1d36)), l(2, A, c(0x1f1d36), 4.0, 0.0, c(0x1f1d36))], [6.0, 4.0, 4.0], c(0x1f1d36)),
];

const fn p(id: u16, name: &'static str, en: &'static str, acc: [u32; 10]) -> Pal {
    Pal { id, name, en, acc }
}

static PALETTES: &[Pal] = &[
    p(201, "Liniennetz", "Transit map", [0x1d2b3a, 0xe4412e, 0x1f7bd6, 0x22a35a, 0xf2a900, 0x8e44ad, 0x00a3a3, 0xd6336c, 0x8a6240, 0x5f6b7a]),
    p(202, "Sternbild", "Constellation", [0xffe6a8, 0x9ad1ff, 0xffd27a, 0xc5b3ff, 0x8ff0d9, 0xffb3c7, 0xf7f4ff, 0xa8b8ff, 0xffc49a, 0xd8f59a]),
    p(203, "Buntglas", "Stained glass", [0x8e1f3d, 0x1f5fa8, 0xc0392b, 0x1f7f56, 0xb5651d, 0x6b3fa0, 0x137c8b, 0xa6286a, 0x3f6b1f, 0x33479e]),
    p(204, "Platine", "Circuit board", [0xe9c25a, 0xe9c25a, 0x7fe3a6, 0xf0945c, 0x86d3ee, 0xf4e28c, 0xc9a4f0, 0xf28b8b, 0xa8e063, 0xd9d9d9]),
    p(205, "Pinnwand", "Pinboard", [0xb8322a, 0xffe36e, 0xffb3c1, 0xa9e5bb, 0xa8d8f5, 0xffc78a, 0xd6c1f5, 0xf5f0a0, 0xc5ecd9, 0xf7c5a0]),
    p(206, "Risodruck", "Riso print", [0xe83e5f, 0xff8597, 0xffcf3f, 0x6fcbb8, 0x7f9bff, 0xff9a5a, 0xb9a3f0, 0x9ad66b, 0xf7a6cf, 0x62c4e8]),
    p(207, "Tiefsee", "Deep sea", [0xa7f3ee, 0x5ff0d8, 0xffb38a, 0xf9e27a, 0xff9fc4, 0x9fd0ff, 0xc9b6ff, 0xa6f59c, 0xffd0b0, 0x7fe0ff]),
    p(208, "Herbarium", "Herbarium", [0x3f5b3a, 0x5c7a3a, 0x9a4f32, 0x7b5a86, 0x2f6f62, 0x92701c, 0xa03f52, 0x4d6b8a, 0x6d6a2f, 0x7a4b2a]),
    p(209, "Leuchtreklame", "Neon sign", [0xff4fa3, 0x38e8ff, 0xffd447, 0x7dff6a, 0xff6b4a, 0xb98bff, 0xff4fa3, 0x4fffc8, 0x6aa8ff, 0xffa3e0]),
    p(210, "Höhenlinien", "Trail map", [0xf6c51d, 0xc2412d, 0x2f5d43, 0x3b7ea1, 0x8a6a3b, 0x7da453, 0xd98324, 0x5b4a8a, 0x4f6f6b, 0xa8443e]),
    p(211, "Faltpapier", "Folded paper", [0xd6455d, 0x2a7f9e, 0xd9772b, 0x5a8f3c, 0x7a4fa3, 0xc23a78, 0x2f62b5, 0x1f8f7a, 0xa8641f, 0x59606e]),
    p(212, "Kintsugi", "Kintsugi", [0xe0b550, 0xc9a24b, 0xe8cf8f, 0xb5563f, 0x7fa39a, 0xd98f5c, 0x9fb4c4, 0xb79a6a, 0xcf7a6a, 0x8fae7c]),
    p(213, "Stickerei", "Embroidery", [0xa83246, 0x2f6f8f, 0xb85c2e, 0x4e7d4a, 0x7c4f8f, 0xb0406b, 0x8a6a1f, 0x3d5aa0, 0x2f7f74, 0x6b5748]),
    p(214, "Konstruktionsplan", "Drafting plan", [0xd6e9ff, 0xffd166, 0x9ff0d0, 0xffb3a0, 0xc8b8ff, 0x8fd3ff, 0xfff0a8, 0xb0f0f0, 0xf5b0d8, 0xffffff]),
    p(215, "Pixelwelt", "Pixel world", [0xd8344a, 0xffd23f, 0x5fd068, 0xff9f43, 0x7cc4ff, 0xf49ac2, 0xc7a6ff, 0x4fd9c4, 0xff8a7a, 0xc8d64f]),
];
