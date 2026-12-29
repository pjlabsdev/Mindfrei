//! Teilbäume ausschneiden, einfügen und als Gliederungstext.

use super::*;

// ---------- Teilbäume ----------

/// Inhalt der Zwischenablage: der Teilbaum samt Beziehungen in ihm, beim Ausschneiden
/// auch die Beziehungen nach draußen, damit Ausschneiden + Einfügen nichts verliert.
#[derive(Clone, Debug)]
pub struct Clip {
    pub map: Map,
    /// Beziehungen zwischen Punkten im Teilbaum und Punkten außerhalb (nur beim Ausschneiden)
    pub outer: Vec<OuterArrow>,
    /// ausgeschnitten statt kopiert: das erste Einfügen verschiebt (Kennungen bleiben)
    pub cut: bool,
}

impl Clip {
    pub fn copy(map: Map) -> Self {
        Clip { map, outer: Vec::new(), cut: false }
    }
}

/// Eine Beziehung zwischen dem Teilbaum in der Zwischenablage und einem Punkt außerhalb.
#[derive(Clone, Debug)]
pub struct OuterArrow {
    /// Beschriftung, Farbe und Biegung; `from`/`to` werden beim Einfügen neu gesetzt
    pub arrow: Arrow,
    /// Punkt im Teilbaum (Index in `Clip::map`)
    pub inner: NodeId,
    /// Kennung (`uid`) des Punkts außerhalb
    pub other: String,
    /// die Beziehung geht vom Teilbaum aus
    pub outgoing: bool,
}

/// Kopiert den Teilbaum ab `id` in eine eigene Map, mit den Beziehungen, die ganz in ihm liegen.
pub fn subtree(map: &Map, id: NodeId) -> Map {
    subtree_ids(map, id).0
}

/// Wie [`subtree`], liefert zusätzlich die Zuordnung alter Index → Index in der Kopie.
pub(super) fn subtree_ids(map: &Map, id: NodeId) -> (Map, Vec<Option<NodeId>>) {
    let mut out = Map::new("");
    let mut ids = vec![None; map.nodes.len()];
    out.nodes[0] = map.nodes[id].clone();
    if id == map.root {
        // Lage des zentralen Themas und der ganzen Map gilt nicht für die Kopie
        out.nodes[0].offset = None;
        out.nodes[0].set_prop(crate::model::P_MAP_SHIFT, None);
    }
    // eine Kopie beginnt ohne offene Änderungen, als gelöscht Markiertes bleibt zurück
    out.nodes[0].changes.clear();
    out.nodes[0].set_prop(crate::track::P_TRACK, None);
    out.nodes[0].parent = None;
    out.nodes[0].children.clear();
    ids[id] = Some(0);
    fn copy(map: &Map, from: NodeId, out: &mut Map, to: NodeId, ids: &mut Vec<Option<NodeId>>) {
        for &c in &map.nodes[from].children {
            if map.nodes[c].has_change(crate::track::Kind::Delete) {
                continue;
            }
            let mut n = map.nodes[c].clone();
            n.changes.clear();
            n.parent = Some(to);
            n.children.clear();
            out.nodes.push(n);
            let nid = out.nodes.len() - 1;
            out.nodes[to].children.push(nid);
            if let Some(slot) = ids.get_mut(c) {
                *slot = Some(nid);
            }
            crate::model::deep(|| copy(map, c, out, nid, ids));
        }
    }
    copy(map, id, &mut out, 0, &mut ids);
    let at = |n: NodeId| ids.get(n).copied().flatten();
    for a in &map.arrows {
        if let (Some(from), Some(to)) = (at(a.from), at(a.to)) {
            out.arrows.push(Arrow { from, to, ..a.clone() });
        }
    }
    (out, ids)
}

