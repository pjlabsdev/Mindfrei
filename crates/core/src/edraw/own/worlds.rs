//! Eigene Designvorlagen für Sport, Bühne, Natur und Länder; in der Galerie bei den kreativen.

use super::ideas::look;
use super::*;

/// Sportart, Beschäftigung oder Gegend, die das Design zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum World {
    /// große Skibrille, in deren Glas sich der Hang spiegelt
    Skiing,
    /// Kugelhantel mit Griff
    Bodybuilding,
    /// Laufbahn von oben, der Text steht im Innenfeld
    Running,
    /// Tennisball auf dem Sandplatz
    Tennis,
    /// Fußball auf gestreiftem Rasen
    Football,
    /// Ring aus Schwimmen, Radfahren und Laufen
    Triathlon,
    /// Mikrofonkopf, der Text steht auf dem Band
    Singing,
    /// schwingender Rock von oben
    Dancing,
    /// Bildschirm mit Tastatur
    Computer,
    /// Filmklappe
    Movie,
    /// Bühne zwischen rotem Samt
    Theater,
    /// Baumscheibe mit Moos, Farn und Pilzen
    Forest,
    /// halbe Kokosnuss vor Palmwedeln
    Palms,
    /// Lichtung zwischen großen Blättern
    Jungle,
    /// Sonnenblume, der Text steht auf dem Korb
    Flowers,
    /// Kratersee zwischen grünen Hängen
    Azores,
    /// Königsring vor den Pyramiden
    Pyramids,
    /// roter Lampion mit Goldrippen
    China,
    /// rote Sonne über Wellen, davor ein Kirschzweig
    Japan,
}

pub(super) const NAMED: [(Motif, &str); 19] = [
    (Motif::World(World::Skiing), "Montserrat"),
    (Motif::World(World::Bodybuilding), "Anton"),
    (Motif::World(World::Running), "Barlow"),
    (Motif::World(World::Tennis), "Jost"),
    (Motif::World(World::Football), "Rubik"),
    (Motif::World(World::Triathlon), "Titillium Web"),
    (Motif::World(World::Singing), "Josefin Sans"),
    (Motif::World(World::Dancing), "Playfair Display"),
    (Motif::World(World::Computer), "JetBrains Mono"),
    (Motif::World(World::Movie), "Oswald"),
    (Motif::World(World::Theater), "Abril Fatface"),
    (Motif::World(World::Forest), "Bitter"),
    (Motif::World(World::Palms), "Comfortaa"),
    (Motif::World(World::Jungle), "Signika"),
    (Motif::World(World::Flowers), "Nunito"),
    (Motif::World(World::Azores), "Overpass"),
    (Motif::World(World::Pyramids), "Cinzel"),
    (Motif::World(World::China), "Noto Serif"),
    (Motif::World(World::Japan), "Spectral"),
];

