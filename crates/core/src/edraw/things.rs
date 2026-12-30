//! Motive: die kleinen Bilder an den Punkten der eigenen Designs (Kuh, Fußball, Torii …). Jeder
//! Punkt kann eines davon tragen; ohne Wahl bekommen die Hauptäste der Reihe nach die des Designs.
//!
//! Die Dateien in `assets/motifs` enthalten je Zeile ein Motiv: `kennung|Name|Zeichnung`. Die Zeichnung
//! ist eine Folge von Formen, durch `;` getrennt: Buchstabe, Farbe (`*` = Farbe des Asts), Zahlen in
//! Hundertstel des Halbmessers um die Mitte, y nach unten. `&` vor der Form zeichnet sie auch
//! gespiegelt. `=1045:2` steht für ein Bild, das die Oberfläche selbst zeichnet.

use crate::model::{Map, NodeId, P_MOTIF};
use std::sync::OnceLock;

/// Wert für „ohne Bild“ an einem Punkt
pub const NONE: &str = "none";

/// Eine Form der Zeichnung.
#[derive(Clone, Debug, PartialEq)]
pub struct Op {
    /// `o` Kreis (x y r) oder Ellipse (x y a b [Grad]), `p` Vieleck, `q` Vieleck mit runden Ecken
    /// (Radius zuerst), `b` weiche Fläche, `l` Linie, `s` weiche Linie (Stärke zuerst), `r` Rechteck
    /// (x0 y0 x1 y1 Radius), `f` Blatt (x0 y0 x1 y1 Breite), `t` Stern (x y r Zacken innen),
    /// `a` Bogen (Stärke x y r von bis), `u` Kreisabschnitt (x y r von bis), `e` Augen (x y Abstand r)
    pub kind: u8,
    /// `None` = Farbe des Asts
    pub color: Option<u32>,
    pub mirror: bool,
    pub v: Vec<f32>,
}

#[derive(Debug)]
pub struct Thing {
    pub key: &'static str,
    /// deutscher Name, zugleich Schlüssel der Übersetzung
    pub name: &'static str,
    /// Design und Nummer des Bilds, das die Oberfläche selbst zeichnet
    pub code: Option<(u16, usize)>,
    pub ops: Vec<Op>,
}

const FILES: &[&str] = &[
    include_str!("../../../../assets/motifs/farm.txt"),
    include_str!("../../../../assets/motifs/drawn.txt"), include_str!("../../../../assets/motifs/school.txt"),
    include_str!("../../../../assets/motifs/tech.txt"),
    include_str!("../../../../assets/motifs/sport.txt"),
    include_str!("../../../../assets/motifs/places.txt"),
    include_str!("../../../../assets/motifs/party.txt"),
    include_str!("../../../../assets/motifs/nature.txt"),
    include_str!("../../../../assets/motifs/animals.txt"),
    include_str!("../../../../assets/motifs/food.txt"),
];
/// Je Zeile die Nummer eines Designs und seine Motive; die ersten bekommen die Hauptäste.
const LISTS: &str = include_str!("../../../../assets/motifs/designs.txt");

fn color(s: &str) -> Option<Option<u32>> {
    if s == "*" {
        return Some(None);
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        3 => Some(Some(((((v >> 8) & 15) << 16) | (((v >> 4) & 15) << 8) | (v & 15)) * 17)),
        6 => Some(Some(v)),
        _ => None,
    }
}

fn op(s: &str) -> Option<Op> {
    let mirror = s.starts_with('&');
    let mut it = s.trim_start_matches('&').split_whitespace();
    let kind = *it.next()?.as_bytes().first()?;
    let color = if kind == b'e' { None } else { color(it.next()?)? };
    let v = it.map(|n| n.parse::<f32>().ok().filter(|x| x.is_finite())).collect::<Option<Vec<f32>>>()?;
    let n = v.len();
    let fits = match kind {
        b'o' => (3..=5).contains(&n),
        b'p' | b'b' => n >= 6 && n % 2 == 0,
        b'q' => n >= 7 && n % 2 == 1,
        b'l' | b's' => n >= 5 && n % 2 == 1,
        b'r' | b'f' | b't' | b'u' => n == 5,
        b'a' => n == 6,
        b'e' => n == 4,
        _ => false,
    };
    fits.then_some(Op { kind, color, mirror, v })
}

fn thing(line: &'static str) -> Option<Thing> {
    let mut it = line.splitn(3, '|');
    let (key, name, draw) = (it.next()?.trim(), it.next()?.trim(), it.next()?.trim());
    if let Some(c) = draw.strip_prefix('=') {
        let (d, k) = c.split_once(':')?;
        return Some(Thing { key, name, code: Some((d.parse().ok()?, k.parse().ok()?)), ops: Vec::new() });
    }
    let ops = draw.split(';').map(str::trim).filter(|s| !s.is_empty()).map(op).collect::<Option<Vec<_>>>()?;
    (!ops.is_empty()).then_some(Thing { key, name, code: None, ops })
}

