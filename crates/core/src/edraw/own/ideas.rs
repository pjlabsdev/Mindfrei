//! Eigene Designvorlagen für Feste, Ausflüge und Orte; in der Galerie bei den kreativen.

use super::*;

/// Anlass oder Ort, den das Design zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idea {
    /// großes Osterei im Nest
    Easter,
    /// Christbaumkugel, Tannengirlanden
    Christmas,
    /// Blütenkranz mit Ringen
    Wedding,
    /// Luftballons, Luftschlangen, Konfetti
    Party,
    /// Schallplatte im Bühnenlicht
    Concert,
    /// Märchenschloss als Bühne, Lichter und Feuerwerk
    Festival,
    /// Wegweiser im Wald
    Hiking,
    /// Gipfel über dem Nebel
    Mountains,
    /// Weltkugel und Flugrouten
    Travel,
    /// Rettungsring auf dem Wasser
    Seaside,
    /// Sonne, die über dem Meer aufgeht
    Sunrise,
    /// Sonne, die hinter Palmen untergeht
    Sunset,
    /// Fensterrose
    Church,
    /// Kuppel, Minarette und Sternmuster
    Mosque,
    /// Häuser, Straßen und Parks
    City,
    /// Strohballen und Felder
    Countryside,
    /// Teich, Bachläufe und Seerosen
    River,
}

pub(super) const NAMED: [(Motif, &str); 17] = [
    (Motif::Idea(Idea::Easter), "Quicksand"),
    (Motif::Idea(Idea::Christmas), "Crimson Pro"),
    (Motif::Idea(Idea::Wedding), "Cormorant Garamond"),
    (Motif::Idea(Idea::Party), "Poppins"),
    (Motif::Idea(Idea::Concert), "Sora"),
    (Motif::Idea(Idea::Festival), "Playfair Display"),
    (Motif::Idea(Idea::Hiking), "Zilla Slab"),
    (Motif::Idea(Idea::Mountains), "Titillium Web"),
    (Motif::Idea(Idea::Travel), "Josefin Sans"),
    (Motif::Idea(Idea::Seaside), "Jost"),
    (Motif::Idea(Idea::Sunrise), "Raleway"),
    (Motif::Idea(Idea::Sunset), "Exo 2"),
    (Motif::Idea(Idea::Church), "Gelasio"),
    (Motif::Idea(Idea::Mosque), "Literata"),
    (Motif::Idea(Idea::City), "Manrope"),
    (Motif::Idea(Idea::Countryside), "Domine"),
    (Motif::Idea(Idea::River), "Karla"),
];

/// Mitte in der Form `shape` mit eigener Füllung, Hauptäste als Schilder in der Astfarbe.
pub(super) const fn look(shape: u8, root: P, root_text: P, main_text: P, text: P, faint: P) -> [L; 5] {
    [l(shape, root, P::NONE, 0.0, 0.0, root_text), l(11, A, P::NONE, 0.0, 0.0, main_text), plain(text), plain(faint), l(11, A, P::NONE, 0.0, 0.0, main_text)]
}

const DARK: P = c(0x2b2338);

