//! Eigene Designvorlagen für die Schule: erst die für Lehrkräfte, dann die für Schülerinnen und
//! Schüler.

use super::ideas::look;
use super::*;

/// Gegenstand aus dem Schulalltag, den das Design zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum School {
    /// Wochenplaner mit Spiralbindung und Reitern
    Planner,
    /// Klassenbuch mit Goldrahmen und Lesezeichen
    Register,
    /// korrigiertes Blatt mit Rotstift und Note
    Marking,
    /// Tafel mit Holzrahmen, Kreide und Schwamm
    Blackboard,
    /// Konferenztisch von oben
    StaffRoom,
    /// Schulranzen, der Text steht auf der Klappe
    Subjects,
    /// leuchtende Glühbirne
    Learning,
    /// Heft mit Schild auf Karopapier
    Notebook,
    /// Taschenrechner, der Text steht in der Anzeige
    Maths,
    /// Rundkolben mit Blasen
    Science,
    /// Schulhaus mit Uhr und Fahne
    FirstDay,
}

pub(super) const NAMED: [(Motif, &str); 11] = [
    (Motif::School(School::Planner), "Jost"),
    (Motif::School(School::Register), "Lora"),
    (Motif::School(School::Marking), "Kalam"),
    (Motif::School(School::Blackboard), "Shantell Sans"),
    (Motif::School(School::StaffRoom), "Barlow"),
    (Motif::School(School::Subjects), "Nunito"),
    (Motif::School(School::Learning), "Quicksand"),
    (Motif::School(School::Notebook), "Kalam"),
    (Motif::School(School::Maths), "Space Mono"),
    (Motif::School(School::Science), "Urbanist"),
    (Motif::School(School::FirstDay), "Comfortaa"),
];

pub(super) static DESIGNS: [D; 11] = [
    d(1090, "Unterrichtsplanung", 6, c(0xf3f6f9), look(1, WHITE, c(0x1d3346), c(0x1b2c3a), c(0x22333f), c(0x51626f)), [3.6, 2.2, 1.7], c(0x3f7fa8)),
    d(1091, "Klassenbuch", 6, c(0xf8f1e2), look(1, c(0x6f2231), c(0xf9e7bb), c(0x33211c), c(0x3b2a22), c(0x6d5a4c)), [3.6, 2.0, 1.6], c(0xb48a3c)),
    d(1092, "Korrektur", 6, c(0xfbfaf6), look(1, WHITE, c(0x243a6b), c(0x232c42), c(0x2a3654), c(0x5c6480)), [3.2, 2.0, 1.6], c(0xd8352f)),
    d(1093, "Schultafel", 6, c(0x24513f), look(1, c(0x1b3f31), c(0xfdfbf0), c(0x18352a), c(0xf6f5e8), c(0xc9d9cc)), [3.8, 2.4, 1.8], c(0xf1efdf)),
    d(1094, "Lehrerzimmer", 6, c(0xf4efe7), look(1, c(0xe3b981), c(0x40280f), c(0x2f261d), c(0x3a3027), c(0x685c50)), [3.6, 2.2, 1.7], c(0x8d6f52)),
    d(1095, "Schulfächer", 6, c(0xf2f8fb), look(1, c(0x3c74d6), WHITE, c(0x1f2c3f), c(0x26364a), c(0x56657a)), [5.0, 2.4, 1.8], c(0x3c74d6)),
    d(1096, "Lernen", 6, c(0xf6f3fc), look(4, c(0xffe27a), c(0x4a3205), c(0x2c2542), c(0x332c4a), c(0x645d7c)), [3.2, 2.0, 1.6], c(0x8a6fd6)),
    d(1097, "Schulheft", 6, c(0xfdfdf9), look(1, c(0xfffdf5), c(0x22418c), c(0x1e2c4c), c(0x24386b), c(0x586791)), [3.4, 2.2, 1.7], c(0x2c4fa8)),
    d(1098, "Mathematik", 6, c(0xf4f8f6), look(1, c(0xcfe6cf), c(0x17342a), c(0x1b2f2b), c(0x213a35), c(0x4f6863)), [4.2, 2.2, 1.7], c(0x2f8a78)),
    d(1099, "Naturwissenschaften", 6, c(0xeef7f8), look(4, c(0x7fd6cf), c(0x0f3b40), c(0x15323a), c(0x1c3b43), c(0x4a666d)), [4.4, 2.2, 1.7], c(0x2a9d9a)),
    d(1100, "Schulanfang", 6, c(0xfef8ea), look(1, c(0xfbe3b0), c(0x5a2a16), c(0x33261c), c(0x3c2f24), c(0x6b5d4f)), [5.0, 2.6, 2.0], c(0xe5653f)),
];

