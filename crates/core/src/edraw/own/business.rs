//! Eigene Designvorlagen für Geschäftliches: ruhige Flächen, gut lesbar, auch im Ausdruck.

use super::*;

/// Bildidee eines Business-Designs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Office {
    /// Geschäftsbericht: Blöcke mit Farbbalken, Flächendiagramm am unteren Rand
    Report,
    /// Übersichtstafel mit Karten und kleinen Diagrammen
    Dashboard,
    /// Kurstafel mit Kerzen und Pfeilen
    Ticker,
    /// Organigramm mit Kopfzeilen und eckigen Knoten
    OrgChart,
    /// Stadt mit Bürotürmen
    Skyline,
    /// Aktenmappen mit Reitern
    Folders,
    /// Zeitplan mit Pfeilen und Rauten
    Milestones,
    /// Kontobuch mit Zeilen und Doppelstrich
    Ledger,
    /// Marmor, schwarzer Stein und Messing
    Marble,
    /// Anzugstoff mit Nadelstreifen und Krawattenbändern
    Pinstripe,
    /// Seecontainer und Handelsrouten
    Trade,
    /// strenge Plakatgestaltung im Raster
    Swiss,
}

pub(super) const NAMED: [(Motif, &str); 12] = [
    (Motif::Office(Office::Report), "Source Sans 3"),
    (Motif::Office(Office::Dashboard), "Inter"),
    (Motif::Office(Office::OrgChart), "IBM Plex Sans"),
    (Motif::Office(Office::Milestones), "Figtree"),
    (Motif::Office(Office::Ticker), "Roboto Mono"),
    (Motif::Office(Office::Skyline), "Outfit"),
    (Motif::Office(Office::Folders), "Roboto Slab"),
    (Motif::Office(Office::Ledger), "IBM Plex Serif"),
    (Motif::Office(Office::Marble), "Playfair Display"),
    (Motif::Office(Office::Pinstripe), "EB Garamond"),
    (Motif::Office(Office::Trade), "Roboto Condensed"),
    (Motif::Office(Office::Swiss), "Work Sans"),
];

const SLATE: P = c(0x1f2937);
const BLACK: P = c(0x141414);
const BRASS: P = c(0xb8924a);

pub(super) static DESIGNS: [D; 12] = [
    d(1016, "Geschäftsbericht", 5, c(0xffffff), [l(2, c(0x12344d), P::NONE, 0.0, 0.0, WHITE), l(2, c(0xeef3f6), A, 1.0, 0.0, c(0x12344d)), plain(c(0x26394a)), plain(c(0x4a5c6b)), l(2, c(0xeef3f6), A, 1.0, 0.0, c(0x12344d))], [2.4, 1.6, 1.2], A),
    d(1017, "Kennzahlen", 6, c(0xf1f4f9), [l(1, c(0x24304a), P::NONE, 0.0, 10.0, WHITE), l(1, WHITE, A, 1.0, 7.0, SLATE), plain(SLATE), plain(c(0x4b5768)), l(1, WHITE, A, 1.0, 7.0, SLATE)], [2.6, 1.8, 1.4], A),
    d(1018, "Organigramm", 1, c(0xfafcff), [l(1, c(0x1d4f91), P::NONE, 0.0, 4.0, WHITE), l(1, WHITE, A, 1.4, 4.0, c(0x173a68)), l(1, c(0xeaf1fa), c(0x9dbbe0), 1.0, 3.0, c(0x1c2f47)), plain(c(0x33475f)), l(1, WHITE, A, 1.4, 4.0, c(0x173a68))], [2.0, 1.6, 1.3], A),
    d(1019, "Meilensteine", 6, c(0xffffff), [l(1, c(0x2b2f42), P::NONE, 0.0, 6.0, WHITE), l(2, A, P::NONE, 0.0, 0.0, WHITE), plain(c(0x2b2f42)), plain(c(0x565b70)), l(2, A, P::NONE, 0.0, 0.0, WHITE)], [3.4, 2.4, 1.8], A),
    d(1020, "Börsenkurs", 5, c(0x0f1722), [l(2, c(0x182434), c(0xf0b429), 1.8, 0.0, c(0xfff3d6)), l(2, c(0x16202e), A, 1.3, 0.0, c(0xeef4fb)), plain(c(0xd9e4f0)), plain(c(0xb2c0cf)), l(2, c(0x16202e), A, 1.3, 0.0, c(0xeef4fb))], [2.2, 1.6, 1.3], A),
    d(1021, "Skyline", 5, c(0xe4edf5), [l(2, c(0x16324f), P::NONE, 0.0, 0.0, WHITE), l(2, A, P::NONE, 0.0, 0.0, WHITE), plain(c(0x1b3248)), plain(c(0x3d5468)), l(2, A, P::NONE, 0.0, 0.0, WHITE)], [3.0, 2.0, 1.5], c(0x4c6a86)),
    d(1022, "Aktenregister", 5, c(0xf0ebe1), [l(1, c(0x4a3f35), P::NONE, 0.0, 3.0, c(0xfdf8ee)), l(1, A, P::NONE, 0.0, 3.0, c(0x2e2822)), l(1, c(0xfffdf8), P::NONE, 0.0, 1.0, c(0x2e2822)), plain(c(0x4a4038)), l(1, A, P::NONE, 0.0, 3.0, c(0x2e2822))], [2.2, 1.6, 1.3], c(0x7a6a58)),
    d(1023, "Kontobuch", 1, c(0xf4f6ea), [l(2, c(0x234236), P::NONE, 0.0, 0.0, c(0xfbfaf0)), l(2, c(0xfdfdf6), A, 1.2, 0.0, c(0x1f3a30)), l(5, P::NONE, A, 0.9, 0.0, c(0x24352d)), l(5, P::NONE, A, 0.8, 0.0, c(0x45564d)), l(2, c(0xfdfdf6), A, 1.2, 0.0, c(0x1f3a30))], [1.6, 1.2, 1.0], A),
    d(1024, "Marmor", 1, c(0xf6f4f1), [l(2, c(0x17181b), BRASS, 1.6, 0.0, c(0xf6e9cf)), l(2, c(0x222428), BRASS, 1.1, 0.0, c(0xf7f1e6)), plain(c(0x222428)), plain(c(0x4a4b50)), l(2, c(0x222428), BRASS, 1.1, 0.0, c(0xf7f1e6))], [2.4, 1.6, 1.2], A),
    d(1025, "Nadelstreifen", 4, c(0x1b2231), [l(1, c(0xf3f1ec), P::NONE, 0.0, 2.0, c(0x1b2231)), l(1, c(0x2a3347), c(0x9aa6bb), 1.0, 2.0, c(0xf3f1ec)), plain(c(0xe8eaf0)), plain(c(0xbfc6d4)), l(1, c(0x2a3347), c(0x9aa6bb), 1.0, 2.0, c(0xf3f1ec))], [7.0, 2.0, 1.4], A),
    d(1026, "Welthandel", 6, c(0xeaf2f5), [l(1, c(0x123a52), P::NONE, 0.0, 3.0, WHITE), l(2, A, P::NONE, 0.0, 0.0, WHITE), plain(c(0x17384b)), plain(c(0x43606f)), l(2, A, P::NONE, 0.0, 0.0, WHITE)], [2.2, 1.7, 1.4], c(0x2b6c8a)),
    d(1027, "Plakatraster", 1, c(0xffffff), [l(2, A, P::NONE, 0.0, 0.0, WHITE), l(2, WHITE, BLACK, 0.0, 0.0, BLACK), plain(BLACK), plain(c(0x4a4a4a)), l(2, WHITE, BLACK, 0.0, 0.0, BLACK)], [4.0, 2.4, 1.6], BLACK),
];