/// Schneidet den Teilbaum ab `id` aus: entfernt ihn aus der Map und gibt ihn mit allen
/// Beziehungen zurück, auch denen nach draußen. Gibt außerdem den neu zu wählenden Punkt zurück.
pub fn cut_subtree(map: &mut Map, id: NodeId) -> Option<(Clip, NodeId)> {
    map.nodes[id].parent?;
    // Kennungen sichern: die Wurzel (erkennt beim Einfügen das Verschieben) und die Punkte
    // außerhalb, mit denen Beziehungen bestehen
    map.ensure_uid(id);
    let (_, ids) = subtree_ids(map, id);
    let inside = |n: NodeId| ids.get(n).copied().flatten();
    let crossing: Vec<(Arrow, NodeId, NodeId, bool)> = map
        .arrows
        .iter()
        .filter_map(|a| match (inside(a.from), inside(a.to)) {
            (Some(i), None) => Some((a.clone(), i, a.to, true)),
            (None, Some(i)) => Some((a.clone(), i, a.from, false)),
            _ => None,
        })
        .collect();
    let mut outer = Vec::with_capacity(crossing.len());
    for (arrow, inner, other, outgoing) in crossing {
        let other = map.ensure_uid(other);
        outer.push(OuterArrow { arrow, inner, other, outgoing });
    }
    let sub = subtree(map, id);
    let next = map.remove(id)?;
    Some((Clip { map: sub, outer, cut: true }, next))
}

/// Fügt die Zwischenablage unter `parent` ein. Das erste Einfügen nach dem Ausschneiden
/// verschiebt: Kennungen (Ziele von Links) bleiben, Beziehungen nach draußen kommen zurück.
/// Sonst entsteht eine Kopie mit eigenen Kennungen; Links und Beziehungen innerhalb der
/// Kopie zeigen auf die kopierten Punkte.
pub fn paste_clip(map: &mut Map, parent: NodeId, clip: &Clip, index: Option<usize>) -> NodeId {
    paste_clip_ids(map, parent, clip, index)[clip.map.root]
}

/// Wie [`paste_clip`], liefert die Zuordnung Index in `clip.map` → neuer Index.
pub(super) fn paste_clip_ids(map: &mut Map, parent: NodeId, clip: &Clip, index: Option<usize>) -> Vec<NodeId> {
    let root_uid = &clip.map.nodes[clip.map.root].uid;
    // nur noch als gelöscht markiert ist beim Nachverfolgen auch weg
    let alive = |map: &Map, uid: &str| (0..map.nodes.len()).find(|&i| map.nodes[i].alive && map.nodes[i].uid == uid && !map.marked_deleted(i));
    let moving = clip.cut && !root_uid.is_empty() && alive(map, root_uid).is_none();
    let ids = graft_ids(map, parent, &clip.map, index, moving);
    if moving {
        for o in &clip.outer {
            let (Some(other), Some(&inner)) = (alive(map, &o.other), ids.get(o.inner)) else { continue };
            let (from, to) = if o.outgoing { (inner, other) } else { (other, inner) };
            if !map.arrows.iter().any(|a| a.from == from && a.to == to) {
                map.arrows.push(Arrow { from, to, ..o.arrow.clone() });
            }
        }
    }
    ids
}

/// Hängt `sub` als letztes Kind unter `parent` ein und gibt die neue Wurzel zurück.
/// Beziehungen und Links innerhalb von `sub` zeigen danach auf die eingefügten Punkte.
pub fn graft(map: &mut Map, parent: NodeId, sub: &Map, index: Option<usize>) -> NodeId {
    graft_ids(map, parent, sub, index, false)[sub.root]
}

