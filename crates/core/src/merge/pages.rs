//! Welche Seiten zweier Fassungen dieselben sind.

use super::*;

/// Seiten in der Reihenfolge der Datei, jede mit ihrem Namen.
pub(super) type Sheets<'a> = Vec<(&'a str, &'a Map)>;

/// Namen für die Seiten in `v`, an denen dieselbe Seite in jeder Fassung zu erkennen ist: die Kennung des
/// zentralen Themas. Bis 0.8.0 hatte eine kopierte Seite dieselbe wie ihre Vorlage; dann zählen Titel und Inhalt.
///
/// `known`: schon benannte Fassungen, die wichtigste zuerst. Was dort keine Entsprechung hat, gilt in den
/// weiteren nur noch bei gleichem Titel als dieselbe Seite.
pub(super) fn names(known: &[(&Sheets, &[String])], v: &Sheets) -> Vec<String> {
    let mut out: Vec<Option<String>> = vec![None; v.len()];
    for (nth, (pages, ids)) in known.iter().enumerate() {
        let mut pairs: Vec<(bool, usize, usize, usize)> = Vec::new();
        for (i, a) in v.iter().enumerate().filter(|(i, _)| out[*i].is_none()) {
            for (j, b) in pages.iter().enumerate().filter(|(_, b)| key(a.1) == key(b.1)) {
                if nth == 0 || a.0 == b.0 {
                    pairs.push((a.0 == b.0, in_common(a.1, b.1), i, j));
                }
            }
        }
        pairs.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)).then((a.2, a.3).cmp(&(b.2, b.3))));
        for (_, _, i, j) in pairs {
            if out[i].is_none() && !out.iter().flatten().any(|n| *n == ids[j]) {
                out[i] = Some(ids[j].clone());
            }
        }
    }
    let mut taken: HashSet<String> = known.iter().flat_map(|k| k.1.iter().cloned()).chain(out.iter().flatten().cloned()).collect();
    let name = |(i, n): (usize, Option<String>)| {
        n.unwrap_or_else(|| {
            let k = key(v[i].1);
            let new = (1..).map(|n| if n == 1 { k.to_string() } else { format!("{k} {n}") }).find(|n| !taken.contains(n)).unwrap_or_default();
            taken.insert(new.clone());
            new
        })
    };
    out.into_iter().enumerate().map(name).collect()
}

/// So viele Punkte stehen in beiden gleich da.
pub(crate) fn in_common(a: &Map, b: &Map) -> usize {
    a.nodes.iter().zip(&b.nodes).filter(|(x, y)| x.alive && y.alive && x.uid == y.uid && x.text == y.text).count()
}

/// Macht aus der Kopie einer Seite eine eigene: Ihre Punkte bekommen neue Kennungen, und was auf der Kopie
/// auf sie verweist (Links, Folien, Ansichten, Vorgänger), zeigt weiter auf sie.
pub(crate) fn make_own(copy: &mut Map) {
    make_all_own(std::slice::from_mut(copy));
}

/// Dasselbe für mehrere Seiten, die zusammen hinzukommen: Verweise zwischen ihnen ziehen mit.
pub(crate) fn make_all_own(copies: &mut [Map]) {
    let mut each: Vec<HashMap<String, String>> = Vec::new();
    for copy in copies.iter_mut() {
        // zweimal dieselbe Seite kopiert, auch nach Rückgängig, sind zwei verschiedene
        let salt = stand::random().to_le_bytes();
        let root = copy.root;
        let mut new: HashMap<String, String> = HashMap::new();
        for i in 0..copy.nodes.len() {
            let old = copy.nodes[i].uid.clone();
            // noch ohne Kennung: bekommt beim Speichern eine eigene; mit Sonderzeichen: aus einem anderen Programm
            if i != root && (old.is_empty() || !old.chars().all(in_word)) {
                continue;
            }
            let uid = format!("ID_{}", hash(&[&salt, &(i as u64).to_le_bytes()]) >> 11);
            copy.nodes[i].uid = uid.clone();
            new.insert(old, uid);
        }
        each.push(new);
    }
    let all: HashMap<String, String> = each.iter().flat_map(|m| m.clone()).collect();
    for (copy, own) in copies.iter_mut().zip(each) {
        // ein Verweis meint zuerst den Punkt der eigenen Seite
        let mut new = all.clone();
        new.extend(own);
        new.remove("");
        copy.nodes.change(
            |n| n.link.as_deref().is_some_and(|l| l.starts_with('#')) || n.extra_attrs.iter().chain(&n.attributes).any(|(k, _)| k.starts_with("MINDFREI_")),
            |n| {
                if let Some(uid) = n.link.as_deref().and_then(|l| new.get(l.strip_prefix('#')?)) {
                    n.link = Some(format!("#{uid}"));
                }
                for (_, v) in n.extra_attrs.iter_mut().chain(&mut n.attributes).filter(|(k, _)| k.starts_with("MINDFREI_")) {
                    *v = renamed(v, &new);
                }
            },
        );
    }
}

fn in_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Ersetzt jedes Wort in `text`, das eine alte Kennung ist.
fn renamed(text: &str, new: &HashMap<String, String>) -> String {
    let word = |w: &str| {
        let end = w.find(|c| !in_word(c)).unwrap_or(w.len());
        new.get(&w[..end]).filter(|_| end > 0).map_or_else(|| w.to_string(), |uid| format!("{uid}{}", &w[end..]))
    };
    // jedes Stück beginnt mit einem Wort, davor steht höchstens, was es vom vorigen trennt
    text.split_inclusive(|c| !in_word(c)).map(word).collect()
}
