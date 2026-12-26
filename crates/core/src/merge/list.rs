//! Reihen zusammenführen: Geschwister, Seiten, Kommentare.

use super::*;

/// Reihenfolge aus beiden Reihen. Hat nur eine Seite umgestellt, gilt deren Reihenfolge, sonst die
/// neuere. Was nur in der anderen Reihe steht, kommt hinter seinen dortigen Vorgänger.
pub(super) fn order(base: Option<&[String]>, mine: &[String], theirs: &[String], mine_newer: bool, mine_first: bool) -> Vec<String> {
    if mine == theirs {
        return mine.to_vec();
    }
    let kept = |a: &[String], b: &[String]| {
        let (a, b): (Vec<&String>, Vec<&String>) = (a.iter().filter(|x| b.contains(x)).collect(), b.iter().filter(|x| a.contains(x)).collect());
        a == b
    };
    let still = |side: &[String]| base.is_some_and(|b| kept(b, side));
    let lead = match (still(mine), still(theirs)) {
        (false, true) => true,
        (true, false) => false,
        // nur Neues dazwischen: Zuerst steht, was es länger gibt
        (true, true) => mine_first,
        (false, false) => mine_newer,
    };
    let (first, second) = if lead { (mine, theirs) } else { (theirs, mine) };
    let mut out = first.to_vec();
    let other: HashSet<&String> = second.iter().collect();
    for (i, x) in second.iter().enumerate() {
        if out.contains(x) {
            continue;
        }
        let mut at = second[..i].iter().rev().find_map(|p| out.iter().position(|o| o == p)).map_or(0, |p| p + 1);
        while out.get(at).is_some_and(|o| !other.contains(o)) {
            at += 1;
        }
        out.insert(at, x.clone());
    }
    out
}

/// Führt Listen zusammen, deren Einträge `name` erkennt: Neues von beiden bleibt, von einer Seite
/// Entferntes entfällt, solange die andere es nicht geändert hat.
pub(super) fn entries<T: Clone + PartialEq>(base: Option<&[T]>, mine: &[T], theirs: &[T], mine_newer: bool, name: impl Fn(&T) -> String) -> Vec<T> {
    let named = |v: &[T]| -> Vec<(String, T)> {
        let mut seen: HashMap<String, usize> = HashMap::new();
        v.iter()
            .map(|x| {
                let n = name(x);
                let nth = seen.entry(n.clone()).or_default();
                *nth += 1;
                (format!("{nth} {n}"), x.clone())
            })
            .collect()
    };
    let (b, m, t) = (base.map(named), named(mine), named(theirs));
    let get = |v: &[(String, T)], k: &str| v.iter().find(|x| x.0 == k).map(|x| x.1.clone());
    let old = |k: &str| b.as_ref().and_then(|b| get(b, k));
    let mut values: HashMap<String, T> = HashMap::new();
    for (k, _) in m.iter().chain(&t) {
        let v = match (get(&m, k), get(&t, k)) {
            (Some(x), Some(y)) => Some(if takes_theirs(old(k).as_ref(), &x, &y, mine_newer) { y } else { x }),
            (Some(x), None) | (None, Some(x)) => Some(x).filter(|x| old(k).as_ref() != Some(x)),
            (None, None) => None,
        };
        if let Some(v) = v {
            values.insert(k.clone(), v);
        }
    }
    let row = |v: &[(String, T)]| v.iter().map(|x| x.0.clone()).filter(|k| values.contains_key(k)).collect::<Vec<_>>();
    let base_row = b.as_ref().map(|b| row(b));
    order(base_row.as_deref(), &row(&m), &row(&t), mine_newer, !mine_newer).into_iter().filter_map(|k| values.remove(&k)).collect()
}
