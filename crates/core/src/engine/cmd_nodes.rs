//! Befehle für Punkte, Format, Verlauf, Zwischenablage und Ansicht.

use super::*;

/// Abstand eines neuen Nachbarn über bzw. unter einem freien Thema.
const FREE_STEP: f32 = 70.0;

/// Reihenfolge der Gliederung statt der Zeichnung?
fn in_list(p: &Json) -> bool {
    p.get("list").and_then(Json::as_bool) == Some(true)
}

/// Ein Platz vor oder zurück unter den Nachbarpunkten.
fn step(s: &mut Session, id: NodeId, p: &Json, forward: bool) {
    if in_list(p) {
        s.map.move_within(id, if forward { 1 } else { -1 });
    } else {
        s.map.step_in_row(id, forward);
    }
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        // ----- Punkte -----
        cmd!("node.addChild", "Unterpunkt anlegen", ["Start", "Punkte"], Some("Tab"), "{id|path|find?: Elternpunkt, text?: string, note?: string, link?: string}", always, |s, p| {
            let parent = s.target(p)?;
            let id = s.map.add_child(parent, str_param(p, "text").unwrap_or(""));
            s.map.nodes[parent].folded = false;
            set_extras(s, id, p);
            s.sel = id;
            Ok(json!({"id": id, "path": s.path_of(id)}))
        }),
        cmd!("node.addSibling", "Nachbarpunkt anlegen", ["Start", "Punkte"], Some("Enter"), "{id|path|find?: Bezugspunkt, text?: string}", always, |s, p| {
            let at = s.target(p)?;
            let id = if at == s.map.root { s.map.add_child(at, "") } else { s.map.add_sibling(at, "").ok_or("kein Elternpunkt")? };
            // Nachbar eines freien Themas ist wieder ein freies Thema (darunter), kein Hauptast
            s.map.nodes[id].free = s.map.nodes[at].free.map(|(x, y)| (x, y + FREE_STEP));
            set_text(s, id, p);
            set_extras(s, id, p);
            s.sel = id;
            Ok(json!({"id": id, "path": s.path_of(id)}))
        }),
        cmd!("node.addBefore", "Thema davor", ["Start", "Punkte"], None, "{id|path|find?: Bezugspunkt, text?: string} – neuer Nachbarpunkt vor dem Bezugspunkt", not_root, |s, p| {
            let at = s.target(p)?;
            let parent = s.map.nodes[at].parent.ok_or("kein Elternpunkt")?;
            let id = s.map.add_child(parent, "");
            // an die Stelle vor `at` rücken
            let kids = &mut s.map.nodes[parent].children;
            kids.retain(|&c| c != id);
            let pos = kids.iter().position(|&c| c == at).unwrap_or(0);
            kids.insert(pos, id);
            s.map.nodes[id].side = s.map.nodes[at].side;
            s.map.nodes[id].free = s.map.nodes[at].free.map(|(x, y)| (x, y - FREE_STEP));
            set_text(s, id, p);
            set_extras(s, id, p);
            s.sel = id;
            Ok(json!({"id": id, "path": s.path_of(id)}))
        }),
        cmd!("node.addParent", "Elternthema einfügen", ["Start", "Punkte"], None, "{id|path|find?, text?: string} – neuer Punkt zwischen dem Punkt und seinem Elternpunkt", not_root, |s, p| {
            let at = s.target(p)?;
            let parent = s.map.nodes[at].parent.ok_or("kein Elternpunkt")?;
            let id = s.map.add_child(parent, "");
            let kids = &mut s.map.nodes[parent].children;
            kids.retain(|&c| c != id);
            let pos = kids.iter().position(|&c| c == at).unwrap_or(0);
            kids[pos] = id;
            s.map.nodes[id].side = s.map.nodes[at].side;
            // freie Lage und Verschiebung wandern zum neuen Elternpunkt
            s.map.nodes[id].free = s.map.nodes[at].free.take();
            s.map.nodes[id].offset = s.map.nodes[at].offset.take();
            s.map.nodes[at].parent = Some(id);
            s.map.nodes[id].children.push(at);
            set_text(s, id, p);
            set_extras(s, id, p);
            s.sel = id;
            Ok(json!({"id": id, "path": s.path_of(id)}))
        }),
        cmd!("node.addMain", "Hauptast anlegen", ["Start", "Punkte"], None, "{text?: string, side?: \"left\"|\"right\"}", always, |s, p| {
            let root = s.map.root;
            let id = s.map.add_child(root, str_param(p, "text").unwrap_or(""));
            match str_param(p, "side") {
                Some("left") => s.map.nodes[id].side = Side::Left,
                Some("right") => s.map.nodes[id].side = Side::Right,
                _ => {}
            }
            s.sel = id;
            Ok(json!({"id": id, "path": s.path_of(id)}))
        }),
        cmd!("node.edit", "Text ändern", ["Start", "Punkte"], Some("F2"), "{id|path?, newText: string}", always, |s, p| {
            let id = s.target(p)?;
            let t = str_param(p, "newText").ok_or("`newText` fehlt")?;
            s.map.nodes[id].text = t.to_string();
            s.sel = id;
            Ok(json!({"id": id}))
        }),
        cmd!("node.set", "Punkt ändern", [], None, "{id|path|find?: Punkt, newText?, note?, link?, bold?, background?, color?, folded?, side?}", always, |s, p| {
            let id = s.target(p)?;
            // Text eines gesperrten Themas bleibt wie bei node.edit unverändert
            if p.get("newText").is_some() && s.map.nodes[id].locked() {
                return Err(LOCKED.into());
            }
            let depth = s.map.depth(id);
            let n = &mut s.map.nodes[id];
            if let Some(t) = str_param(p, "newText") {
                n.text = t.into();
            }
            if let Some(t) = str_param(p, "note") {
                n.note = t.into();
            }
            if let Some(v) = p.get("link") {
                n.link = v.as_str().filter(|s| !s.is_empty()).map(String::from);
            }
            if let Some(b) = p.get("bold").and_then(Json::as_bool) {
                n.bold = b;
                n.not_bold = !b && depth <= 1;
            }
            if p.get("background").is_some() {
                n.background = color_param(p, "background")?;
            }
            if p.get("color").is_some() {
                n.color = color_param(p, "color")?;
            }
            if let Some(b) = p.get("folded").and_then(Json::as_bool) {
                n.folded = b && n.parent.is_some();
            }
            match str_param(p, "side") {
                Some("left") => n.side = Side::Left,
                Some("right") => n.side = Side::Right,
                _ => {}
            }
            Ok(s.node_json(id, false))
        }),
        cmd!("node.delete", "Punkt löschen", ["Start", "Punkte"], Some("Delete"), "{id|path|find?}", always, |s, p| {
            let id = s.target(p)?;
            if id == s.map.root {
                return Err("das zentrale Thema kann nicht gelöscht werden".into());
            }
            if s.map.tracking() && s.map.marked_deleted(id) {
                return Err(crate::track::ALREADY_DELETED.into());
            }
            let next = s.map.remove(id).unwrap_or(s.map.root);
            s.sel = next;
            Ok(json!({"selected": next}))
        }),
        cmd!("node.moveUp", "Nach oben", ["Start", "Anordnen"], Some("Cmd+Up"), "{id|path?, list?: bool} – ein Platz in der Zeichnung, Hauptäste auf ihrer Seite; list: eine Zeile in der Gliederung", not_root, |s, p| {
            let id = s.target(p)?;
            step(s, id, p, false);
            Ok(json!({"path": s.path_of(id)}))
        }),
        cmd!("node.moveDown", "Nach unten", ["Start", "Anordnen"], Some("Cmd+Down"), "{id|path?, list?: bool} – wie node.moveUp", not_root, |s, p| {
            let id = s.target(p)?;
            step(s, id, p, true);
            Ok(json!({"path": s.path_of(id)}))
        }),
        cmd!("node.outdent", "Eine Ebene höher", ["Start", "Anordnen"], Some("Shift+Tab"), "{id|path?} – Punkt wird Nachbar seines Elternpunkts (direkt dahinter)", deep, |s, p| {
            let id = s.target(p)?;
            let parent = s.map.nodes[id].parent.ok_or("kein Elternpunkt")?;
            let grand = s.map.nodes[parent].parent.ok_or("schon auf der obersten Ebene")?;
            s.map.nodes[parent].children.retain(|&c| c != id);
            let pos = s.map.nodes[grand].children.iter().position(|&c| c == parent).map_or(s.map.nodes[grand].children.len(), |i| i + 1);
            s.map.nodes[grand].children.insert(pos, id);
            s.map.nodes[id].parent = Some(grand);
            s.map.nodes[id].side = s.map.nodes[parent].side;
            s.map.nodes[id].free = None;
            s.map.nodes[id].offset = None;
            s.sel = id;
            Ok(json!({"path": s.path_of(id)}))
        }),
        cmd!("node.makeMain", "Zum Hauptast machen", ["Einfügen", "Thema"], None, "{id|path|find?} – hängt einen vorhandenen Punkt samt Unterpunkten als Hauptast ans zentrale Thema (hinter seinen bisherigen Hauptast, gleiche Seite); freie Themen werden angehängt", can_be_main, |s, p| {
            let id = s.target(p)?;
            can_be_main(s, id)?;
            let root = s.map.root;
            let branch = s.map.branch_of(id).ok_or("kein Hauptast darüber")?;
            if branch != id {
                let side = s.map.nodes[branch].side;
                if !s.map.reparent(id, root) {
                    return Err("dorthin kann der Punkt nicht".into());
                }
                // reparent hängt ans Ende: direkt hinter den bisherigen Hauptast rücken
                let kids = &mut s.map.nodes[root].children;
                kids.retain(|&c| c != id);
                let pos = kids.iter().position(|&c| c == branch).map_or(kids.len(), |i| i + 1);
                kids.insert(pos, id);
                s.map.nodes[id].side = side;
            }
            s.map.nodes[id].free = None;
            s.map.nodes[id].offset = None;
            s.sel = id;
            Ok(json!({"id": id, "path": s.path_of(id)}))
        }),
        cmd!("node.indent", "Eine Ebene tiefer", ["Start", "Anordnen"], Some("Cmd+Right"), "{id|path?, list?: bool} – Punkt wird letzter Unterpunkt des Nachbarn davor (in der Zeichnung; list: in der Gliederung)", has_prev_sibling, |s, p| {
            let id = s.target(p)?;
            let prev = prev_sibling(s, id, in_list(p)).ok_or("kein Nachbarpunkt davor")?;
            if !s.map.reparent(id, prev) {
                return Err("dorthin kann der Punkt nicht".into());
            }
            s.map.nodes[id].free = None;
            s.map.nodes[id].offset = None;
            s.sel = id;
            Ok(json!({"path": s.path_of(id)}))
        }),
        cmd!("node.reparent", "Umhängen", [], None, "{id|path: Punkt, parent: id|path, index?: Platz unter dem Elternpunkt (0 = ganz oben; ohne: ans Ende)}", always, |s, p| {
            let id = s.target(p)?;
            let parent = s.node_ref(p.get("parent")).map_err(|e| format!("parent: {e}"))?;
            let index = p.get("index").filter(|v| !v.is_null()).map(|v| {
                v.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or("`index` muss eine ganze Zahl ab 0 sein")
            }).transpose()?;
            // nur anders gereiht: Ein freies Thema bleibt frei
            let stays = index.is_some() && s.map.nodes[id].parent == Some(parent);
            if !stays && !s.map.reparent(id, parent) {
                return Err("dorthin kann der Punkt nicht".into());
            }
            if let Some(i) = index {
                let kids = &mut s.map.nodes[parent].children;
                kids.retain(|&c| c != id);
                kids.insert(i.min(kids.len()), id);
            }
            if !stays {
                s.map.nodes[id].free = None;
            }
            Ok(json!({"path": s.path_of(id)}))
        }),
        cmd!("node.toggleFold", "Ein-/Ausklappen", ["Start", "Anordnen"], Some("Space"), "{id|path?}", foldable, |s, p| {
            let id = s.target(p)?;
            let n = &mut s.map.nodes[id];
            n.folded = !n.folded;
            Ok(json!({"folded": n.folded}))
        }),
        CommandSpec {
            id: "node.select",
            label: "Auswählen",
            menu: &[],
            shortcut: None,
            params: "{id|path|find}",
            enabled: always,
            run: |s, p| {
                s.sel = s.target(p)?;
                Ok(s.node_json(s.sel, false))
            },
            undoable: false,
        },
        // ----- Format -----
        cmd!("format.bold", "Fett", ["Start", "Format"], Some("Cmd+B"), "{id|path?}", always, |s, p| {
            let id = s.target(p)?;
            let bold = !s.map.is_bold(id, s.map.depth(id));
            s.map.set_bold(id, bold);
            Ok(json!({"bold": bold}))
        }),
        cmd!("format.marker", "Markierung", ["Start", "Format"], None, "{color: \"#rrggbb\"|\"none\"|null} – none: keine Füllung, null: wie das Design", always, |s, p| {
            let id = s.target(p)?;
            s.map.nodes[id].background = color_param(p, "color")?;
            Ok(json!({}))
        }),
        cmd!("format.branchColor", "Astfarbe", ["Format", "Astfarbe"], None, "{color: \"#rrggbb\"|\"none\"|null} – none: keine Farbe (neutral, ohne Füllung), null: automatisch", has_branch, |s, p| {
            let id = s.target(p)?;
            let b = s.map.branch_of(id).ok_or("kein Ast")?;
            s.map.nodes[b].color = color_param(p, "color")?;
            Ok(json!({}))
        }),
        // ----- Verlauf und Zwischenablage -----
        cmd!(query "edit.undo", "Rückgängig", ["Start", "Verlauf"], Some("Cmd+Z"), "{steps?: number}", can_undo, |s, p| {
            let n = p.get("steps").and_then(Json::as_u64).unwrap_or(1).max(1);
            for _ in 0..n {
                let Some((label, m)) = s.undo.pop() else { break };
                let m = s.caught_up(m, s.undo.popped_merges);
                let cur = std::mem::replace(&mut s.map, m);
                // dieselbe Auswahl, falls der Schritt wiederholt und noch einmal zurückgenommen wird
                s.redo.picked = s.undo.popped_picked.clone();
                s.redo.push((label, cur));
                s.rec_undo();
            }
            s.dirty = !s.as_saved();
            s.fix_selection();
            Ok(json!({}))
        }),
        cmd!(query "edit.redo", "Wiederholen", ["Start", "Verlauf"], Some("Cmd+Shift+Z"), "{steps?: number}", can_redo, |s, p| {
            let n = p.get("steps").and_then(Json::as_u64).unwrap_or(1).max(1);
            for _ in 0..n {
                let Some((label, m)) = s.redo.pop() else { break };
                let m = s.caught_up(m, s.redo.popped_merges);
                let cur = std::mem::replace(&mut s.map, m);
                let now = std::mem::replace(&mut s.undo.picked, s.redo.popped_picked.take());
                s.undo.push((label, cur));
                s.undo.picked = now;
                s.rec_redo();
            }
            s.dirty = !s.as_saved();
            s.fix_selection();
            Ok(json!({}))
        }),
        cmd!("edit.duplicate", "Duplizieren", ["Start", "Zwischenablage"], Some("Cmd+Shift+D"), "{id|path?, dx?: number, dy?: number (Abstand der Kopie zum Original)}", not_root, |s, p| {
            let id = s.target(p)?;
            let parent = s.map.nodes[id].parent.ok_or("kein Elternpunkt")?;
            let pos = s.map.nodes[parent].children.iter().position(|&c| c == id).map(|i| i + 1);
            let sub = subtree(&s.map, id);
            let nid = graft(&mut s.map, parent, &sub, pos);
            s.map.nodes[nid].side = s.map.nodes[id].side;
            let by = |key: &str| p.get(key).and_then(Json::as_f64).map(|v| v as f32).filter(|v| v.is_finite());
            let moved = by("dx").is_some() || by("dy").is_some();
            let gap = if moved { 0.0 } else { 30.0 };
            let (dx, dy) = (by("dx").unwrap_or(gap), by("dy").unwrap_or(gap));
            if let Some((x, y)) = s.map.nodes[id].free {
                s.map.nodes[nid].free = Some((x + dx, y + dy));
            } else if moved {
                let (x, y) = s.map.nodes[id].offset.unwrap_or_default();
                s.map.nodes[nid].offset = Some((x + dx, y + dy)).filter(|(x, y)| x.abs() >= 0.5 || y.abs() >= 0.5);
            }
            s.sel = nid;
            Ok(json!({"id": nid}))
        }),
        // ----- Ansicht (ändert die Map: Ein-/Ausklappen wird gespeichert) -----
        cmd!("view.collapseAll", "Alles einklappen", ["Ansicht", "Gliederung"], None, "{}", always, |s, _| {
            let root = s.map.root;
            for id in s.map.preorder() {
                if id != root && !s.map.nodes[id].children.is_empty() {
                    s.map.nodes[id].folded = true;
                }
            }
            s.sel = root;
            Ok(json!({}))
        }),
        cmd!("view.expandAll", "Alles ausklappen", ["Ansicht", "Gliederung"], None, "{}", always, |s, _| {
            s.map.nodes.change(|n| n.folded, |n| n.folded = false);
            Ok(json!({}))
        }),
    ]
}
