//! Werkzeuge rund um Auswahl und Themen: Auswahl nach Ebene und Typ, Themen teilen,
//! zusammenführen, sperren, an Anfang/Ende verschieben, kopieren, Größe festlegen und freie
//! Themen ausrichten und verteilen.

use crate::engine::{always, graft, not_root, parse_outline, str_param, CommandSpec, Result, Session};
use crate::model::{Map, NodeId, P_HEIGHT, P_LOCKED, P_MARGIN, P_WIDTH};
use serde_json::{json, Value as Json};

macro_rules! cmd {
    ($id:literal, $label:literal, [$($m:literal),*], $sc:expr, $params:literal, $en:expr, $run:expr) => {
        CommandSpec { id: $id, label: $label, menu: &[$($m),*], shortcut: $sc, params: $params, enabled: $en, run: $run, undoable: true }
    };
    (query $id:literal, $label:literal, [$($m:literal),*], $sc:expr, $params:literal, $en:expr, $run:expr) => {
        CommandSpec { id: $id, label: $label, menu: &[$($m),*], shortcut: $sc, params: $params, enabled: $en, run: $run, undoable: false }
    };
}

/// Befehle, die einen gesperrten Punkt ändern würden.
pub const LOCK_GUARDED: &[&str] = &[
    "node.edit", "node.set", "node.delete", "node.move", "node.reparent", "node.moveUp", "node.moveDown", "node.outdent", "node.indent", "node.float", "node.attach",
    "node.resetPosition", "node.bend", "edit.cut", "node.font", "node.fontStep", "node.changeCase", "format.bold", "format.marker", "format.branchColor", "format.clear",
    "node.split", "node.merge", "node.moveTo", "node.size", "node.image", "node.clipart", "node.formula", "node.table", "edit.replace", "node.style",
];

/// Ids aus `ids` (Zahlen oder Pfade); fehlt die Liste, die Auswahl.
pub fn ids_param(s: &Session, p: &Json) -> Result<Vec<NodeId>> {
    match p.get("ids") {
        Some(Json::Array(a)) => {
            let mut v = Vec::with_capacity(a.len());
            for x in a {
                let id = s.node_ref(Some(x))?;
                if !v.contains(&id) {
                    v.push(id);
                }
            }
            Ok(v)
        }
        Some(Json::Null) | None => Ok(vec![s.target(p)?]),
        Some(_) => Err("ids: Liste von Punkten erwartet".into()),
    }
}

/// Sichtbare Punkte (nicht unter eingeklappten) in Lesereihenfolge.
pub fn visible(map: &Map) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![map.root];
    while let Some(id) = stack.pop() {
        out.push(id);
        if !map.nodes[id].folded || id == map.root {
            stack.extend(map.nodes[id].children.iter().rev().copied());
        }
    }
    out
}

/// Art eines Punkts für „Denselben Typ auswählen“.
fn kind_of(map: &Map, id: NodeId) -> u8 {
    let n = &map.nodes[id];
    if id == map.root {
        0
    } else if n.free.is_some() && n.parent == Some(map.root) {
        3
    } else if n.parent == Some(map.root) {
        1
    } else {
        2
    }
}

