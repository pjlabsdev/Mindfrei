//! Führung aller Beziehungen in zwei Durchgängen, bei kleinen Änderungen nur der betroffenen.

use super::*;

pub(super) type ArrowIn = Option<(Rect, Rect, Option<Bend>)>;

/// Geführte Beziehungen, je Eintrag wie `map.arrows`.
pub(super) struct Arrows {
    /// Ende-Rechtecke und Biegung, aus denen die Wege entstanden
    pub(super) inputs: Vec<ArrowIn>,
    /// Wege nach dem ersten Durchgang
    pub(super) first: Vec<Option<Path>>,
    /// fertige Wege
    pub(super) paths: Vec<Option<Path>>,
    /// Schnellmodus: mindestens einer nur vorläufig
    pub(super) interim: bool,
}

/// Schnellmodus: bis zu so vielen Paaren aus Punkt und Beziehung weicht schon der vorläufige Bogen
/// den Punkten aus. Darüber würde das erste Bild einer großen Map spürbar warten.
const SKETCH_FROM: usize = 20_000;

/// Führt die Beziehungen. Durchgang 1 der Reihe nach, jede um die vorigen herum; Durchgang 2
/// noch einmal jede, der eine spätere in die Quere kommt, jetzt mit Kenntnis aller anderen – so
/// weicht auch die erste der letzten aus.
/// Von Hand gebogene behalten ihre Form. Mit `prev` werden nur Beziehungen neu geführt, deren
/// Enden, Biegung oder Umgebung (`changed`) sich geändert haben.
pub(super) fn route_arrows(layout: &Layout, map: &Map, edges: &[EdgeMemo], prev: Option<&Memo>, changed: &mut Changed, quick: bool) -> Arrows {
    // Die Biegung von Hand gilt nur zwischen den eigenen Punkten, nicht am Oberthema
    let inputs: Vec<ArrowIn> = map
        .arrows
        .iter()
        .map(|a| {
            let (from, to) = arrow_ends(layout, map, a)?;
            Some((layout.get(from)?.rect, layout.get(to)?.rect, a.bend.filter(|_| (from, to) == (a.from, a.to))))
        })
        .collect();
    let mut interim = false;
    let sketchy = map.arrows.len() * layout.placed.len() > SKETCH_FROM;
    // feste Linien erst sammeln, wenn eine Beziehung wirklich neu geführt wird
    let fixed: std::cell::OnceCell<Vec<Drawn>> = std::cell::OnceCell::new();
    // Linienzüge der Beziehungen im jeweils letzten Stand
    let mut lines: Vec<Option<Vec<P>>> = vec![None; map.arrows.len()];
    let mut first: Vec<Option<Path>> = Vec::with_capacity(map.arrows.len());
    let mut last: Vec<Option<Path>> = Vec::with_capacity(map.arrows.len());
    for second in [false, true] {
        for i in 0..map.arrows.len() {
            let path = inputs[i].and_then(|(ra, rb, bend)| {
                if bend.is_some() {
                    return bent_arrow(layout, map, i).map(|c| vec![c]);
                }
                let before = prev.and_then(|pm| {
                    let (oa, ob, obend) = (*pm.arrow_in.get(i)?)?;
                    Some((oa, ob, obend, if second { &pm.arrows } else { &pm.first }.get(i)?.as_ref()?))
                });
                if let Some((oa, ob, None, old)) = before {
                    if same_rect(oa, ra) && same_rect(ob, rb) && ![Some(old), prev.and_then(|pm| pm.first.get(i)?.as_ref())].iter().any(|o| changed.hits(arrow_area(ra, rb, *o))) {
                        return Some(old.clone());
                    }
                }
                if quick {
                    // alten Weg mit den Enden mitziehen statt neu zu suchen; ohne alten Weg
                    // (etwa beim Öffnen) der einfache Bogen
                    interim = true;
                    if let Some((oa, ob, _, old)) = before {
                        return Some(stretch(old, (oa, ra), (ob, rb)));
                    }
                    if second {
                        return first[i].clone();
                    }
                    if sketchy {
                        return sketch_arrow(layout, map, i);
                    }
                }
                // zweiter Durchgang: nur wer einer späteren Beziehung in die Quere kommt
                if second {
                    let mine = lines[i].as_deref()?;
                    let near = |j: usize| lines[j].as_deref().is_some_and(|o| crate::router::meets(mine, o));
                    if !(i + 1..lines.len()).any(near) {
                        return first[i].clone();
                    }
                }
                route_arrow(layout, map, fixed.get_or_init(|| drawn(layout, map, edges)), &lines, i, quick)
            });
            if let Some(old) = prev.and_then(|pm| if second { &pm.arrows } else { &pm.first }.get(i)) {
                if *old != path {
                    changed.extend([old, &path].into_iter().flatten().filter_map(path_box).map(|r| grow(r, 1.0)));
                }
            }
            lines[i] = path.as_ref().map(trace);
            if second { &mut last } else { &mut first }.push(path);
        }
    }
    Arrows { inputs, first, paths: last, interim }
}