fn lines(file: &'static str) -> impl Iterator<Item = &'static str> {
    file.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// Alle Motive.
pub fn all() -> &'static [Thing] {
    static ALL: OnceLock<Vec<Thing>> = OnceLock::new();
    ALL.get_or_init(|| FILES.iter().flat_map(|f| lines(f)).filter_map(thing).collect())
}

pub fn by_key(key: &str) -> Option<&'static Thing> {
    all().iter().find(|t| t.key == key)
}

/// Motiv nach Kennung oder Namen, Groß- und Kleinschreibung egal.
pub fn find(what: &str) -> Option<&'static Thing> {
    let w = what.trim().to_lowercase();
    all().iter().find(|t| t.key == w).or_else(|| all().iter().find(|t| t.name.to_lowercase() == w))
}

/// Motive eines Designs; leer, wenn es keine an den Punkten zeigt.
pub fn of_design(id: u16) -> &'static [&'static Thing] {
    static SETS: OnceLock<Vec<(u16, Vec<&'static Thing>)>> = OnceLock::new();
    let sets = SETS.get_or_init(|| {
        let parse = |l: &'static str| {
            let mut it = l.split_whitespace();
            Some((it.next()?.parse().ok()?, it.filter_map(by_key).collect()))
        };
        lines(LISTS).filter_map(parse).collect()
    });
    sets.iter().find(|s| s.0 == id).map_or(&[], |s| &s.1)
}

/// Kann das Design der Map an seinen Punkten Motive zeigen?
pub fn shown(map: &Map) -> bool {
    use super::own::Motif;
    map.style.design.and_then(super::own::motif).is_some_and(|m| !matches!(m, Motif::Office(_) | Motif::Plan(_)))
}

/// Was ein Punkt zeigt.
#[derive(Clone, Copy, Debug)]
pub struct Pick {
    pub thing: Option<&'static Thing>,
    /// ausdrücklich gewählt, nicht vom Design verteilt
    pub own: bool,
}

pub fn pick(map: &Map, id: NodeId) -> Pick {
    let none = Pick { thing: None, own: false };
    let Some(n) = map.nodes.get(id) else { return none };
    if !shown(map) || id == map.root {
        return none;
    }
    match n.prop(P_MOTIF) {
        Some(NONE) => return Pick { thing: None, own: true },
        // eine Kennung aus einer neueren Fassung: zeigen, was das Design vorsieht
        Some(k) => {
            if let Some(t) = by_key(k) {
                return Pick { thing: Some(t), own: true };
            }
        }
        None => {}
    }
    let set = map.style.design.map_or(&[][..], of_design);
    if set.is_empty() || n.parent != Some(map.root) {
        return none;
    }
    let at = map.nodes[map.root].children.iter().position(|&c| c == id).unwrap_or(id);
    Pick { thing: Some(set[at % set.len()]), own: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_a_motif() {
        for l in FILES.iter().flat_map(|f| lines(f)) {
            assert!(thing(l).is_some(), "nicht lesbar: {l}");
        }
        for t in all() {
            assert!(t.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && t.key != NONE, "{}", t.key);
            assert_eq!(all().iter().filter(|o| o.key == t.key || o.name == t.name).count(), 1, "doppelt: {} {}", t.key, t.name);
        }
    }

    #[test]
    fn every_design_has_at_least_thirty() {
        for l in lines(LISTS) {
            let keys: Vec<&str> = l.split_whitespace().skip(1).collect();
            for (i, k) in keys.iter().enumerate() {
                assert!(by_key(k).is_some(), "unbekannt: {k}");
                assert!(!keys[..i].contains(k), "doppelt: {k} in {}", &l[..4]);
            }
            assert!(keys.len() >= 30, "{}: {}", &l[..4], keys.len());
        }
    }

    #[test]
    fn points_take_turns_and_keep_their_choice() {
        let mut m = Map::new("Hof");
        m.style.design = Some(1045);
        let ids: Vec<NodeId> = (0..32).map(|i| m.add_child(m.root, &format!("P{i}"))).collect();
        let first: Vec<&str> = ids.iter().filter_map(|&i| pick(&m, i).thing).map(|t| t.key).collect();
        let mut one = first[..30].to_vec();
        one.sort_unstable();
        one.dedup();
        assert_eq!(one.len(), 30);
        let deep = m.add_child(ids[0], "tief");
        assert!(pick(&m, deep).thing.is_none() && pick(&m, m.root).thing.is_none());
        m.nodes[deep].set_prop(P_MOTIF, Some("cow"));
        assert!(pick(&m, deep).own && pick(&m, deep).thing.map(|t| t.key) == Some("cow"));
        m.nodes[ids[1]].set_prop(P_MOTIF, Some(NONE));
        assert!(pick(&m, ids[1]).own && pick(&m, ids[1]).thing.is_none());
        m.nodes[ids[1]].set_prop(P_MOTIF, Some("aus-der-zukunft"));
        assert_eq!(pick(&m, ids[1]).thing.map(|t| t.key), Some(first[1]));
        // Designs ohne Bilder zeigen keine
        m.style.design = Some(1);
        assert!(pick(&m, deep).thing.is_none());
    }
}
