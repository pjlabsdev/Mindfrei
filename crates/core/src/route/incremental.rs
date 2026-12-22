//! Neuführung nur der geänderten Äste und Beziehungen.

use super::*;

/// Führt alle Linien; mit `prev` (gleicher Aufbau) nur die, deren Umgebung sich geändert hat.
pub(super) fn route_memo(layout: &Layout, map: &Map, prev: Option<&Memo>, key: u64, sig: u64, quick: bool) -> Memo {
    let shape = map.style.shape;
    let n = layout.placed.len();
    let rects: Vec<(Rect, Option<Rect>)> = layout.placed.iter().map(|p| (p.rect, p.callout)).collect();
    let mut edges: Vec<EdgeMemo> = vec![EdgeMemo::default(); n];
    for (i, p) in layout.placed.iter().enumerate() {
        if !routable(p.dir) || layout.link(p.id).is_some() {
            continue;
        }
        let Some(par) = map.nodes[p.id].parent else { continue };
        let Some(pp) = layout.get(par) else { continue };
        let Some((a, b)) = edge_points(pp, p, shape) else { continue };
        let vertical = matches!(p.dir, Dir::Down | Dir::Up);
        let bend = map.nodes[p.id].bend;
        edges[i].ends = Some((par, a, b, vertical));
        edges[i].bent = bend.is_some();
        edges[i].base = Some(match bend {
            Some(bend) => with_bend(a, b, bend),
            None => default_curve(a, b, vertical),
        });
    }
    // Was hat sich gegenüber dem letzten Mal geändert? (Rechtecke und Hindernis-Formen, alt und neu)
    let mut changed = Changed::default();
    let mut dirty = vec![true; n];
    // Schnellmodus: Weg des Asts aus dem letzten Mal, um dieses Stück verschoben
    let mut shift: Vec<Option<P>> = vec![None; n];
    let mut provisional = false;
    if let Some(pm) = prev {
        if pm.frames != layout.frames {
            changed.extend(pm.frames.iter().chain(&layout.frames).map(|f| grow(f.rect, 2.0 * PAD)));
        }
        for i in 0..n {
            let ((r0, c0), (r1, c1)) = (pm.rects[i], rects[i]);
            if !same_rect(r0, r1) || c0.map(|c| (c.x, c.y, c.w, c.h)) != c1.map(|c| (c.x, c.y, c.w, c.h)) {
                changed.extend([r0, r1].into_iter().chain(c0).chain(c1).map(|r| grow(r, 2.0 * PAD)));
            }
            let (old, new) = (&pm.edges[i], &edges[i]);
            if old.base != new.base {
                changed.extend([old.base, new.base].into_iter().flatten().filter_map(|c| path_box(&vec![c])).map(|r| grow(r, 1.0)));
            }
            dirty[i] = old.ends != new.ends || old.base != new.base || old.bent != new.bent;
            if changed.len() > MAX_CHANGES {
                break;
            }
        }
        if quick && changed.len() <= MAX_CHANGES {
            provisional = changed.len() > 0 || dirty.iter().any(|&d| d);
            // Schnellmodus: Äste mit unveränderten Enden behalten ihren Weg, verschobene Äste
            // (Enden um dasselbe Stück versetzt, etwa der Teilbaum eines breiter werdenden
            // Punkts) werden mitverschoben – vorläufig, bis Ruhe ist
            for (i, e) in edges.iter().enumerate() {
                let old = &pm.edges[i];
                if !dirty[i] || old.bent != e.bent {
                    continue;
                }
                let (Some((p0, a0, b0, v0)), Some((p1, a1, b1, v1))) = (old.ends, e.ends) else { continue };
                let d = (a1.0 - a0.0, a1.1 - a0.1);
                let moved = |c: Curve| c.map(|p| (p.0 + d.0, p.1 + d.1));
                if p0 == p1 && v0 == v1 && (b1.0 - b0.0, b1.1 - b0.1) == d && old.base.map(moved) == e.base {
                    dirty[i] = false;
                    shift[i] = Some(d);
                }
            }
        } else if changed.len() <= MAX_CHANGES {
            for (i, e) in edges.iter().enumerate() {
                if !dirty[i] {
                    if let Some((_, a, b, _)) = e.ends {
                        dirty[i] = changed.hits(edge_area(a, b, pm.edges[i].path.as_deref()));
                    }
                }
            }
        } else {
            dirty = vec![true; n];
        }
    }
    let prev = prev.filter(|_| changed.len() <= MAX_CHANGES);

    // Hindernisse: alle Punkte und die üblichen bzw. gebogenen Formen aller Äste –
    // nur aufbauen, wenn überhaupt ein Ast neu bewertet wird
    let needs_obs = (0..n).any(|i| dirty[i] && edges[i].ends.is_some() && !edges[i].bent) || (!quick && {
        let mut budget = ENGINE_BUDGET;
        let mut any = false;
        for (i, e) in edges.iter().enumerate() {
            let wants = !dirty[i] && prev.is_none_or(|pm| pm.edges[i].wants);
            let granted = wants && budget > 0;
            budget -= granted as usize;
            any |= granted && prev.is_none_or(|pm| pm.edges[i].granted != granted) && e.ends.is_some();
        }
        any
    });
    let mv = |c: Curve, d: Option<P>| d.map_or(c, |d| c.map(|p| (p.0 + d.0, p.1 + d.1)));
    let mut obs = Obstacles::new(if needs_obs { layout.placed.as_slice() } else { &[] });
    for (i, p) in layout.placed.iter().enumerate().filter(|_| needs_obs) {
        if let (Some(c), Some((par, ..))) = (edges[i].base, edges[i].ends) {
            obs.add_curve(par, p.id, &c);
        }
    }
    // Ausweichformen nach Abweichung von der üblichen Form sortiert (kleine Strafe, damit sie nur bei Nutzen gewählt werden)
    let mut cands: Vec<(f32, f32, f32)> = STEPS.iter().flat_map(|&t1| STEPS.iter().map(move |&t2| (((t1 - 0.5f32).abs() + (t2 - 0.5f32).abs()) * 0.6, t1, t2))).filter(|c| c.0 > 0.0).collect();
    cands.sort_by(|x, y| x.0.total_cmp(&y.0));
    // 1. beste einfache Form je betroffenem Ast
    for (i, p) in layout.placed.iter().enumerate() {
        let e = &mut edges[i];
        let (Some((par, a, b, vertical)), Some(def)) = (e.ends, e.base) else { continue };
        if !dirty[i] {
            if let Some(pm) = prev {
                (e.simple, e.wants) = (pm.edges[i].simple.map(|(k, c)| (k, mv(c, shift[i]))), pm.edges[i].wants);
            }
            continue;
        }
        if e.bent {
            continue;
        }
        let base = obs.cost(&def, par, p.id, map);
        if base <= 0.0 {
            continue;
        }
        let mut best = (base, def);
        for &(pen, t1, t2) in cands.iter() {
            if pen >= best.0 {
                break;
            }
            let c = shaped(a, b, vertical, t1, t2);
            let cost = obs.cost_below(&c, par, p.id, map, best.0 - pen) + pen;
            if cost < best.0 - 0.01 {
                best = (cost, c);
            }
        }
        e.simple = Some(best);
        // läuft auch die beste einfache Kurve noch durch einen Punkt: Weg mit der Engine suchen
        e.wants = best.0 >= 5.0;
    }
    // 2. Wegsuche für die ersten Äste, die sie brauchen (Reihenfolge wie bei voller Führung)
    let mut budget = ENGINE_BUDGET;
    for (i, p) in layout.placed.iter().enumerate() {
        let e = &mut edges[i];
        e.granted = e.wants && budget > 0;
        if e.granted {
            budget -= 1;
        }
        let Some((par, a, b, _)) = e.ends else { continue };
        let granted = e.granted;
        if let Some(pm) = prev.filter(|pm| !dirty[i] && (quick || pm.edges[i].granted == granted)) {
            e.path = match shift[i] {
                None => pm.edges[i].path.clone(),
                Some(_) => pm.edges[i].path.as_ref().map(|p| std::sync::Arc::new(p.iter().map(|&c| mv(c, shift[i])).collect())),
            };
            continue;
        }
        let Some(def) = e.base else { continue };
        e.path = Some(std::sync::Arc::new(match e.simple {
            None => vec![def],
            Some((cost, c)) => {
                let mut chosen = vec![c];
                // Schnellmodus: Wegsuche aufschieben, bis Ruhe ist
                provisional |= e.granted && quick;
                if e.granted && !quick {
                    if let Some(path) = engine_branch(layout, map, &obs, par, p, a, b) {
                        if path_cost(&obs, &path, par, p.id, map) + 0.5 < cost {
                            chosen = path;
                        }
                    }
                }
                chosen
            }
        }));
    }
    // Für die Beziehungen zählen auch die geänderten Wege der Äste
    if let Some(pm) = prev {
        for (old, new) in pm.edges.iter().zip(&edges) {
            if old.path != new.path {
                changed.extend([&old.path, &new.path].into_iter().flatten().filter_map(|p| path_box(p)).map(|r| grow(r, 1.0)));
            }
        }
    }
    let prev = prev.filter(|_| changed.len() <= MAX_CHANGES);
    let (arrow_in, arrows, interim) = route_arrows(layout, map, &edges, prev, &mut changed, quick);
    let curves = std::sync::Arc::new(edges.iter().map(|e| e.path.clone()).collect());
    Memo { key, sig, rects, frames: layout.frames.clone(), edges, arrow_in, arrows: std::sync::Arc::new(arrows), curves, provisional: provisional || interim }
}