pub(super) static DESIGNS: [D; 17] = [
    d(1054, "Ostern", 6, c(0xf6faea), look(4, c(0xfff6dc), c(0x4c3a5e), c(0x3f3350), c(0x37402c), c(0x5d6750)), [3.6, 2.2, 1.7], c(0x7fae4c)),
    d(1055, "Weihnachten", 6, c(0x143c30), look(4, c(0xb8232f), WHITE, c(0x2c1c14), c(0xf6f1e2), c(0xd3dccb)), [3.4, 2.0, 1.6], c(0x4f9a5e)),
    d(1056, "Hochzeit", 6, c(0xfcf8f3), look(4, c(0xfffefb), c(0x5b4150), c(0x4c3743), c(0x4c3f45), c(0x74656c)), [3.0, 1.8, 1.4], c(0xc9a35c)),
    d(1057, "Party", 6, c(0xfbf5ff), look(4, c(0xf0438a), WHITE, DARK, DARK, c(0x5d5470)), [3.4, 2.2, 1.7], c(0x7a5cf0)),
    d(1058, "Konzert", 6, c(0x17112a), look(4, c(0xffc53d), c(0x2a1a08), c(0x1c1430), c(0xf3edff), c(0xcabfe2)), [3.6, 2.2, 1.7], c(0xe85dc8)),
    d(1059, "Märchenfestival", 6, c(0x1f1545), look(4, c(0x33206b), c(0xfff0c4), c(0x24164e), c(0xf6efff), c(0xcfc2ec)), [3.0, 2.0, 1.6], c(0xf4c95d)),
    d(1060, "Wandern", 6, c(0xf1f4e3), look(1, c(0xe0b67c), c(0x3b2612), c(0x2f2a1c), c(0x35392a), c(0x5a604b)), [4.6, 2.4, 1.8], c(0xa98455)),
    d(1061, "Berge", 6, c(0xeef4f9), look(4, c(0xf4f9fc), c(0x1f3a50), c(0x20313f), c(0x26394a), c(0x506474)), [3.4, 2.2, 1.7], c(0x6d8ba3)),
    d(1062, "Reisen", 6, c(0xfaf3e3), look(4, c(0xcfe9f3), c(0x173f55), c(0x33291c), c(0x3c3324), c(0x665a45)), [3.0, 2.0, 1.6], c(0xd2603a)),
    d(1063, "Strand und Meer", 6, c(0xe3f4f7), look(4, c(0xfffdf7), c(0x14465c), c(0x173a49), c(0x17414f), c(0x446975)), [4.6, 2.4, 1.8], c(0xd0ab72)),
    d(1064, "Sonnenaufgang", 6, c(0xfdeee6), look(4, c(0xffdf82), c(0x5a3322), c(0x4e2f33), c(0x4b3340), c(0x745a64)), [4.4, 2.4, 1.8], c(0xf29a63)),
    d(1065, "Sonnenuntergang", 6, c(0x4a2152), look(4, c(0xffb347), c(0x431a3a), c(0x36163a), c(0xffeedd), c(0xf0cdc6)), [3.2, 2.2, 1.7], c(0xffa45c)),
    d(1066, "Kirche", 6, c(0xf4f0e8), look(4, c(0xfffaf0), c(0x3a3046), c(0x2f2838), c(0x37323c), c(0x635c68)), [4.4, 2.4, 1.8], c(0x6b6272)),
    d(1067, "Moschee", 6, c(0xf5f3e7), look(4, c(0xfffcf1), c(0x0f4a4d), c(0x12383a), c(0x1f3f40), c(0x4d6766)), [2.8, 2.0, 1.6], c(0xc59a3d)),
    d(1068, "Stadt", 6, c(0xedf0f4), look(1, c(0x2d4666), WHITE, c(0x1f2a38), c(0x27323f), c(0x55616f)), [5.6, 2.6, 2.0], c(0x5c6672)),
    d(1069, "Auf dem Land", 6, c(0xf8f4de), look(4, c(0xf6dc93), c(0x4b3410), c(0x33300f), c(0x3c3a1c), c(0x66633f)), [2.8, 2.0, 1.6], c(0xc2953a)),
    d(1070, "Am Fluss", 6, c(0xeff6e6), look(3, c(0xc3e6f1), c(0x134357), c(0x193a40), c(0x26402f), c(0x536a58)), [6.0, 2.8, 2.0], c(0x55b0d3)),
];