/// Die Punkte, die eine Auswahlart trifft (`sel` = bisherige Auswahl).
pub fn select(map: &Map, mode: &str, sel: &[NodeId]) -> Result<Vec<NodeId>> {
    let vis = visible(map);
    let has = |id: &NodeId| sel.contains(id);
    let v: Vec<NodeId> = match mode {
        "all" => vis,
        "sameLevel" => {
            let levels: Vec<usize> = sel.iter().map(|&i| map.depth(i)).collect();
            vis.into_iter().filter(|&i| levels.contains(&map.depth(i)) && kind_of(map, i) != 3).collect()
        }
        "nextLevel" => {
            let v: Vec<NodeId> = vis.into_iter().filter(|&i| map.nodes[i].parent.is_some_and(|p| has(&p)) && !(map.nodes[i].free.is_some() && map.nodes[i].parent == Some(map.root))).collect();
            if v.is_empty() {
                return Err("keine sichtbaren Unterpunkte".into());
            }
            v
        }
        "sameType" => {
            let kinds: Vec<u8> = sel.iter().map(|&i| kind_of(map, i)).collect();
            vis.into_iter().filter(|&i| kinds.contains(&kind_of(map, i))).collect()
        }
        "invert" => vis.into_iter().filter(|i| !has(i)).collect(),
        "parents" => vis.into_iter().filter(|&i| !map.nodes[i].children.is_empty()).collect(),
        "branch" => {
            let mut out = Vec::new();
            for &s in sel {
                let mut stack = vec![s];
                while let Some(id) = stack.pop() {
                    if !out.contains(&id) {
                        out.push(id);
                    }
                    if !map.nodes[id].folded {
                        stack.extend(map.nodes[id].children.iter().copied());
                    }
                }
            }
            out
        }
        "floating" => vis.into_iter().filter(|&i| kind_of(map, i) == 3).collect(),
        "boundaries" => vis.into_iter().filter(|&i| map.nodes[i].boundary.is_some()).collect(),
        "summaries" => vis.into_iter().filter(|&i| map.nodes[i].summary.is_some()).collect(),
        "callouts" => vis.into_iter().filter(|&i| map.nodes[i].callout.is_some()).collect(),
        "tagged" => vis.into_iter().filter(|&i| !map.nodes[i].tags().is_empty()).collect(),
        "tasks" => vis.into_iter().filter(|&i| map.nodes[i].has_task()).collect(),
        "locked" => vis.into_iter().filter(|&i| map.nodes[i].locked()).collect(),
        _ => return Err(format!("unbekannte Auswahl „{mode}“")),
    };
    Ok(v)
}

/// Neuer Punkt mit Text und Format von `from`, aber ohne Unterpunkte, Aufgaben und Kennung.
fn copy_node(map: &mut Map, from: NodeId, parent: NodeId, index: usize) -> NodeId {
    let mut n = map.nodes[from].clone();
    n.children.clear();
    n.parent = Some(parent);
    n.uid.clear();
    n.free = None;
    n.offset = None;
    n.bend = None;
    n.set_prop(P_LOCKED, None);
    map.nodes.push(n);
    let id = map.nodes.len() - 1;
    let kids = &mut map.nodes[parent].children;
    kids.insert(index.min(kids.len()), id);
    id
}

/// Zerlegt einen Text in Teile: mehrere Zeilen, sonst Sätze, sonst an Kommas/Semikolons.
pub fn split_parts(text: &str, by: &str) -> Vec<String> {
    let clean = |v: Vec<&str>| -> Vec<String> { v.into_iter().map(str::trim).filter(|t| !t.is_empty()).map(String::from).collect() };
    match by {
        "lines" => clean(text.lines().collect()),
        "sentences" => {
            let mut out = Vec::new();
            let mut cur = String::new();
            let chars: Vec<char> = text.chars().collect();
            for (i, &c) in chars.iter().enumerate() {
                cur.push(c);
                let end = matches!(c, '.' | '!' | '?' | '。' | '！' | '？') && chars.get(i + 1).is_none_or(|n| n.is_whitespace());
                if end || c == '\n' {
                    out.push(std::mem::take(&mut cur));
                }
            }
            out.push(cur);
            out.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect()
        }
        "commas" => clean(text.split([',', ';', '、', '，']).collect()),
        "words" => clean(text.split_whitespace().collect()),
        _ => {
            for b in ["lines", "sentences", "commas"] {
                let v = split_parts(text, b);
                if v.len() > 1 {
                    return v;
                }
            }
            vec![text.trim().to_string()]
        }
    }
}

/// Punkt mit linker Kante, Oberkante, Breite, Höhe.
type Bx = (NodeId, f32, f32, f32, f32);

fn locked_ok(s: &Session, t: NodeId) -> Result<()> {
    if s.map.nodes[t].locked() { Err("der Punkt ist gesperrt".into()) } else { Ok(()) }
}