/// Punkte und Linienstücke rund um einen Bereich für die Engine.
pub(super) fn scene_near(layout: &Layout, obs: &Obstacles, area: Rect, skip_line: &dyn Fn(NodeId, NodeId) -> bool) -> (Vec<Rect>, Vec<(P, P)>) {
    let inside = |r: &Rect| r.x < area.right() && r.right() > area.x && r.y < area.bottom() && r.bottom() > area.y;
    let mut rects: Vec<Rect> = layout.placed.iter().map(|p| p.rect).filter(inside).collect();
    rects.extend(layout.placed.iter().filter_map(|p| p.callout).filter(inside));
    let lines = obs.segs.iter().filter(|(sp, sc, a, b)| !skip_line(*sp, *sc) && inside(&seg_rect(*a, *b))).map(|&(_, _, a, b)| (a, b)).collect();
    (rects, lines)
}

pub(super) fn engine_branch(layout: &Layout, map: &Map, obs: &Obstacles, par: NodeId, p: &crate::layout::Placed, a: P, b: P) -> Option<Path> {
    let pr = layout.get(par)?.rect;
    let span = Rect { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() };
    let m = 160.0 + 0.5 * span.w.max(span.h);
    let area = Rect { x: span.x - m, y: span.y - m, w: span.w + 2.0 * m, h: span.h + 2.0 * m };
    let child = p.id;
    let (rects, lines) = scene_near(layout, obs, area, &|sp, sc| sp == par || sc == par || sc == child || sp == child || map.nodes.get(sp).and_then(|n| n.parent) == Some(child));
    let d = dir_vec(p.dir);
    crate::router::branch(&crate::router::Scene { rects: &rects, lines: &lines }, a, d, pr, b, d, p.rect)
}