pub(super) static DESIGNS: [D; 19] = [
    d(1071, "Skifahren", 6, c(0xeaf3fa), look(1, c(0xf3f9fd), c(0x14324a), c(0x16303f), c(0x1f3646), c(0x4b6374)), [4.0, 2.2, 1.7], c(0x6f9cbc)),
    d(1072, "Bodybuilding", 6, c(0x1d1f24), look(4, c(0x30343c), WHITE, c(0x1a1b1f), c(0xf2f2ef), c(0xc3c5c9)), [4.6, 2.4, 1.8], c(0x8b919b)),
    d(1073, "Laufen", 6, c(0xf8f3ee), look(11, c(0xdcefc8), c(0x26381c), c(0x2c2320), c(0x33291f), c(0x655a50)), [7.0, 2.6, 1.9], c(0xd2573f)),
    d(1074, "Tennis", 6, c(0xf6e4d6), look(4, c(0xdcee54), c(0x2b3a10), c(0x2c2a18), c(0x40281c), c(0x6f5546)), [3.4, 2.2, 1.7], c(0xb7603a)),
    d(1075, "Fußball", 6, c(0x3f8f4a), look(4, WHITE, c(0x17251a), c(0x15251a), WHITE, c(0xe2f3e0)), [4.0, 2.4, 1.9], c(0xffffff)),
    d(1076, "Dreikampf", 6, c(0xf2f7f9), look(4, c(0xffffff), c(0x17303d), c(0x1a2c36), c(0x22343e), c(0x51646f)), [5.0, 2.4, 1.8], c(0x2c86b8)),
    d(1077, "Singen", 6, c(0xfdf1f3), look(4, c(0xfff8ef), c(0x4a1f38), c(0x3f1f33), c(0x45283a), c(0x755766)), [3.0, 2.0, 1.6], c(0xb8406f)),
    d(1078, "Tanzen", 6, c(0xfbefe6), look(4, c(0xb3202f), c(0xfff3e2), c(0x3c1a18), c(0x45231f), c(0x77534b)), [3.2, 2.0, 1.6], c(0xc62f3d)),
    d(1079, "Computer", 6, c(0xe8edf3), look(1, c(0x14202e), c(0xdffbe9), c(0x15222f), c(0x1e2b38), c(0x4e5d6c)), [4.0, 2.2, 1.7], c(0x5d7186)),
    d(1080, "Film", 6, c(0x211c22), look(1, c(0x2f2a31), c(0xfff4dc), c(0x241d20), c(0xf7efe4), c(0xcfc3b8)), [8.0, 2.4, 1.8], c(0x4b434d)),
    d(1081, "Theater", 6, c(0x3a0f1a), look(1, c(0xfdebc8), c(0x4a1420), c(0x3a141b), c(0xfbeadb), c(0xe0c0b4)), [3.4, 2.0, 1.6], c(0xe0b352)),
    d(1082, "Mischwald", 6, c(0xebf1e3), look(4, c(0xf1d9ae), c(0x3d2714), c(0x26301c), c(0x2b3823), c(0x566349)), [4.2, 2.2, 1.7], c(0x7a5a3a)),
    d(1083, "Palmen", 6, c(0xfdf3e4), look(4, c(0xfffdf7), c(0x4a2e1c), c(0x3a2a1c), c(0x33402f), c(0x5f6b58)), [3.4, 2.2, 1.7], c(0x3f9a63)),
    d(1084, "Urwald", 6, c(0x0f3328), look(4, c(0xf1f7dd), c(0x173b28), c(0x15301f), c(0xeaf6e2), c(0xb8d6bd)), [3.6, 2.2, 1.7], c(0x6fae4c)),
    d(1085, "Blumen", 6, c(0xf4f8ea), look(4, c(0x5b3418), c(0xfff2cf), c(0x33271c), c(0x2f3a22), c(0x5c6a4b)), [3.4, 2.2, 1.7], c(0x5f9440)),
    d(1086, "Azoren", 6, c(0xe2f1f6), look(4, c(0xbfe6ea), c(0x0e3f4a), c(0x15343d), c(0x1b3d47), c(0x47656d)), [3.6, 2.2, 1.7], c(0x4d8f63)),
    d(1087, "Pyramiden", 6, c(0xfbf0d9), look(11, c(0xfbe3ab), c(0x4a2f0c), c(0x3b2810), c(0x44331a), c(0x73603f)), [4.4, 2.4, 1.8], c(0xc9963c)),
    d(1088, "China", 6, c(0xfbf1e4), look(4, c(0xcf2a27), c(0xffeeb8), c(0x3c1712), c(0x42231b), c(0x74554a)), [3.0, 2.0, 1.6], c(0xc9973a)),
    d(1089, "Japan", 6, c(0xf8f4ee), look(4, c(0xc8323c), WHITE, c(0x2c1f26), c(0x33262c), c(0x68585f)), [3.2, 2.0, 1.6], c(0x5a4038)),
];