pub(super) static PALETTES: [Pal; 17] = [
    p(254, "Ostern", "Easter", [0x9fc76a, 0xf6b6cb, 0xffe08a, 0xb9d8f3, 0xffc896, 0xd8ecb4, 0xd6c4f0, 0xf7a8a0, 0xa8e0cf, 0xf3d9b0]),
    p(255, "Weihnachten", "Christmas", [0xb8232f, 0xa9d3a0, 0xf4a9a0, 0xf6d67e, 0xf3e6cf, 0xe3b98a, 0xf08d86, 0xbfe0ea, 0xd9c2ec, 0xc9d98c]),
    p(256, "Hochzeit", "Wedding", [0xc9a35c, 0xf1dfb8, 0xf4c6cd, 0xf6e3dc, 0xdfe3bf, 0xcfdff0, 0xe7d3ec, 0xc9ddc9, 0xf6d3b8, 0xe2d6cb]),
    p(257, "Party", "Party", [0xf0438a, 0xff9cc0, 0xffd84f, 0xb79cff, 0x7fdcf0, 0xa5e887, 0xffb06a, 0xff8f8f, 0x8fe3c7, 0xe5b2f7]),
    p(258, "Konzert", "Concert", [0xffc53d, 0xf58ad6, 0xffd36b, 0x8fd0ff, 0xb7a2ff, 0x86ecc4, 0xff9d7e, 0xe4f08a, 0xf7b3e6, 0x9fe8f5]),
    p(259, "Märchenfestival", "Fairytale festival", [0xf4c95d, 0xff9fd0, 0xffd97a, 0x9fe8f0, 0xc8a8ff, 0xffb58c, 0xa9f0b8, 0xf7a0a0, 0xa8c4ff, 0xe9f09a]),
    p(260, "Wandern", "Hiking", [0xa98455, 0xe4a56c, 0xa9cf8a, 0xf2cf6e, 0x9ccbd6, 0xf0a184, 0xcdb7dc, 0xd4d98a, 0xc9b79c, 0x9fd6bc]),
    p(261, "Berge", "Mountains", [0x6d8ba3, 0xa9cbe4, 0xf3a79c, 0xffd583, 0xc6dfb4, 0xd9b890, 0xc9c1e8, 0x9fd8d4, 0xf0c0d4, 0xc6ced6]),
    p(262, "Reisen", "Travel", [0xd2603a, 0xf5b08e, 0x9fd3e6, 0xf6d27c, 0xc3dba0, 0xe5b7d0, 0xc5bdea, 0x9fdccb, 0xf0c9a0, 0xd9ccb4]),
    p(263, "Strand und Meer", "Beach and sea", [0x2b7fa3, 0x9ed6f0, 0xf79c8f, 0x9fb8e8, 0xb3e3d6, 0xffd9a0, 0xb9e08f, 0xf5bfd3, 0xffe28a, 0xc9c9ee]),
    p(264, "Sonnenaufgang", "Sunrise", [0xf29a63, 0xffc27d, 0xe9b49a, 0xc4def5, 0xf9b7c6, 0xffe38f, 0xd5c5f0, 0xc9e3b0, 0xf9cdb2, 0xb8e2dc]),
    p(265, "Sonnenuntergang", "Sunset", [0xffa45c, 0xffbd6b, 0xff9a8a, 0xffd98a, 0xd9a6f0, 0xf79ac4, 0x9cc4f5, 0xffb59a, 0xe9c7a0, 0xb4dfd4]),
    p(266, "Kirche", "Church", [0x8a7f92, 0xe3b48f, 0xf4d98c, 0xd9c38a, 0xc5dcef, 0xe8b0b0, 0xc0b3e6, 0xb9dcb4, 0xf0cbd8, 0xcfc9c0]),
    p(267, "Moschee", "Mosque", [0x1f8a8c, 0x9ddad2, 0xf3d482, 0xf0b08a, 0xe5b5bd, 0xb7d59a, 0xa9c8ec, 0xd0c0e8, 0xe6d5b0, 0x8fcfc0]),
    p(268, "Stadt", "City", [0x5c6672, 0xa3c6ec, 0xf59a92, 0xc9d1da, 0xffd257, 0xa8d79c, 0xe2b896, 0xc7b8ec, 0x92d8d3, 0xf3b9d0]),
    p(269, "Auf dem Land", "Countryside", [0xc2953a, 0xf0988a, 0xc6dbe6, 0xe7bb8a, 0xf6da80, 0xb8d98c, 0xffc95c, 0xd9c5e6, 0xa9dcc0, 0xe3d6b0]),
    p(270, "Am Fluss", "Riverside", [0x55b0d3, 0xffb58c, 0xe0b48a, 0xffe08c, 0x9fe0da, 0xb7d992, 0xc6cdd4, 0xf4b8c8, 0xc3bdec, 0x9ccdf0]),
];
