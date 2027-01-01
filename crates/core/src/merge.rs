//! Fassungen zusammenführen: Zwei Personen haben dieselbe Datei geändert, etwa in einem Cloud-Ordner.
//!
//! Verglichen werden beide Fassungen mit ihrem letzten gemeinsamen Stand ([`stand`]), Punkt für Punkt
//! über dessen Kennung und Feld für Feld ([`fields`]). Beide Rechner kommen dabei zum selben Ergebnis,
//! sonst entstünde gleich die nächste Konfliktkopie. Ohne gemeinsamen Stand fällt nichts weg: Was nur
//! in einer Fassung steht, bleibt.

use crate::model::{Map, Node, NodeId, Page};
use std::collections::{HashMap, HashSet};

mod commands;
mod fields;
mod list;
mod named;
mod nearby;
mod pages;
mod place;
mod session;
mod stand;
mod tree;

pub(crate) use pages::{in_common, make_all_own, make_own};
pub use commands::specs;
pub use nearby::{says_conflict, shared_place, siblings, Person, Sign, Spot, SIGN_LASTS};
pub(crate) use session::Line;
pub(crate) use stand::{hash, random, Stand};

/// Die beiden Fassungen haben nicht einmal das zentrale Thema gemeinsam.
pub const UNRELATED: &str = "Das ist eine andere Mindmap: Die beiden Fassungen haben keinen gemeinsamen Ursprung";

/// Wer eine Fassung zuletzt geändert hat und wann, für Hinweise auf Konflikte.
#[derive(Clone, Debug, Default)]
pub(crate) struct By {
    pub author: String,
    pub date: String,
}

/// Wie entschieden wird, wenn beide dasselbe geändert haben.
#[derive(Clone, Debug)]
pub(crate) struct How {
    /// die eigene Fassung ist die neuere und gilt
    pub mine_newer: bool,
    /// neue Geschwister der eigenen Fassung stehen vor denen der anderen
    pub mine_first: bool,
    pub mine: By,
    pub theirs: By,
    /// die unterlegene Fassung als nachverfolgte Änderung festhalten
    pub mark: bool,
}

/// Was das Zusammenführen an der eigenen Fassung geändert hat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// von der anderen Fassung geänderte oder verschobene Punkte
    pub changed: usize,
    pub added: usize,
    pub removed: usize,
    /// beide haben dasselbe geändert: eine Fassung gilt, die andere steht als Änderung daneben
    pub conflicts: usize,
    /// gelöschte Äste, die bleiben, weil die andere Seite darin gearbeitet hat
    pub kept: usize,
    /// entfallenes Verschieben, das zwei Äste ineinander gehängt hätte
    pub unmoved: usize,
    /// wer die andere Fassung gespeichert hat; leer ohne Namen
    pub author: String,
    /// betroffene Punkte der aktuellen Seite
    pub nodes: Vec<NodeId>,
}

impl Report {
    /// Kam von der anderen Seite überhaupt etwas an?
    pub fn is_empty(&self) -> bool {
        self.changed + self.added + self.removed + self.conflicts + self.kept + self.unmoved == 0
    }

    /// Wie es die Befehle melden.
    pub(crate) fn told(&self) -> serde_json::Value {
        serde_json::json!({
            "changed": self.changed, "added": self.added, "removed": self.removed,
            "conflicts": self.conflicts, "kept": self.kept, "unmoved": self.unmoved, "author": self.author, "ids": self.nodes,
        })
    }
}

/// Eine Fassung, wie sie in der Datei steht: Rundungen beim Speichern sind keine Änderung.
fn as_saved(map: &Map) -> Result<Map, String> {
    crate::mm::parse(&crate::mm::write(map)).map_err(|e| e.0)
}

/// Seiten in der Reihenfolge der Datei, jede mit ihrem Namen.
fn sheets(map: &Map) -> pages::Sheets<'_> {
    let mut v: pages::Sheets = map.pages.iter().map(|p| (p.title.as_str(), &p.map)).collect();
    v.insert(map.page_index.min(v.len()), (map.page_title.as_str(), map));
    v
}

/// Woran eine Seite zu erkennen ist: an der Kennung ihres zentralen Themas.
fn key(map: &Map) -> &str {
    &map.nodes[map.root].uid
}

/// Gilt der Wert der anderen Seite? Hat nur eine ihn geändert, dann deren Wert, sonst der neuere.
fn takes_theirs<T: PartialEq>(base: Option<&T>, mine: &T, theirs: &T, mine_newer: bool) -> bool {
    match base {
        _ if mine == theirs => false,
        Some(b) if b == mine => true,
        Some(b) if b == theirs => false,
        _ => !mine_newer,
    }
}