fn px_param(p: &Json, key: &str, lo: f32, hi: f32) -> Result<Option<Option<String>>> {
    match p.get(key) {
        None => Ok(None),
        Some(Json::Null) => Ok(Some(None)),
        Some(v) => {
            let x = v.as_f64().ok_or_else(|| format!("{key}: Zahl in px oder null"))? as f32;
            if !(lo..=hi).contains(&x) {
                return Err(format!("{key}: {lo}–{hi} px"));
            }
            Ok(Some(Some(format!("{x:.0}"))))
        }
    }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        // ----- Auswahl -----
        cmd!(query "select.nodes", "Auswählen nach Art", ["Start", "Bearbeiten"], None,
            "{mode: all|sameLevel|nextLevel|sameType|invert|parents|branch|floating|boundaries|summaries|callouts|tagged|tasks|locked, ids?: [Punkte] (bisherige Auswahl, sonst die gewählte)} – liefert ids; die Oberfläche markiert sie",
            always, |s, p| {
                let mode = str_param(p, "mode").ok_or("mode fehlt")?;
                let sel = ids_param(s, p)?;
                let ids = select(&s.map, mode, &sel)?;
                if let Some(&first) = ids.first() {
                    if !ids.contains(&s.sel) {
                        s.sel = first;
                    }
                }
                Ok(json!({"ids": ids, "count": ids.len()}))
            }),
        cmd!(query "select.arrows", "Alle Beziehungen auswählen", ["Start", "Bearbeiten"], None, "{} – liefert die Nummern aller Beziehungen", always, |s, _| {
            Ok(json!({"indices": (0..s.map.arrows.len()).collect::<Vec<_>>()}))
        }),
        // ----- Themen-Werkzeuge -----
        cmd!("node.split", "Thema aufteilen", ["Start", "Thema"], None,
            "{id|path|find?, by?: auto|lines|sentences|commas|words} – erster Teil bleibt, die übrigen werden Nachbarpunkte (am zentralen Thema: Unterpunkte)",
            locked_ok, |s, p| {
                let id = s.target(p)?;
                let parts = split_parts(&s.map.nodes[id].text, str_param(p, "by").unwrap_or("auto"));
                if parts.len() < 2 {
                    return Err("der Text lässt sich nicht aufteilen".into());
                }
                s.map.nodes[id].text = parts[0].clone();
                let mut made = Vec::new();
                let (parent, mut at) = match s.map.nodes[id].parent {
                    Some(pa) if s.map.nodes[id].free.is_none() => (pa, s.map.nodes[pa].children.iter().position(|&c| c == id).unwrap_or(0) + 1),
                    _ => (id, s.map.nodes[id].children.len()),
                };
                for t in &parts[1..] {
                    let n = copy_node(&mut s.map, id, parent, at);
                    s.map.nodes[n].text = t.clone();
                    s.map.nodes[n].note.clear();
                    s.map.nodes[n].callout = None;
                    s.map.nodes[n].summary = None;
                    s.map.nodes[n].boundary = None;
                    s.map.nodes[n].image = None;
                    s.map.nodes[n].table = None;
                    s.map.nodes[n].formula = None;
                    if parent == s.map.root {
                        s.map.nodes[n].side = s.map.nodes[id].side;
                    }
                    made.push(n);
                    at += 1;
                }
                Ok(json!({"ids": made}))
            }),
        cmd!("node.merge", "Themen zusammenführen", ["Start", "Thema"], None,
            "{ids: [Punkte], sep?: string (Standard Zeilenumbruch)} – Texte, Notizen, Symbole und Unterpunkte kommen in den ersten Punkt, die übrigen werden gelöscht",
            always, |s, p| {
                let ids = ids_param(s, p)?;
                if ids.len() < 2 {
                    return Err("mindestens zwei Punkte auswählen".into());
                }
                let first = ids[0];
                let sep = str_param(p, "sep").unwrap_or("\n").to_string();
                for &o in &ids[1..] {
                    if o == s.map.root {
                        return Err("das zentrale Thema kann nicht in ein anderes Thema übergehen".into());
                    }
                    if s.map.is_ancestor(o, first) {
                        return Err("ein Punkt kann nicht in seinen eigenen Unterpunkt übergehen".into());
                    }
                    if s.map.nodes[o].locked() {
                        return Err("ein Punkt ist gesperrt".into());
                    }
                }
                if s.map.nodes[first].locked() {
                    return Err("der Punkt ist gesperrt".into());
                }
                for &o in &ids[1..] {
                    if !s.map.nodes[o].alive || s.map.is_ancestor(o, first) {
                        continue;
                    }
                    let n = s.map.nodes[o].clone();
                    let f = &mut s.map.nodes[first];
                    if !n.text.trim().is_empty() {
                        if !f.text.trim().is_empty() {
                            f.text.push_str(&sep);
                        }
                        f.text.push_str(&n.text);
                    }
                    if !n.note.is_empty() {
                        if !f.note.is_empty() {
                            f.note.push('\n');
                        }
                        f.note.push_str(&n.note);
                    }
                    for i in n.icons {
                        if !f.icons.contains(&i) {
                            f.icons.push(i);
                        }
                    }
                    for c in n.children.clone() {
                        s.map.reparent(c, first);
                    }
                    // Beziehungen zum verschwundenen Punkt gehen auf den ersten über
                    for a in &mut s.map.arrows {
                        if a.from == o {
                            a.from = first;
                        }
                        if a.to == o {
                            a.to = first;
                        }
                    }
                    s.map.arrows.retain(|a| a.from != a.to);
                    s.map.remove(o);
                }
                s.sel = first;
                Ok(json!({"id": first}))
            }),
        cmd!("node.lock", "Sperren", ["Start", "Thema"], None, "{id|path|find?, locked?: bool (sonst umschalten)} – gesperrte Punkte lassen sich nicht ändern, verschieben oder löschen", always, |s, p| {
            let id = s.target(p)?;
            let on = p.get("locked").and_then(Json::as_bool).unwrap_or(!s.map.nodes[id].locked());
            s.map.nodes[id].set_prop(P_LOCKED, on.then_some("true"));
            Ok(json!({"locked": on}))
        }),
        cmd!("node.moveTo", "An Anfang/Ende verschieben", ["Start", "Anordnen"], None, "{id|path|find?, pos: first|last}", not_root, |s, p| {
            let id = s.target(p)?;
            let parent = s.map.nodes[id].parent.ok_or("kein Elternpunkt")?;
            let kids = &mut s.map.nodes[parent].children;
            kids.retain(|&c| c != id);
            match str_param(p, "pos") {
                Some("first") => kids.insert(0, id),
                Some("last") => kids.push(id),
                _ => return Err("pos: first oder last".into()),
            }
            Ok(json!({"path": s.path_of(id)}))
        }),
        cmd!("node.copy", "Thema kopieren nach", ["Start", "Thema"], None,
            "{id|path|find?, where: up|down|child} – Kopie des Punkts (ohne Unterpunkte) davor, dahinter oder als Unterpunkt",
            always, |s, p| {
                let id = s.target(p)?;
                let n = match str_param(p, "where") {
                    Some("child") => {
                        let at = s.map.nodes[id].children.len();
                        s.map.nodes[id].folded = false;
                        copy_node(&mut s.map, id, id, at)
                    }
                    Some(w @ ("up" | "down")) => {
                        let parent = s.map.nodes[id].parent.ok_or("das zentrale Thema hat keinen Nachbarn")?;
                        let at = s.map.nodes[parent].children.iter().position(|&c| c == id).unwrap_or(0) + usize::from(w == "down");
                        let n = copy_node(&mut s.map, id, parent, at);
                        s.map.nodes[n].free = s.map.nodes[id].free.map(|(x, y)| (x, y + if w == "down" { 50.0 } else { -50.0 }));
                        n
                    }
                    _ => return Err("where: up, down oder child".into()),
                };
                s.sel = n;
                Ok(json!({"id": n, "path": s.path_of(n)}))
            }),
        cmd!("node.size", "Größe des Themas", ["Format", "Thema"], None,
            "{id|path|find?, width?: px|null (Textbreite für den Umbruch, 40–1200), height?: px|null (Mindesthöhe, 10–800), margin?: px|null (zusätzlicher Innenrand, 0–60)}",
            locked_ok, |s, p| {
                let id = s.target(p)?;
                let w = px_param(p, "width", 40.0, 1200.0)?;
                let h = px_param(p, "height", 10.0, 800.0)?;
                let m = px_param(p, "margin", 0.0, 60.0)?;
                let n = &mut s.map.nodes[id];
                for (k, v) in [(P_WIDTH, w), (P_HEIGHT, h), (P_MARGIN, m)] {
                    if let Some(v) = v {
                        n.set_prop(k, v.as_deref());
                    }
                }
                Ok(json!({"width": n.prop_f32(P_WIDTH), "height": n.prop_f32(P_HEIGHT), "margin": n.prop_f32(P_MARGIN)}))
            }),
        cmd!("node.clearText", "Gesamten Text löschen", ["Start", "Thema"], None, "{ids?: [Punkte] (sonst die ganze Map)} – leert den Text, Notizen bleiben", always, |s, p| {
            let ids = if p.get("ids").is_some() { ids_param(s, p)? } else { s.map.preorder() };
            let mut n = 0;
            for id in ids {
                if !s.map.nodes[id].locked() && !s.map.nodes[id].text.is_empty() {
                    s.map.nodes[id].text.clear();
                    n += 1;
                }
            }
            Ok(json!({"cleared": n}))
        }),
        cmd!("node.alignFree", "Freie Themen ausrichten", ["Start", "Anordnen"], None,
            "{ids: [freie Themen], mode: left|right|top|bottom|hcenter|vcenter|hdistribute|vdistribute, sizes?: {id: [breite, höhe]} (sonst geschätzt)}",
            always, |s, p| {
                let ids: Vec<NodeId> = ids_param(s, p)?.into_iter().filter(|&i| s.map.nodes[i].free.is_some() && s.map.nodes[i].parent == Some(s.map.root)).collect();
                let mode = str_param(p, "mode").ok_or("mode fehlt")?;
                let min = if mode.ends_with("distribute") { 3 } else { 2 };
                if ids.len() < min {
                    return Err(format!("mindestens {min} freie Themen auswählen"));
                }
                let size = |id: NodeId| -> (f32, f32) {
                    p.get("sizes")
                        .and_then(|m| m.get(id.to_string()))
                        .and_then(Json::as_array)
                        .and_then(|a| Some((a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32)))
                        .filter(|(w, h)| w.is_finite() && h.is_finite())
                        .unwrap_or_else(|| (crate::layout::estimate_text_width(&s.map.nodes[id].text) + 24.0, 34.0))
                };
                // gespeichert ist die Mitte der linken Kante
                let rects: Vec<Bx> = ids
                    .iter()
                    .map(|&i| {
                        let (x, y) = s.map.nodes[i].free.unwrap_or_default();
                        let (w, h) = size(i);
                        (i, x, y - h / 2.0, w, h)
                    })
                    .collect();
                let mut out: Vec<(NodeId, f32, f32)> = rects.iter().map(|r| (r.0, r.1, r.2)).collect();
                let fold = |f: fn(f32, f32) -> f32, init: f32, g: &dyn Fn(&Bx) -> f32| rects.iter().map(g).fold(init, f);
                match mode {
                    "left" => {
                        let v = fold(f32::min, f32::MAX, &|r| r.1);
                        out.iter_mut().for_each(|o| o.1 = v);
                    }
                    "right" => {
                        let v = fold(f32::max, f32::MIN, &|r| r.1 + r.3);
                        for (o, r) in out.iter_mut().zip(&rects) {
                            o.1 = v - r.3;
                        }
                    }
                    "top" => {
                        let v = fold(f32::min, f32::MAX, &|r| r.2);
                        out.iter_mut().for_each(|o| o.2 = v);
                    }
                    "bottom" => {
                        let v = fold(f32::max, f32::MIN, &|r| r.2 + r.4);
                        for (o, r) in out.iter_mut().zip(&rects) {
                            o.2 = v - r.4;
                        }
                    }
                    "hcenter" => {
                        let v = rects.iter().map(|r| r.1 + r.3 / 2.0).sum::<f32>() / rects.len() as f32;
                        for (o, r) in out.iter_mut().zip(&rects) {
                            o.1 = v - r.3 / 2.0;
                        }
                    }
                    "vcenter" => {
                        let v = rects.iter().map(|r| r.2 + r.4 / 2.0).sum::<f32>() / rects.len() as f32;
                        for (o, r) in out.iter_mut().zip(&rects) {
                            o.2 = v - r.4 / 2.0;
                        }
                    }
                    "hdistribute" | "vdistribute" => {
                        let horiz = mode == "hdistribute";
                        let mut order: Vec<usize> = (0..rects.len()).collect();
                        order.sort_by(|&a, &b| {
                            let (ka, kb) = if horiz { (rects[a].1, rects[b].1) } else { (rects[a].2, rects[b].2) };
                            ka.total_cmp(&kb)
                        });
                        let (first, last) = (&rects[order[0]], &rects[*order.last().unwrap_or(&0)]);
                        let span = if horiz { last.1 + last.3 - first.1 } else { last.2 + last.4 - first.2 };
                        let used: f32 = rects.iter().map(|r| if horiz { r.3 } else { r.4 }).sum();
                        let gap = (span - used) / (rects.len() - 1) as f32;
                        let mut cur = if horiz { first.1 } else { first.2 };
                        for &i in &order {
                            if horiz {
                                out[i].1 = cur;
                                cur += rects[i].3 + gap;
                            } else {
                                out[i].2 = cur;
                                cur += rects[i].4 + gap;
                            }
                        }
                    }
                    _ => return Err(format!("unbekannte Ausrichtung „{mode}“")),
                }
                for ((id, x, top), r) in out.into_iter().zip(&rects) {
                    s.map.nodes[id].free = Some((x, top + r.4 / 2.0));
                }
                Ok(json!({"moved": rects.len()}))
            }),
        cmd!("edit.pasteSpecial", "Inhalte einfügen", ["Start", "Zwischenablage"], Some("Cmd+Alt+V"),
            "{text: string, as?: outline|lines|single|table|html|markdown (Standard outline), id|path?: Ziel} – Gliederung (Einrückung = Ebene), jede Zeile ein Unterpunkt, alles als ein Thema, als Tabelle (Tab, ; oder , getrennt), HTML oder Markdown",
            always, |s, p| {
                let parent = s.target(p)?;
                let text = str_param(p, "text").ok_or("text fehlt")?;
                if text.trim().is_empty() {
                    return Err("nichts zum Einfügen".into());
                }
                let mode = str_param(p, "as").unwrap_or("outline");
                let subs: Vec<Map> = match mode {
                    "outline" => parse_outline(text),
                    "lines" => text.lines().map(str::trim).filter(|l| !l.is_empty()).map(Map::new).collect(),
                    "single" => vec![Map::new(text.trim())],
                    "table" => {
                        let sep = if text.contains('\t') { '\t' } else if text.contains(';') { ';' } else { ',' };
                        let t: String = text.lines().filter(|l| !l.trim().is_empty()).map(|l| l.split(sep).map(str::trim).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n");
                        let table = crate::model::decode_table(&t).ok_or("keine Tabelle erkannt")?;
                        let mut m = Map::new("");
                        m.nodes[0].table = Some(table);
                        vec![m]
                    }
                    "html" => vec![crate::formats::html(text, "")],
                    "markdown" => vec![crate::import::markdown(text, "")],
                    other => return Err(format!("unbekannte Art „{other}“")),
                };
                let mut ids = Vec::new();
                for sub in &subs {
                    // Dokument ohne eigene Überschrift: seine Punkte direkt einhängen
                    if matches!(mode, "html" | "markdown") && sub.nodes[sub.root].text.is_empty() {
                        for &c in &sub.nodes[sub.root].children {
                            let part = crate::engine::subtree(sub, c);
                            ids.push(graft(&mut s.map, parent, &part, None));
                        }
                    } else {
                        ids.push(graft(&mut s.map, parent, sub, None));
                    }
                }
                if ids.is_empty() {
                    return Err("nichts zum Einfügen".into());
                }
                s.map.nodes[parent].folded = false;
                s.sel = *ids.last().unwrap_or(&parent);
                Ok(json!({"inserted": ids.len(), "ids": ids}))
            }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Map;

    fn sample() -> (Session, NodeId, NodeId, NodeId) {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "A");
        let b = m.add_child(m.root, "B");
        let c = m.add_child(a, "C");
        m.add_child(b, "D");
        (Session::new(m), a, b, c)
    }

    #[test]
    fn selection_modes() {
        let (mut s, a, b, c) = sample();
        let ids = |v: &Json| v["ids"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect::<Vec<_>>();
        let r = s.execute("select.nodes", json!({"mode": "sameLevel", "ids": [a]})).unwrap();
        assert_eq!(ids(&r), vec![a, b]);
        let r = s.execute("select.nodes", json!({"mode": "nextLevel", "ids": [a, b]})).unwrap();
        assert_eq!(ids(&r).len(), 2);
        assert!(ids(&r).contains(&c));
        let r = s.execute("select.nodes", json!({"mode": "invert", "ids": [a]})).unwrap();
        assert_eq!(ids(&r).len(), 4);
        let r = s.execute("select.nodes", json!({"mode": "parents"})).unwrap();
        assert_eq!(ids(&r).len(), 3);
        assert!(s.execute("select.nodes", json!({"mode": "xyz"})).is_err());
    }

    #[test]
    fn split_merge_lock() {
        let (mut s, a, _, _) = sample();
        s.execute("node.set", json!({"id": a, "newText": "eins\nzwei\ndrei"})).unwrap();
        s.execute("node.split", json!({"id": a})).unwrap();
        let root = s.map.root;
        let kids: Vec<String> = s.map.nodes[root].children.iter().map(|&c| s.map.nodes[c].text.clone()).collect();
        assert_eq!(kids, vec!["eins", "zwei", "drei", "B"]);
        let two = s.map.nodes[root].children[1];
        s.execute("node.merge", json!({"ids": [a, two], "sep": " "})).unwrap();
        assert_eq!(s.map.nodes[a].text, "eins zwei");
        s.execute("node.lock", json!({"id": a})).unwrap();
        assert!(s.execute("node.delete", json!({"id": a})).is_err());
        assert!(s.execute("node.edit", json!({"id": a, "newText": "x"})).is_err());
        s.execute("node.lock", json!({"id": a})).unwrap();
        s.execute("node.edit", json!({"id": a, "newText": "x"})).unwrap();
        // Sperre überlebt Speichern und Laden
        s.execute("node.lock", json!({"id": a, "locked": true})).unwrap();
        let xml = crate::mm::write(&s.map);
        let back = crate::mm::parse(&xml).unwrap();
        assert!(back.nodes.iter().any(|n| n.locked()));
    }

    #[test]
    fn move_copy_size_align() {
        let (mut s, a, b, _) = sample();
        s.execute("node.moveTo", json!({"id": b, "pos": "first"})).unwrap();
        assert_eq!(s.map.nodes[s.map.root].children[0], b);
        let r = s.execute("node.copy", json!({"id": a, "where": "child"})).unwrap();
        let n = r["id"].as_u64().unwrap() as usize;
        assert_eq!(s.map.nodes[n].parent, Some(a));
        assert_eq!(s.map.nodes[n].text, "A");
        s.execute("node.size", json!({"id": a, "width": 120, "margin": 8})).unwrap();
        assert_eq!(s.map.nodes[a].prop_f32(P_WIDTH), Some(120.0));
        assert!(s.execute("node.size", json!({"id": a, "width": 5})).is_err());
        let f1 = s.execute("node.addFloating", json!({"text": "f1", "x": 0, "y": 200})).unwrap()["id"].as_u64().unwrap();
        let f2 = s.execute("node.addFloating", json!({"text": "f2", "x": 50, "y": 300})).unwrap()["id"].as_u64().unwrap();
        s.execute("node.alignFree", json!({"ids": [f1, f2], "mode": "left"})).unwrap();
        assert_eq!(s.map.nodes[f1 as usize].free.unwrap().0, s.map.nodes[f2 as usize].free.unwrap().0);
    }

    #[test]
    fn paste_special_modes() {
        let (mut s, a, _, _) = sample();
        let before = s.map.count();
        s.execute("edit.pasteSpecial", json!({"id": a, "text": "x\n  y\nz", "as": "outline"})).unwrap();
        assert_eq!(s.map.count(), before + 3);
        s.execute("edit.pasteSpecial", json!({"id": a, "text": "x\n  y\nz", "as": "lines"})).unwrap();
        assert_eq!(s.map.count(), before + 6);
        s.execute("edit.pasteSpecial", json!({"id": a, "text": "x\ny", "as": "single"})).unwrap();
        assert_eq!(s.map.count(), before + 7);
        let r = s.execute("edit.pasteSpecial", json!({"id": a, "text": "a;b\n1;2", "as": "table"})).unwrap();
        let t = r["ids"][0].as_u64().unwrap() as usize;
        assert_eq!(s.map.nodes[t].table.as_ref().unwrap()[1][1], "2");
        s.execute("edit.pasteSpecial", json!({"id": a, "text": "<ul><li>h1</li><li>h2</li></ul>", "as": "html"})).unwrap();
        assert_eq!(s.map.count(), before + 10);
    }

    #[test]
    fn split_text_variants() {
        assert_eq!(split_parts("Eins. Zwei! Drei?", "auto"), vec!["Eins.", "Zwei!", "Drei?"]);
        assert_eq!(split_parts("a, b; c", "auto"), vec!["a", "b", "c"]);
        assert_eq!(split_parts("ein Wort", "auto"), vec!["ein Wort"]);
    }
}
