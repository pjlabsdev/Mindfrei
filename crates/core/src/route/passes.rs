//! Führung aller Beziehungen in mehreren Durchgängen, bei kleinen Änderungen nur der betroffenen.

use super::*;

/// Enden, Biegung von Hand und Form (mit Versatz des Mittelstücks) einer Beziehung.
pub(super) type ArrowIn = Option<(Rect, Rect, Option<Bend>, Shaped)>;
pub(super) type Shaped = (crate::look::LineShape, f32, [Option<u8>; 2], crate::look::Via);

/// Geführte Beziehungen, je Eintrag wie `map.arrows`.
pub(super) struct Arrows {
    /// Ende-Rechtecke und Biegung, aus denen die Wege entstanden
    pub(super) inputs: Vec<ArrowIn>,
    /// Wege nach jedem Durchgang (der letzte Eintrag gleicht `paths`)
    pub(super) rounds: Vec<Vec<Option<Path>>>,
    /// fertige Wege
    pub(super) paths: Vec<Option<Path>>,
    /// Schnellmodus: mindestens einer nur vorläufig
    pub(super) interim: bool,
}

/// Schnellmodus: bis zu so vielen Paaren aus Punkt und Beziehung weicht schon der vorläufige Bogen
/// den Punkten aus. Darüber würde das erste Bild einer großen Map spürbar warten.
const SKETCH_FROM: usize = 20_000;

/// Höchstzahl der Durchgänge.
const ROUNDS: usize = 3;

/// Führt die Beziehungen. Durchgang 1 der Reihe nach, jede um die vorigen herum. Jeder weitere
/// Durchgang nimmt die Linien, denen eine andere in die Quere kommt, noch einmal heraus und führt
/// sie mit Kenntnis aller anderen neu; der neue Weg zählt nur, wenn er besser ist. Ändert sich
/// nichts mehr, ist Schluss.
/// Von Hand gebogene behalten ihre Form. Mit `prev` werden nur Beziehungen neu geführt, deren
/// Enden, Biegung oder Umgebung (`changed`) sich geändert haben.
pub(super) fn route_arrows(layout: &Layout, map: &Map, edges: &[EdgeMemo], prev: Option<&Memo>, changed: &mut Changed, quick: bool) -> Arrows {
    // Die Biegung von Hand gilt nur zwischen den eigenen Punkten, nicht am Oberthema
    let inputs: Vec<ArrowIn> = map
        .arrows
        .iter()
        .map(|a| {
            let (from, to) = arrow_ends(layout, map, a)?;
            let look = crate::look::ArrowLook::of(a);
            let own = (from, to) == (a.from, a.to);
            Some((layout.get(from)?.rect, layout.get(to)?.rect, a.bend.filter(|_| own), (look.shape, look.mid, look.sides, look.via)))
        })
        .collect();
    let sketchy = map.arrows.len() * layout.placed.len() > SKETCH_FROM;
    // feste Linien erst sammeln, wenn eine Beziehung wirklich neu geführt wird
    let fixed: std::cell::OnceCell<Vec<Drawn>> = std::cell::OnceCell::new();
    let fixed = || fixed.get_or_init(|| drawn(layout, map, edges));
    if quick {
        return quick_arrows(layout, map, inputs, prev, changed, sketchy, &fixed);
    }
    let n = map.arrows.len();
    // Linienzüge der Beziehungen im jeweils letzten Stand
    let mut lines: Vec<Option<Vec<P>>> = vec![None; n];
    let mut rounds: Vec<Vec<Option<Path>>> = Vec::new();
    for round in 0..ROUNDS {
        // Stand davor in diesem Durchgang; war er früher fertig, sein letzter
        let was = prev.and_then(|pm| pm.rounds.get(round).or(pm.rounds.last()));
        let same_round = prev.and_then(|pm| pm.rounds.get(round));
        let mut now: Vec<Option<Path>> = Vec::with_capacity(n);
        for i in 0..n {
            let own = rounds.last().map(|r| &r[i]);
            let path = inputs[i].and_then(|(ra, rb, bend, form)| {
                if bend.is_some() || !form.3.is_empty() {
                    return hand_arrow(layout, map, i);
                }
                // Alten Weg übernehmen, wenn alles, was in ihn einging, gleich geblieben ist
                if let (Some(pm), Some(old)) = (prev, same_round) {
                    let before = round.checked_sub(1).map(|r| pm.rounds.get(r).and_then(|r| r.get(i)));
                    let kept = match (before, own) {
                        (Some(a), Some(b)) => a == Some(b),
                        _ => true,
                    };
                    if let (true, Some(Some((oa, ob, None, was_form))), Some(Some(old))) = (kept, pm.arrow_in.get(i), old.get(i)) {
                        let areas = [Some(old), own.and_then(Option::as_ref)];
                        if same_rect(*oa, ra) && same_rect(*ob, rb) && *was_form == form && !areas.iter().any(|o| changed.hits(arrow_area(ra, rb, *o))) {
                            return Some(old.clone());
                        }
                    }
                }
                if round > 0 {
                    // nur wer einer anderen Beziehung in die Quere kommt
                    let mine = lines[i].as_deref()?;
                    let near = |j: usize| j != i && lines[j].as_deref().is_some_and(|o| crate::router::meets(mine, o));
                    // … und auch das nur, wenn sich seit ihrem letzten Lauf in ihrer Nähe etwas tat
                    let moved = |j: usize| {
                        j != i && round > 1 && {
                            let (a, b) = if j < i { (now.get(j), rounds[round - 1].get(j)) } else { (rounds[round - 1].get(j), rounds[round - 2].get(j)) };
                            a != b && [a, b].into_iter().flatten().flatten().filter_map(path_box).any(|r| overlaps(r, arrow_area(ra, rb, None)))
                        }
                    };
                    if !(0..n).any(near) || (round > 1 && !(0..n).any(moved)) {
                        return own.cloned().flatten();
                    }
                }
                route_arrow(layout, map, fixed(), &lines, i, false, own.and_then(Option::as_ref))
            });
            if let Some(old) = was.and_then(|r| r.get(i)) {
                if *old != path {
                    changed.extend([old, &path].into_iter().flatten().filter_map(path_box).map(|r| grow(r, 1.0)));
                }
            }
            lines[i] = path.as_ref().map(trace);
            now.push(path);
        }
        let done = rounds.last() == Some(&now);
        rounds.push(now);
        if done {
            break;
        }
    }
    let paths = rounds.last().cloned().unwrap_or_default();
    Arrows { inputs, rounds, paths, interim: false }
}