pub(super) static PALETTES: [Pal; 19] = [
    p(271, "Skifahren", "Skiing", [0x2f7fb0, 0xa9d4f0, 0xf59c8f, 0xffd166, 0xc9c3f2, 0xa8dccb, 0xf4b98a, 0xf3b6cf, 0xc4e08f, 0xc3cfd8]),
    p(272, "Bodybuilding", "Bodybuilding", [0xf0452f, 0xff9a7a, 0xffd23f, 0xb8e05a, 0x7fd3ee, 0xd3b5f5, 0xf0c49a, 0xffa3bd, 0x8fe3bf, 0xced3da]),
    p(273, "Laufen", "Running", [0xd2573f, 0xf7a28d, 0xffd36a, 0x9fd4ec, 0xb5dc93, 0xd2bdf0, 0xf6b7cb, 0x97dccb, 0xf2c79b, 0xcfcac4]),
    p(274, "Tennis", "Tennis", [0xb7603a, 0xdcec7a, 0xf4a987, 0xa6d3ee, 0xffd67a, 0xa9dba6, 0xcfbdf0, 0xf5b5c5, 0x9adcd0, 0xdccbb8]),
    p(275, "Fußball", "Football", [0xffffff, 0xffd84f, 0xffffff, 0xff9d8a, 0xa9d9ff, 0xffc078, 0xd5c3ff, 0xc9f08a, 0x9ff0dc, 0xf7bcd8]),
    p(276, "Dreikampf", "Triathlon", [0x2c86b8, 0x93cdee, 0xffc27a, 0xa6db95, 0xf9a59a, 0xffe07a, 0xcdbcf0, 0x92dccd, 0xf3b9d4, 0xc6d0d6]),
    p(277, "Singen", "Singing", [0xb8406f, 0xf7a8c0, 0xffd27a, 0xb9d6f5, 0xd0b9f0, 0xf8b792, 0xa9dfc4, 0xf29a9a, 0xe3e08a, 0xdccbd3]),
    p(278, "Tanzen", "Dancing", [0xb3202f, 0xf59a94, 0xf8cf7c, 0xf3b6d0, 0xc7bff0, 0xf6b888, 0xa6d8d0, 0xcfe09a, 0xe7a7e0, 0xdfc9bb]),
    p(279, "Computer", "Computer", [0x2f6fd0, 0x9cc6f8, 0xa8e3b4, 0xffd37a, 0xf6a79c, 0xccbcf6, 0x93dcdc, 0xf5b8d6, 0xd6e38a, 0xc7d0da]),
    p(280, "Film", "Film", [0xd9a441, 0xf4a08e, 0xffd976, 0xa9d3f0, 0xd3bdf2, 0xa9dfb4, 0xf6bd8a, 0xf3b3cc, 0x97dcd4, 0xdcd0c4]),
    p(281, "Theater", "Theater", [0xe0b352, 0xf2a39a, 0xf6d98a, 0xb6c9f0, 0xf0b0c6, 0xc9dda0, 0xd5b6ec, 0xf5bd90, 0xa2dacf, 0xe5d3bb]),
    p(282, "Mischwald", "Mixed forest", [0x6d8f4a, 0xb4d58f, 0x9ccbb0, 0xf0c987, 0xf2a58d, 0xd9b99a, 0xdfe08c, 0xb7d3e4, 0xd5c2e2, 0xc9cfae]),
    p(283, "Palmen", "Palm trees", [0x3f9a63, 0xa5dfae, 0xe2b795, 0xffd966, 0xf8a5b8, 0xffb77f, 0x96dde0, 0xcdbdf2, 0xd6e67e, 0xf0cdb0]),
    p(284, "Urwald", "Jungle", [0x8fcf5a, 0xa4dc8c, 0xffc46b, 0xf79a86, 0xb7e6e0, 0xe7b5ea, 0xffe27a, 0x9cc9f5, 0xf6b7a0, 0xcfe39c]),
    p(285, "Blumen", "Flowers", [0xe0a51f, 0xf59a90, 0xf7b4cc, 0xffdb6a, 0xa9c4f5, 0xccb4f0, 0xffb982, 0xb7dd93, 0xf2a4d4, 0xa2dccd]),
    p(286, "Azoren", "Azores", [0x2f8f8a, 0xa3c3f3, 0xa9d8e8, 0xb3d98f, 0xf5b79a, 0xffd877, 0xe3c9a4, 0xcdbbef, 0x95dcc6, 0xf3b5c8]),
    p(287, "Pyramiden", "Pyramids", [0xc08a2e, 0xf2cb7c, 0xe9b58a, 0x9fd3dc, 0xf0a08c, 0xb5d79b, 0xb0bff0, 0xe0b8dc, 0x92d8c4, 0xdfcfae]),
    p(288, "China", "China", [0xcf2a27, 0xf49c8a, 0xc6d7e0, 0xf7cf78, 0xa8d9a6, 0xf3b5c5, 0xb5c8f2, 0xf6b987, 0x9bdacd, 0xe0ccb6]),
    p(289, "Japan", "Japan", [0xc8323c, 0xf59c98, 0xaacbec, 0xf7bccd, 0xf8c08d, 0xbcdb9e, 0xf6d77f, 0xcbbdeb, 0x9bd8d6, 0xd8cdc6]),
];