pub(super) type ArrowIn = Option<(Rect, Rect, Option<Bend>)>;

/// Wege der Beziehungen: von Hand gebogen als eine Kurve, sonst ein einfacher Bogen, wenn er frei
/// ist, und andernfalls ein Weg der Engine um Punkte und Linien herum. Mit `prev` werden nur
/// Beziehungen neu geführt, deren Enden, Biegung oder Umgebung (`changed`) sich geändert haben.
pub(super) fn route_arrows(layout: &Layout, map: &Map, edges: &[EdgeMemo], prev: Option<&Memo>, changed: &mut Changed, quick: bool) -> (Vec<ArrowIn>, Vec<Option<Path>>, bool) {
    let inputs: Vec<ArrowIn> = map.arrows.iter().map(|a| Some((layout.get(a.from)?.rect, layout.get(a.to)?.rect, a.bend))).collect();
    if map.arrows.is_empty() {
        return (inputs, Vec::new(), false);
    }
    let mut interim = false;
    // alle Astlinien und die Beziehungen davor als Hindernisse (Linienstücke) –
    // erst aufgebaut, wenn eine Beziehung wirklich neu geführt wird
    let build = |out: &[Option<Path>]| {
        let mut obs = Obstacles::new(&layout.placed);
        for (i, p) in layout.placed.iter().enumerate() {
            if let (Some(path), Some(par)) = (&edges[i].path, map.nodes[p.id].parent) {
                for c in path.iter() {
                    obs.add_curve(par, p.id, c);
                }
            }
        }
        for (a, path) in map.arrows.iter().zip(out) {
            for c in path.iter().flatten() {
                obs.add_curve(a.from, a.to, c);
            }
        }
        obs
    };
    let mut obs: Option<Obstacles> = None;
    let mut out = Vec::with_capacity(map.arrows.len());
    for (i, a) in map.arrows.iter().enumerate() {
        let Some((ra, rb, _)) = inputs[i] else {
            out.push(None);
            continue;
        };
        let reuse = prev.and_then(|pm| {
            let (old_in, old) = (pm.arrow_in.get(i)?, pm.arrows.get(i)?);
            let same = old_in.is_some_and(|(oa, ob, obend)| same_rect(oa, ra) && same_rect(ob, rb) && obend == a.bend);
            (same && !changed.hits(arrow_area(ra, rb, old.as_ref()))).then(|| old.clone())
        });
        // Schnellmodus: alten Weg mit den Enden mitziehen statt einen Umweg zu suchen
        // (ohne alten Weg, etwa beim Öffnen: der einfache Bogen)
        let quick_path = || {
            let old = || {
                let pm = prev?;
                let (oa, ob, _) = (*pm.arrow_in.get(i)?)?;
                let old = pm.arrows.get(i)?.as_ref()?;
                Some(stretch(old, (oa, ra), (ob, rb)))
            };
            old().or_else(|| simple_arrow(layout, map, i).map(|c| vec![c]))
        };
        let path = match reuse {
            Some(p) => p,
            None => {
                let p = if a.bend.is_some() {
                    // von Hand gebogen: feste Form, keine Hindernisse nötig
                    simple_arrow(layout, map, i).map(|c| vec![c])
                } else if let Some(p) = quick.then(quick_path).flatten() {
                    interim = true;
                    Some(p)
                } else {
                    let o = obs.get_or_insert_with(|| build(&out));
                    route_arrow(layout, map, o, i)
                };
                if let Some(old) = prev.and_then(|pm| pm.arrows.get(i)) {
                    if *old != p {
                        changed.extend([old, &p].into_iter().flatten().filter_map(path_box).map(|r| grow(r, 1.0)));
                    }
                }
                p
            }
        };
        if let (Some(p), Some(o)) = (&path, obs.as_mut()) {
            for c in p {
                o.add_curve(a.from, a.to, c);
            }
        }
        out.push(path);
    }
    (inputs, out, interim)
}