/// Wie [`graft`], liefert die Zuordnung Index in `sub` → neuer Index. Mit `keep_uids` behalten
/// die Punkte ihre Kennung, sofern kein lebender Punkt sie schon trägt (Verschieben).
pub(super) fn graft_ids(map: &mut Map, parent: NodeId, sub: &Map, index: Option<usize>, keep_uids: bool) -> Vec<NodeId> {
    fn put(map: &mut Map, parent: NodeId, sub: &Map, sid: NodeId, index: Option<usize>, ids: &mut Vec<NodeId>) -> NodeId {
        let mut n = sub.nodes[sid].clone();
        n.parent = Some(parent);
        n.children.clear();
        n.alive = true;
        // Kopien bekommen eine eigene Kennung (wird unten bei Bedarf vergeben)
        n.uid.clear();
        // frei schweben nur Hauptpunkte
        if parent != map.root || sid != sub.root {
            n.free = None;
        }
        map.nodes.push(n);
        let id = map.nodes.len() - 1;
        if let Some(slot) = ids.get_mut(sid) {
            *slot = id;
        }
        let ch = &mut map.nodes[parent].children;
        match index {
            Some(i) if i <= ch.len() => ch.insert(i, id),
            _ => ch.push(id),
        }
        for &c in &sub.nodes[sid].children {
            crate::model::deep(|| put(map, id, sub, c, None, ids));
        }
        id
    }
    let mut ids = vec![usize::MAX; sub.nodes.len()];
    let id = put(map, parent, sub, sub.root, index, &mut ids);
    if keep_uids {
        for (sid, &nid) in ids.iter().enumerate() {
            let uid = &sub.nodes[sid].uid;
            if nid != usize::MAX && !uid.is_empty() && !(0..map.nodes.len()).any(|i| map.nodes[i].alive && map.nodes[i].uid == *uid && !map.marked_deleted(i)) {
                map.nodes[nid].uid = uid.clone();
            }
        }
    }
    // Links innerhalb des Teilbaums auf die eingefügten Punkte umbiegen
    let targets: Vec<(NodeId, String)> = ids
        .iter()
        .enumerate()
        .filter(|&(sid, &nid)| nid != usize::MAX && !sub.nodes[sid].uid.is_empty() && map.nodes[nid].uid != sub.nodes[sid].uid)
        .map(|(sid, &nid)| (nid, format!("#{}", sub.nodes[sid].uid)))
        .collect();
    for (nid, old) in targets {
        let users: Vec<NodeId> = ids.iter().copied().filter(|&u| u != usize::MAX && map.nodes[u].link.as_deref() == Some(old.as_str())).collect();
        if users.is_empty() {
            continue;
        }
        let new = format!("#{}", map.ensure_uid(nid));
        for u in users {
            map.nodes[u].link = Some(new.clone());
        }
    }
    // ebenso Abhängigkeiten zwischen Aufgaben
    let wanted: std::collections::HashSet<String> = ids.iter().filter(|&&u| u != usize::MAX).flat_map(|&u| crate::plan::after_uids(&map.nodes[u])).collect();
    if !wanted.is_empty() {
        let mut new = std::collections::HashMap::new();
        for (sid, &nid) in ids.iter().enumerate() {
            let old = &sub.nodes[sid].uid;
            if nid != usize::MAX && wanted.contains(old) && map.nodes[nid].uid != *old {
                new.insert(old.clone(), map.ensure_uid(nid));
            }
        }
        for &u in ids.iter().filter(|&&u| u != usize::MAX) {
            crate::plan::rename_uids(&mut map.nodes[u], &new);
        }
    }
    // Beziehungen innerhalb des Teilbaums
    let at = |n: NodeId| ids.get(n).copied().filter(|&x| x != usize::MAX);
    for a in &sub.arrows {
        if let (Some(from), Some(to)) = (at(a.from), at(a.to)) {
            map.arrows.push(Arrow { from, to, ..a.clone() });
        }
    }
    if parent == map.root {
        // Seiten ohne den neuen Punkt zählen
        let others = || map.nodes[map.root].children.iter().filter(|&&c| c != id);
        let left = others().filter(|&&c| map.nodes[c].side == Side::Left).count();
        let right = others().count() - left;
        map.nodes[id].side = if left < right { Side::Left } else { Side::Right };
    }
    ids
}

/// Liest eine eingerückte Gliederung (Tabs, Leerzeichen, „- “, „* “, „# “) als Teilbäume.
pub fn parse_outline(text: &str) -> Vec<Map> {
    if let Some(list) = lists::from_text(text) {
        return lists::grow(list);
    }
    let mut heading_base: Option<usize> = None;
    let mut lines = Vec::new();
    for raw in text.lines() {
        if raw.trim().is_empty() {
            continue;
        }
        let expanded = raw.replace('\t', "    ");
        let mut indent = expanded.len() - expanded.trim_start().len();
        let mut t = expanded.trim_start();
        let mut boxed = lists::checkbox(t).filter(|_| t.starts_with(['☐', '☑', '☒']));
        if let Some(h) = t.strip_prefix('#') {
            let level = 1 + h.chars().take_while(|&c| c == '#').count();
            indent = (level - 1) * 1000;
            heading_base = Some(indent);
            t = h.trim_start_matches('#').trim_start();
        } else {
            if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("• ")) {
                t = r;
                boxed = lists::checkbox(t);
            }
            // Listen unter einer Überschrift gehören zu ihr
            if let Some(b) = heading_base {
                indent += b + 500;
            }
        }
        let done = boxed.map(|b| b.0);
        let t = boxed.map_or(t, |b| b.1);
        lines.push(lists::Line { indent, text: crate::import::marks::without_stars(t.trim_end()), link: None, done, look: None });
    }
    lists::grow(lines)
}