pub(super) static PALETTES: [Pal; 11] = [
    p(290, "Unterrichtsplanung", "Lesson planning", [0x3f7fa8, 0xa9d1ea, 0xf6b9a4, 0xbfdfa6, 0xffdc8a, 0xd0c3ee, 0x9fdccf, 0xf4bcd2, 0xf3c795, 0xc9d3da]),
    p(291, "Klassenbuch", "Class register", [0x8c3042, 0xe6b8a6, 0xe9cf92, 0xb9cfae, 0xb4c9dc, 0xd9bcd3, 0xf0c3a0, 0xcdd39c, 0xa9d0c8, 0xd8cbb8]),
    p(292, "Korrektur", "Marking", [0xd8352f, 0xf6b1a8, 0xb6cdf2, 0xffdf8c, 0xb9dfae, 0xd5c1ee, 0xf8c69a, 0xa3dcd8, 0xf5bbd3, 0xcfd2dc]),
    p(293, "Schultafel", "Blackboard", [0xf6d95c, 0xf9e08a, 0xf7b3c4, 0xa9d9f2, 0xc3e79d, 0xf8c18f, 0xd8c6f4, 0xa4e5d3, 0xf4a99b, 0xe4e6da]),
    p(294, "Lehrerzimmer", "Staff room", [0xa9683a, 0xf0b8a0, 0xa9cfd8, 0xefd28e, 0xb9d1a0, 0xcfc0e2, 0xf3c49a, 0x9fd3c3, 0xeab9cb, 0xd3c9bc]),
    p(295, "Schulfächer", "School subjects", [0x3c74d6, 0xf8a99c, 0xffd873, 0xa7dba0, 0xa5cbf7, 0xd0bbf2, 0xffbe85, 0x95ddd3, 0xf6b2d2, 0xccd4dd]),
    p(296, "Lernen", "Learning", [0x8a6fd6, 0xd0c0f6, 0xffdd7d, 0xa6dcf0, 0xf8b6c6, 0xb9e2a4, 0xffc490, 0x9fdfcf, 0xf0b4ea, 0xd2cfdd]),
    p(297, "Schulheft", "Exercise book", [0x2c4fa8, 0xb4c8f6, 0xf7aca4, 0xffe08a, 0xb5dfaf, 0xf7c3dc, 0xffc795, 0xa4dde2, 0xd3c2f1, 0xcfd4df]),
    p(298, "Mathematik", "Mathematics", [0x2f8a78, 0x9fdccb, 0xf8c987, 0xa9cbf3, 0xf5aca0, 0xd4e28f, 0xcfbdf0, 0xf5b8d0, 0xffdf86, 0xc8d4cf]),
    p(299, "Naturwissenschaften", "Natural sciences", [0x2a9d9a, 0x98ddd6, 0xb5dc95, 0xffd77a, 0xa9c8f5, 0xf7ae9f, 0xd2bcf1, 0xf6b7d4, 0xf9c491, 0xc6d5d8]),
    p(300, "Schulanfang", "First day of school", [0xe5653f, 0xf9ab96, 0xffd66b, 0xa5dc9d, 0xa3cdf6, 0xf7b3d3, 0xcfb9f3, 0xffbc7f, 0x98ddd4, 0xe0d3c0]),
];