pub(super) static PALETTES: [Pal; 12] = [
    p(216, "Geschäftsbericht", "Annual report", [0x12344d, 0x0f8b8d, 0xe4572e, 0x2f6db5, 0xd99a1c, 0x7a4f9c, 0x3f8f5a, 0xb83b5e, 0x5a6b7a, 0x8a6240]),
    p(217, "Kennzahlen", "Key figures", [0x24304a, 0x3b6ef5, 0x12a67c, 0xf08a24, 0x8a55e6, 0xe04472, 0x1aa3c4, 0xc9a20c, 0x5f6f86, 0x8f5a3c]),
    p(218, "Organigramm", "Org chart", [0x2467b8, 0x1a8a8a, 0x5a5fc0, 0x3f7f4f, 0xb0632a, 0xa33f5f, 0x4f7a9c, 0x8a7a1f, 0x6b4f94, 0x55606e]),
    p(219, "Meilensteine", "Milestones", [0x2b2f42, 0x3a4fd0, 0x0d8579, 0xc8501f, 0x8a3fb0, 0xb8860b, 0xc42f5c, 0x2b7cb8, 0x5a7d2a, 0x6a6f85]),
    p(220, "Börsenkurs", "Stock ticker", [0xf0b429, 0x26c485, 0xff5c5c, 0x4aa8ff, 0xf0b429, 0xb68cff, 0x5fe0d8, 0xff9a52, 0xa8d84e, 0xff8ec0]),
    p(221, "Skyline", "Skyline", [0x16324f, 0x2b5f8f, 0xb4532a, 0x3d6f73, 0x7a4a6e, 0x4a5a94, 0x8a6a2a, 0x2f7a5a, 0xa03f4a, 0x566878]),
    p(222, "Aktenregister", "File folders", [0xb98a4e, 0xe9c98a, 0x9fc3b0, 0xe8a68c, 0xa9bfd9, 0xd3b6cf, 0xd6d08a, 0xc4b29c, 0x9fcad1, 0xe6b8b0]),
    p(223, "Kontobuch", "Ledger", [0x2f6b52, 0xb23a3a, 0x2b4f7a, 0x8a6a1f, 0x5a4a7a, 0x3f7a7f, 0x9a4f2a, 0x4f5f2f, 0x7a3f5a, 0x4a5560]),
    p(224, "Marmor", "Marble", [0xb8924a, 0x8a6a30, 0x6f7a80, 0xa0573c, 0x4f6f66, 0x7f5a6a, 0x5a6a8a, 0x9a8a5a, 0x7a4a3a, 0x55585f]),
    p(225, "Nadelstreifen", "Pinstripe", [0x9f2f3f, 0xb23a48, 0x4f86c6, 0x3f9a78, 0xc79a3a, 0x8a6cc0, 0xc06a3a, 0x5fa8b8, 0xb85a8a, 0x8a94a8]),
    p(226, "Welthandel", "World trade", [0x123a52, 0xc4452b, 0x1f6fb0, 0x2b8059, 0xb56a12, 0x5d5a9c, 0x0f7f8c, 0xa83a5c, 0x6d7a2a, 0x59656e]),
    p(227, "Plakatraster", "Poster grid", [0xe1261c, 0x141414, 0x1f4fd8, 0xf2b600, 0x0f8a5f, 0x7a7a7a, 0xf26a1b, 0x6a3fb0, 0x0f9ac0, 0xb01f5a]),
];