/// Dieselbe Gliederung als verschachtelte Liste in HTML, damit Textverarbeitungen echte Aufzählungen
/// daraus machen; ein einzelnes Thema bleibt Text (`None`).
pub fn outline_html(clips: &[Clip]) -> Option<String> {
    fn esc(t: &str) -> String {
        t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
    }
    fn walk(map: &Map, id: NodeId, out: &mut String) {
        let n = &map.nodes[id];
        out.push_str("<li>");
        // nur Webadressen und E-Mail: andere Ziele gibt es im fremden Dokument nicht
        let link = n.link.as_deref().filter(|l| ["http://", "https://", "mailto:"].iter().any(|p| l.starts_with(p)));
        if let Some(l) = link {
            out.push_str(&format!("<a href=\"{}\">", esc(l)));
        }
        let marks: Vec<&str> = [(n.bold, "b"), (n.italic, "i"), (n.underline, "u"), (n.strike, "s")].iter().filter(|m| m.0).map(|m| m.1).collect();
        let css = crate::office::letters::Letters::of(n).css(lists::BASE_PT);
        if !css.is_empty() {
            out.push_str(&format!("<span style=\"{css}\">"));
        }
        let spacing = crate::look::letter_spacing(n);
        if spacing != 0.0 {
            out.push_str(&format!("<span style=\"letter-spacing:{spacing}pt\">"));
        }
        let caps = crate::look::caps(n);
        if let Some(c) = caps {
            out.push_str(if c == crate::look::Caps::Small { "<span style=\"font-variant:small-caps\">" } else { "<span style=\"text-transform:uppercase\">" });
        }
        let line = crate::look::underline(n).and_then(crate::look::Underline::css);
        marks.iter().for_each(|m| match line {
            _ if *m == "s" && crate::look::strike(n) == Some(crate::look::Strike::Double) => out.push_str("<s style=\"text-decoration-style:double;text-line-through:double\">"),
            Some(l) if *m == "u" => out.push_str(&format!("<u style=\"text-decoration-style:{l}\">")),
            _ => out.push_str(&format!("<{m}>")),
        });
        out.push_str(&esc(n.text.trim_end()).replace('\n', "<br>"));
        marks.iter().rev().for_each(|m| out.push_str(&format!("</{m}>")));
        if caps.is_some() {
            out.push_str("</span>");
        }
        if spacing != 0.0 {
            out.push_str("</span>");
        }
        if !css.is_empty() {
            out.push_str("</span>");
        }
        if link.is_some() {
            out.push_str("</a>");
        }
        if !n.children.is_empty() {
            out.push_str("<ul>");
            for &c in &n.children {
                crate::model::deep(|| walk(map, c, out));
            }
            out.push_str("</ul>");
        }
        out.push_str("</li>");
    }
    if let [c] = clips {
        if c.map.nodes[c.map.root].children.is_empty() {
            return None;
        }
    }
    let mut s = String::from("<ul>");
    clips.iter().for_each(|c| walk(&c.map, c.map.root, &mut s));
    s.push_str("</ul>");
    Some(s)
}

/// Gliederung als Text, zwei Leerzeichen pro Ebene – für die System-Zwischenablage.
pub fn outline_text(map: &Map, id: NodeId) -> String {
    fn walk(map: &Map, id: NodeId, d: usize, out: &mut String) {
        out.push_str(&"  ".repeat(d));
        out.push_str(&map.nodes[id].text.replace('\n', " "));
        out.push('\n');
        for &c in &map.nodes[id].children {
            crate::model::deep(|| walk(map, c, d + 1, out));
        }
    }
    let mut s = String::new();
    walk(map, id, 0, &mut s);
    s
}