/// Schnellmodus: Unberührte Wege bleiben, andere werden mit ihren Enden mitgezogen; ohne alten
/// Weg (etwa beim Öffnen) gibt es den einfachen Bogen.
#[allow(clippy::too_many_arguments)]
fn quick_arrows<'a>(layout: &Layout, map: &Map, inputs: Vec<ArrowIn>, prev: Option<&Memo>, changed: &mut Changed, sketchy: bool, fixed: &dyn Fn() -> &'a Vec<Drawn>) -> Arrows {
    let n = map.arrows.len();
    let mut lines: Vec<Option<Vec<P>>> = vec![None; n];
    let mut paths: Vec<Option<Path>> = Vec::with_capacity(n);
    let mut interim = false;
    for i in 0..n {
        let path = inputs[i].and_then(|(ra, rb, bend, form)| {
            if bend.is_some() || !form.3.is_empty() {
                return hand_arrow(layout, map, i);
            }
            let before = prev.and_then(|pm| {
                let (oa, ob, obend, was_form) = (*pm.arrow_in.get(i)?)?;
                // eine andere Form lässt sich nicht mitziehen
                (was_form == form).then_some((pm, oa, ob, obend, pm.arrows.get(i)?.as_ref()?))
            });
            if let Some((pm, oa, ob, None, old)) = before {
                let touched = pm.rounds.iter().filter_map(|r| r.get(i)).any(|o| changed.hits(arrow_area(ra, rb, o.as_ref())));
                if same_rect(oa, ra) && same_rect(ob, rb) && !touched {
                    return Some(old.clone());
                }
            }
            interim = true;
            if let Some((_, oa, ob, _, old)) = before {
                return Some(stretch(old, (oa, ra), (ob, rb)));
            }
            if sketchy {
                return sketch_arrow(layout, map, i);
            }
            route_arrow(layout, map, fixed(), &lines, i, true, None)
        });
        if let Some(old) = prev.and_then(|pm| pm.arrows.get(i)) {
            if *old != path {
                changed.extend([old, &path].into_iter().flatten().filter_map(path_box).map(|r| grow(r, 1.0)));
            }
        }
        lines[i] = path.as_ref().map(trace);
        paths.push(path);
    }
    // nichts vorläufig: die Stände der Durchgänge gelten weiter
    let rounds = match prev {
        Some(pm) if !interim && pm.arrows.len() == n && *pm.arrows == paths => pm.rounds.clone(),
        _ => vec![paths.clone()],
    };
    Arrows { inputs, rounds, paths, interim }
}
