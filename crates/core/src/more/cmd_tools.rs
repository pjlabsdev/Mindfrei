//! Befehle der Themen-Werkzeuge.

use super::*;

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
    // ----- Themen-Werkzeuge -----
    cmd!("node.moveTop", "An den Anfang", ["Start", "Anordnen"], Some("Cmd+Shift+Home"), "{id|path?} – an die erste Stelle unter den Nachbarpunkten", not_root, |s, p| {
        let id = s.target(p)?;
        s.map.move_within(id, -1_000_000);
        Ok(json!({"path": s.path_of(id)}))
    }),
    cmd!("node.moveBottom", "An das Ende", ["Start", "Anordnen"], Some("Cmd+Shift+End"), "{id|path?} – an die letzte Stelle unter den Nachbarpunkten", not_root, |s, p| {
        let id = s.target(p)?;
        s.map.move_within(id, 1_000_000);
        Ok(json!({"path": s.path_of(id)}))
    }),
    cmd!(
        "node.copyInto",
        "In Unterthema kopieren",
        ["Start", "Zwischenablage"],
        Some("Cmd+Insert"),
        "{id|path|find?: Punkt, to?: id|path (Standard: der Punkt selbst)} – Kopie des Punkts samt Unterpunkten als Unterpunkt von `to`",
        always,
        |s, p| {
            let id = s.target(p)?;
            let to = match p.get("to") {
                Some(v) if !v.is_null() => s.node_ref(Some(v)).map_err(|e| format!("to: {e}"))?,
                _ => id,
            };
            let sub = subtree(&s.map, id);
            let nid = graft(&mut s.map, to, &sub, None);
            s.map.nodes[nid].free = None;
            s.map.nodes[nid].offset = None;
            s.map.nodes[to].folded = false;
            s.sel = nid;
            Ok(json!({"id": nid}))
        }
    ),
    cmd!("node.split", "Thema teilen", ["Start", "Punkte"], None, "{id|path|find?, by?: lines|sentences|<Trennzeichen>} – jede Zeile (jeder Satz, jedes Stück) wird ein eigener Nachbarpunkt", not_root, |s, p| {
        let id = s.target(p)?;
        let parts = split_text(&s.map.nodes[id].text, str_param(p, "by"));
        if parts.len() < 2 {
            return Err("nichts zu teilen (eine Zeile)".into());
        }
        s.map.nodes[id].text = parts[0].clone();
        let mut last = id;
        let mut ids = vec![id];
        for t in &parts[1..] {
            let n = s.map.add_sibling(last, t).ok_or("kein Elternpunkt")?;
            s.map.nodes[n].side = s.map.nodes[id].side;
            ids.push(n);
            last = n;
        }
        Ok(json!({"ids": ids}))
    }),
    cmd!("node.merge", "Themen zusammenführen", ["Start", "Punkte"], None, "{ids: [erster, weitere …], sep?: Text (Standard Zeilenumbruch)} – Text und Unterpunkte der weiteren kommen zum ersten, die weiteren entfallen", always, |s, p| {
        let ids = ids_param(s, p)?;
        if ids.len() < 2 {
            return Err("mindestens zwei Punkte".into());
        }
        let first = ids[0];
        let sep = str_param(p, "sep").unwrap_or("\n").to_string();
        // alle Beteiligten vor jeder Änderung prüfen – das Ziel ebenso wie die weiteren
        if ids.iter().any(|&o| locked_in(&s.map, o, false)) {
            return Err("ein Thema ist gesperrt (Überprüfen › Schützen hebt es auf)".into());
        }
        for &o in &ids[1..] {
            if o == s.map.root || s.map.is_ancestor(o, first) {
                return Err("das zentrale Thema bzw. ein Elternpunkt des ersten lässt sich nicht hineinführen".into());
            }
            if locked_in(&s.map, o, false) {
                return Err("ein Thema ist gesperrt (Überprüfen › Schützen hebt es auf)".into());
            }
        }
        for &o in &ids[1..] {
            if !s.map.nodes[o].alive || s.map.is_ancestor(first, o) && s.map.nodes[o].parent.is_none() {
                continue;
            }
            let t = s.map.nodes[o].text.clone();
            if !t.trim().is_empty() {
                let cur = &mut s.map.nodes[first].text;
                if !cur.is_empty() {
                    cur.push_str(&sep);
                }
                cur.push_str(&t);
            }
            let note = s.map.nodes[o].note.clone();
            if !note.trim().is_empty() {
                let n = &mut s.map.nodes[first].note;
                if !n.is_empty() {
                    n.push('\n');
                }
                n.push_str(&note);
            }
            for c in s.map.nodes[o].children.clone() {
                if s.map.is_ancestor(c, first) || c == first {
                    continue;
                }
                s.map.reparent(c, first);
            }
            // Beziehungen umhängen
            for a in s.map.arrows.iter_mut() {
                if a.from == o {
                    a.from = first;
                }
                if a.to == o {
                    a.to = first;
                }
            }
            s.map.arrows.retain(|a| a.from != a.to);
            if !s.map.is_ancestor(o, first) {
                s.map.remove(o);
            }
        }
        s.sel = first;
        Ok(json!({"id": first}))
    }),
    cmd!("node.lock", "Sperren", ["Überprüfen", "Schützen"], None, "{id|path|find?, locked?: bool (sonst umschalten)} – gesperrte Themen lassen sich nicht bearbeiten, verschieben oder löschen", always, |s, p| {
        let id = s.target(p)?;
        let on = p.get("locked").and_then(Json::as_bool).unwrap_or(!s.map.nodes[id].locked());
        s.map.nodes[id].set_prop(P_LOCKED, on.then_some("true"));
        Ok(json!({"locked": on}))
    }),
    cmd!("node.size", "Größe des Themas", ["Format", "Thema"], None, "{id|path|find?, width?: px|null (feste Textbreite, umbricht), height?: px|null (Mindesthöhe), padding?: px|null (Innenrand)}", always, |s, p| {
        let id = s.target(p)?;
        let n = &mut s.map.nodes[id];
        for (k, prop, lo, hi) in [("width", P_WIDTH, 20.0, 2000.0), ("height", P_HEIGHT, 8.0, 2000.0), ("padding", P_PADDING, 0.0, 80.0)] {
            if let Some(v) = num_prop(p, k, lo, hi)? {
                n.set_prop(prop, v.as_deref());
            }
        }
        Ok(json!({"width": n.prop_f32(P_WIDTH), "height": n.prop_f32(P_HEIGHT), "padding": n.prop_f32(P_PADDING)}))
    }),
    cmd!("node.alignFree", "Freie Themen ausrichten", ["Gestalten", "Anordnung"], None, "{ids: freie Themen, mode: left|right|center|top|bottom|middle|distributeH|distributeV, widths?: [px …], heights?: [px …]}", always, |s, p| {
        let ids: Vec<NodeId> = ids_param(s, p)?.into_iter().filter(|&i| s.map.nodes[i].free.is_some()).collect();
        if ids.len() < 2 {
            return Err("mindestens zwei freie Themen".into());
        }
        let mode = str_param(p, "mode").ok_or("`mode` fehlt")?;
        let size = |key: &str, i: usize, def: f32| {
            p.get(key)
                .and_then(|a| a.get(i))
                .and_then(Json::as_f64)
                .filter(|x| x.is_finite())
                .map_or(def, |x| x as f32)
        };
        // Lage = linke Kante, senkrechte Mitte
        let mut v: Vec<Free> = ids
            .iter()
            .enumerate()
            .map(|(k, &i)| {
                let (x, y) = s.map.nodes[i].free.unwrap_or_default();
                let w = size("widths", k, crate::layout::estimate_text_width(&s.map.nodes[i].text) + 24.0);
                (i, x, y, w, size("heights", k, 30.0))
            })
            .collect();
        let fold = |f: fn(f32, f32) -> f32, g: &dyn Fn(&Free) -> f32, init: f32| v.iter().map(g).fold(init, f);
        match mode {
            "left" => {
                let m = fold(f32::min, &|e| e.1, f32::MAX);
                v.iter_mut().for_each(|e| e.1 = m);
            }
            "right" => {
                let m = fold(f32::max, &|e| e.1 + e.3, f32::MIN);
                v.iter_mut().for_each(|e| e.1 = m - e.3);
            }
            "center" => {
                let c = v.iter().map(|e| e.1 + e.3 / 2.0).sum::<f32>() / v.len() as f32;
                v.iter_mut().for_each(|e| e.1 = c - e.3 / 2.0);
            }
            "middle" => {
                let c = v.iter().map(|e| e.2).sum::<f32>() / v.len() as f32;
                v.iter_mut().for_each(|e| e.2 = c);
            }
            "top" => {
                let m = fold(f32::min, &|e| e.2 - e.4 / 2.0, f32::MAX);
                v.iter_mut().for_each(|e| e.2 = m + e.4 / 2.0);
            }
            "bottom" => {
                let m = fold(f32::max, &|e| e.2 + e.4 / 2.0, f32::MIN);
                v.iter_mut().for_each(|e| e.2 = m - e.4 / 2.0);
            }
            "distributeH" => {
                v.sort_by(|a, b| a.1.total_cmp(&b.1));
                let (a, b) = (v[0].1, v[v.len() - 1].1);
                let step = (b - a) / (v.len() - 1) as f32;
                v.iter_mut().enumerate().for_each(|(k, e)| e.1 = a + step * k as f32);
            }
            "distributeV" => {
                v.sort_by(|a, b| a.2.total_cmp(&b.2));
                let (a, b) = (v[0].2, v[v.len() - 1].2);
                let step = (b - a) / (v.len() - 1) as f32;
                v.iter_mut().enumerate().for_each(|(k, e)| e.2 = a + step * k as f32);
            }
            m => return Err(format!("unbekannte Ausrichtung „{m}“")),
        }
        for (i, x, y, _, _) in v {
            s.map.nodes[i].free = Some((x, y));
        }
        Ok(json!({"count": ids.len()}))
    }),
    ]
}