/// Übernimmt in die Fassung `live`, was sich in `theirs` gegenüber dem gemeinsamen Stand `base`
/// geändert hat. Die Nummern der Punkte von `live` bleiben gültig; neue Punkte bekommen, wo es geht,
/// die Nummer, die sie in `numbers` haben.
pub(crate) fn merge(live: &Map, base: Option<&Map>, theirs: &Map, how: &How, numbers: Option<&Map>) -> Result<(Map, Report), String> {
    crate::watch::task("Fassungen zusammenführen", || merged(live, base, theirs, how, numbers), |_| None)
}

fn merged(live: &Map, base: Option<&Map>, theirs: &Map, how: &How, numbers: Option<&Map>) -> Result<(Map, Report), String> {
    let mine = as_saved(live)?;
    let base = base.map(as_saved).transpose()?;
    let (m, t, b, l) = (sheets(&mine), sheets(theirs), base.as_ref().map(sheets), sheets(live));
    if !m.iter().any(|s| t.iter().any(|o| key(s.1) == key(o.1))) {
        return Err(UNRELATED.into());
    }
    let b_names = b.as_ref().map(|b| pages::names(&[], b));
    let first = b.as_ref().zip(b_names.as_deref());
    let t_names = pages::names(&first.into_iter().collect::<Vec<_>>(), &t);
    let m_names = pages::names(&first.into_iter().chain([(&t, &t_names[..])]).collect::<Vec<_>>(), &m);
    let find = |names: &[String], k: &str| names.iter().position(|n| n == k);
    let mut report = Report::default();
    let old = |k: &str| first.and_then(|(b, names)| find(names, k).map(|i| b[i]));
    // eine gelöschte Seite bleibt, wenn die andere Seite daran gearbeitet hat
    let drops = |k: &str, s: &Map| old(k).is_some_and(|(_, o)| tree::same_page(o, s));
    let mut keep: HashSet<&str> = HashSet::new();
    for (own, side, other) in [(true, (&m, &m_names), &t_names), (false, (&t, &t_names), &m_names)] {
        for (s, k) in side.0.iter().zip(side.1) {
            let gone = find(other, k).is_none();
            if gone && drops(k, s.1) {
                report.removed += if own { s.1.count() } else { 0 };
                continue;
            }
            report.kept += usize::from(gone && old(k).is_some());
            report.added += if gone && !own && old(k).is_none() { s.1.count() } else { 0 };
            keep.insert(k);
        }
    }
    let row = |names: &[String]| names.iter().filter(|k| keep.contains(k.as_str())).cloned().collect::<Vec<_>>();
    let base_row = b_names.as_deref().map(row);
    let order = list::order(base_row.as_deref(), &row(&m_names), &row(&t_names), how.mine_newer, how.mine_first);
    let hints = numbers.map(|n| {
        let h = sheets(n);
        let names = pages::names(&[(&m, &m_names), (&t, &t_names)], &h);
        (h, names)
    });
    let here = &m_names[live.page_index.min(m.len() - 1)];
    let mut out = Vec::new();
    for k in &order {
        let hint = hints.as_ref().and_then(|(h, names)| find(names, k).map(|i| h[i].1));
        out.push(match (find(&m_names, k), find(&t_names, k)) {
            (Some(i), Some(j)) => {
                let o = old(k);
                let title = if takes_theirs(o.as_ref().map(|o| &o.0), &m[i].0, &t[j].0, how.mine_newer) { t[j].0 } else { l[i].0 };
                let current = here == k;
                let page = tree::merge_page(l[i].1, m[i].1, o.map(|o| o.1), t[j].1, how, hint, &mut report, current);
                (title.to_string(), page)
            }
            (Some(i), None) => (l[i].0.to_string(), l[i].1.clone()),
            (None, Some(j)) => (t[j].0.to_string(), t[j].1.clone()),
            (None, None) => continue,
        });
    }
    // die Seite vor Augen bleibt vor Augen, außer es gibt sie nicht mehr
    let at = find(&order, here);
    for (_, p) in &mut out {
        p.pages.clear();
        p.page_title.clear();
        p.page_index = 0;
    }
    let (title, mut map) = out.remove(at.unwrap_or(0));
    if at.is_none() {
        report.nodes.clear();
    }
    map.page_title = title;
    map.page_index = at.unwrap_or(0);
    map.pages = out.into_iter().map(|(title, map)| Page { title, map }).collect();
    map.check_depth()?;
    Ok((map, report))
}

#[cfg(test)]
mod cloud_tests;
#[cfg(test)]
mod undo_tests;
#[cfg(test)]
mod tests;
