//! Befehle für Einfügen, Format und Tags.

use super::*;
use crate::engine::Spot;
use crate::condition::same;

/// Filter, Regeln, Ansichten und Tag-Gruppen meinen nach dem Umbenennen dasselbe Tag wie vorher.
fn rename_in_conditions(m: &mut Map, from: &str, to: &str) {
    fn walk(v: &mut Json, from: &str, to: &str) {
        match v {
            Json::Object(o) => o.iter_mut().for_each(|(k, v)| match v {
                Json::Array(tags) if k == "tags" => {
                    for t in tags.iter_mut().filter(|t| t.as_str().is_some_and(|t| same(t, from))) {
                        *t = json!(to);
                    }
                }
                v => walk(v, from, to),
            }),
            Json::Array(l) => l.iter_mut().for_each(|v| walk(v, from, to)),
            _ => {}
        }
    }
    let root = m.root;
    for key in [crate::filter::P_FILTER, crate::rules::P_RULES, crate::views::P_VIEWS] {
        let Some(old) = m.nodes[root].prop(key).and_then(|t| serde_json::from_str::<Json>(t).ok()) else { continue };
        let mut new = old.clone();
        walk(&mut new, from, to);
        if new != old {
            m.nodes[root].set_prop(key, Some(&new.to_string()));
        }
    }
    let mut groups = crate::content::tag_groups(m);
    let mut changed = false;
    for t in groups.iter_mut().flat_map(|g| &mut g.1).filter(|t| same(t, from)) {
        *t = to.replace([';', '=', ','], " ");
        changed = true;
    }
    if changed {
        let v: Vec<String> = groups.iter().map(|(n, t)| format!("{n}={}", t.join(","))).collect();
        m.nodes[root].set_prop(crate::content::P_TAG_GROUPS, Some(&v.join(";")));
    }
}

/// Benennt das Tag an allen Punkten der Seite um; leer: entfernt es. Ergebnis: Zahl der Punkte.
fn rename_on(m: &mut Map, from: &str, to: &str) -> usize {
    let mut count = 0;
    for i in m.preorder() {
        let tags = m.nodes[i].tags();
        if !tags.iter().any(|t| same(t, from)) {
            continue;
        }
        count += 1;
        let mut new: Vec<String> = Vec::new();
        for t in tags {
            let t = if same(&t, from) { to.to_string() } else { t };
            if !t.is_empty() && !new.iter().any(|x| same(x, &t)) {
                new.push(t);
            }
        }
        m.nodes[i].set_attr(TAGS, Some(&new.join(", ")));
    }
    count
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
    // ----- Einfügen -----
    cmd!("edit.addMultiple", "Mehrere Themen", ["Einfügen", "Thema"], Some("Cmd+Alt+Enter"), "{id|path|find?: Elternpunkt, behind?: bool (hinter diesen Punkt statt darunter), text: Zeilen (Einrückung = Ebene)} – jede Zeile ein Unterpunkt", always, |s, p| {
        let spot = Spot::of(&s.map, s.target(p)?, p);
        let text = str_param(p, "text").ok_or("`text` fehlt")?;
        let subs = parse_outline(text);
        if subs.is_empty() {
            return Err("keine Zeilen".into());
        }
        let mut ids = Vec::new();
        for m in &subs {
            ids.push(graft(&mut s.map, spot.parent, m, None));
        }
        spot.settle(&mut s.map);
        s.sel = ids[0];
        Ok(json!({"ids": ids}))
    }),
    cmd!(
        "edit.pasteSpecial",
        "Inhalte einfügen",
        ["Start", "Zwischenablage"],
        Some("Cmd+Alt+V"),
        "{id|path|find?: Ziel, behind?: bool (hinter das Ziel statt darunter), text: string, as: outline|single|lines|table|plain} – Gliederung, ein Thema, je Zeile ein Thema, Tabelle im Punkt oder nur Text in den Punkt",
        always,
        |s, p| {
            let target = s.target(p)?;
            let text = crate::model::clean_text(str_param(p, "text").ok_or("`text` fehlt")?);
            if text.trim().is_empty() {
                return Err("nichts zum Einfügen".into());
            }
            let mode = str_param(p, "as").unwrap_or("outline");
            if mode == "plain" && s.map.nodes[target].locked() {
                return Err(crate::engine::LOCKED.into());
            }
            let spot = Spot::of(&s.map, target, p);
            let into = spot.parent;
            let ids: Vec<NodeId> = match mode {
                "outline" => parse_outline(&text).iter().map(|m| graft(&mut s.map, into, m, None)).collect(),
                "single" => vec![s.map.add_child(into, text.trim())],
                "lines" => text
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(|l| s.map.add_child(into, l))
                    .collect::<Vec<_>>(),
                "plain" => {
                    let n = &mut s.map.nodes[target];
                    if !n.text.is_empty() {
                        n.text.push(' ');
                    }
                    n.text.push_str(text.trim());
                    vec![target]
                }
                "table" => {
                    let t = parse_table(&text).ok_or("kein Tabellentext (Spalten durch Tabulator, Semikolon oder Komma)")?;
                    let id = s.map.add_child(into, "");
                    s.map.nodes[id].table = Some(t);
                    vec![id]
                }
                m => return Err(format!("unbekannte Art „{m}“ (outline, single, lines, table, plain)")),
            };
            if ids.is_empty() {
                return Err("nichts zum Einfügen".into());
            }
            if mode == "plain" {
                s.map.nodes[target].folded = false;
            } else {
                spot.settle(&mut s.map);
            }
            s.sel = ids[ids.len() - 1];
            Ok(json!({"ids": ids}))
        }
    ),
    cmd!("node.sticky", "Klebezettel", ["Einfügen", "Thema"], None, "{text?: string, x?: number, y?: number, color?: #rrggbb} – freies Thema als Notizzettel", always, |s, p| {
        let root = s.map.root;
        let n = s.map.nodes[root].children.iter().filter(|&&c| s.map.nodes[c].free.is_some()).count() as f64;
        let x = crate::engine::coord(p, "x", -360.0 - 30.0 * n);
        let y = crate::engine::coord(p, "y", -200.0 + 50.0 * n);
        let id = s.map.add_child(root, str_param(p, "text").unwrap_or(""));
        let n = &mut s.map.nodes[id];
        n.free = Some((x, y));
        n.background = Some(color_param(p, "color")?.unwrap_or_else(|| "#fff2a8".into()));
        n.text_color = Some("#3a3320".into());
        n.set_prop(P_SHAPE, Some("sticky"));
        n.set_prop(P_SHADOW, Some("true"));
        n.set_prop(P_WIDTH, Some("160"));
        n.set_prop(P_HEIGHT, Some("110"));
        s.sel = id;
        Ok(json!({"id": id}))
    }),
    cmd!("node.linkBoth", "Links in beide Richtungen", ["Einfügen", "Link"], None, "{id|path|find?: Quelle, target: id|path} – Link hin und zurück", always, |s, p| {
        let id = s.target(p)?;
        let t = s.node_ref(p.get("target")).map_err(|e| format!("target: {e}"))?;
        if t == id {
            return Err("Quelle und Ziel sind gleich".into());
        }
        let (a, b) = (s.map.ensure_uid(id), s.map.ensure_uid(t));
        s.map.nodes[id].link = Some(format!("#{b}"));
        s.map.nodes[t].link = Some(format!("#{a}"));
        Ok(json!({"from": id, "to": t}))
    }),
    cmd!("node.attachment", "Anhang", ["Einfügen", "Link"], None, "{id|path|find?, file?: Pfad (anhängen), remove?: Name, save?: Name, to?: Pfad (speichern)} – Dateien bis 20 MB in die Map einbetten", always, |s, p| {
        let id = s.target(p)?;
        let mut list = attachments(&s.map.nodes[id]);
        if let Some(name) = str_param(p, "remove") {
            let before = list.len();
            list.retain(|(n, _)| n != name);
            if list.len() == before {
                return Err(format!("kein Anhang „{name}“"));
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(file) = str_param(p, "file") {
                let (name, bytes) = read_attachment(s, file)?;
                let total: usize = list.iter().map(|(_, b)| b.len()).sum::<usize>() + bytes.len() * 4 / 3;
                if total > MAX_ATTACH * 4 / 3 {
                    return Err(format!("Anhänge eines Themas zusammen bis {} MB", MAX_ATTACH / 1_000_000));
                }
                list.retain(|(n, _)| n != &name);
                list.push((name, crate::media::base64_encode(&bytes)));
            }
            if let Some(name) = str_param(p, "save") {
                let to = str_param(p, "to").ok_or("`to` fehlt")?;
                let (_, b64) = list.iter().find(|(n, _)| n == name).ok_or_else(|| format!("kein Anhang „{name}“"))?;
                let bytes = crate::media::base64_decode(b64).ok_or("Anhang beschädigt")?;
                crate::disk::output(to.as_ref(), &bytes).map_err(|e| crate::disk::failed(to.as_ref(), &e))?;
            }
        }
        let n = &mut s.map.nodes[id];
        if list.is_empty() {
            n.set_prop(P_ATTACH, None);
        } else {
            set_attachments(n, &list);
        }
        Ok(json!({"attachments": list.iter().map(|(n, b)| json!({"name": n, "bytes": b.len() * 3 / 4})).collect::<Vec<_>>()}))
    }),
    // ----- Format -----
    cmd!("format.script", "Hoch-/Tiefgestellt", ["Start", "Schriftart"], None, "{id|path|find?, mode: super|sub|normal} – Ziffern und + − = ( ) hoch- bzw. tiefstellen", always, |s, p| {
        let id = s.target(p)?;
        let mode = str_param(p, "mode").ok_or("`mode` fehlt")?;
        let t = script_text(&s.map.nodes[id].text, mode).ok_or_else(|| format!("unbekannte Art „{mode}“ (super, sub, normal)"))?;
        s.map.nodes[id].text = t;
        Ok(json!({"text": s.map.nodes[id].text}))
    }),
    cmd!("node.border", "Rahmen", ["Format", "Thema"], None, "{id|path|find?, color?: #rrggbb|null, width?: 0–20|null, dash?: solid|dashed|dotted|null, transparency?: 0–100|null, none?: bool|null (true: keine Linie)}", always, |s, p| {
        let id = s.target(p)?;
        edit_kv(s, id, P_BORDER, p, &[("color", "color"), ("width", "width"), ("dash", "dash"), ("transparency", "percent"), ("none", "bool")])
    }),
    cmd!("node.fill", "Füllung", ["Format", "Thema"], None, "{id|path|find?, color?: #rrggbb|none|null (Farbe; none: keine Füllung, null: wie das Design), transparency?: 0–100|null, gradient?: none|vertical|horizontal|radial|null, to?: #rrggbb|null (zweite Farbe), pattern?: none|stripes|dots|grid|cross|null}", always, |s, p| {
        let id = s.target(p)?;
        // erst prüfen, dann ändern
        let color = color_param(p, "color")?;
        let r = edit_kv(s, id, P_FILL, p, &[("gradient", "gradient"), ("to", "color"), ("pattern", "pattern"), ("transparency", "percent")])?;
        if p.get("color").is_some() {
            s.map.nodes[id].background = color;
        }
        Ok(r)
    }),
    cmd!("node.line", "Astlinie", ["Format", "Astfarbe"], None, "{id|path|find?, width?: 0–20|null, dash?: solid|dashed|dotted|null, arrow?: bool|null} – Linie vom Elternpunkt zu diesem Punkt", not_root, |s, p| {
        let id = s.target(p)?;
        edit_kv(s, id, P_LINE, p, &[("width", "width"), ("dash", "dash"), ("arrow", "bool")])
    }),
    cmd!("node.shape", "Form des Themas", ["Format", "Thema"], None, "{id|path|find?, shape: underline|rounded|rect|capsule|plain|ellipse|diamond|hexagon|cloud|sticky|parallelogram|octagon|arrow|speech|cylinder|wave|circle|flower|burst|heart|leaf|star|tag|triangle|null} – eigene Form statt der des Designs", always, |s, p| {
        let id = s.target(p)?;
        let v = match p.get("shape") {
            Some(Json::Null) | None => None,
            Some(v) => {
                let v = v.as_str().ok_or("`shape` muss Text sein")?;
                if !SHAPES.contains(&v) {
                    return Err(format!("unbekannte Form „{v}“ ({})", SHAPES.join(", ")));
                }
                Some(v)
            }
        };
        s.map.nodes[id].set_prop(P_SHAPE, v);
        Ok(json!({"shape": v}))
    }),
    cmd!("node.motif", "Motiv", ["Format", "Thema"], None, "{id|path|find?, motif: Kennung oder Name aus inspect.motifs | none (ohne Bild) | null (wie das Design)} – kleines Bild am Punkt, z. B. beim Design Bauernhof die Kuh; sichtbar mit den Designs, die Bilder an den Punkten haben", not_root, |s, p| {
        use crate::edraw::things::{find, shown, NONE};
        let id = s.target(p)?;
        let v = match p.get("motif") {
            Some(Json::Null) | None => None,
            Some(v) => match v.as_str().ok_or("`motif` muss Text sein")? {
                NONE => Some(NONE),
                k => Some(find(k).ok_or_else(|| format!("unbekanntes Motiv „{k}“ (siehe inspect.motifs)"))?.key),
            },
        };
        s.map.nodes[id].set_prop(P_MOTIF, v);
        Ok(json!({"motif": v, "shown": shown(&s.map)}))
    }),
    cmd!(query "inspect.motifs", "Motive auflisten", [], None, "{design?: Name oder Nummer (sonst das der Map), all?: bool (alle Motive), query?: Suchwort} – Bilder für node.motif", always, |s, p| {
        use crate::edraw::things::{all, of_design};
        let design = match p.get("design").filter(|d| !d.is_null()) {
            Some(d) => {
                let q = d.as_str().map_or_else(|| d.to_string(), String::from);
                Some(crate::edraw::design_named(&q).ok_or_else(|| format!("unbekanntes Design „{q}“"))?.id)
            }
            None => s.map.style.design,
        };
        let q = str_param(p, "query").unwrap_or("").to_lowercase();
        let whole = p.get("all").and_then(Json::as_bool).unwrap_or(false);
        let list: Vec<_> = if whole { all().iter().collect() } else { design.map_or(&[][..], of_design).to_vec() };
        Ok(json!(list.into_iter().filter(|t| t.key.contains(&q) || t.name.to_lowercase().contains(&q)).map(|t| json!({"motif": t.key, "name": t.name})).collect::<Vec<_>>()))
    }),
    // ----- Tags -----
    cmd!(query "inspect.tags", "Tags auflisten", [], None, "{allPages?: bool (alle Seiten der Datei)} – alle Tags der Seite mit Anzahl", always, |s, p| {
        let mut v: Vec<(String, usize)> = Vec::new();
        let all = p.get("allPages").and_then(Json::as_bool).unwrap_or(false);
        for m in s.map.page_range(all).filter_map(|j| s.map.page(j)) {
            for t in m.preorder().into_iter().flat_map(|i| m.nodes[i].tags()) {
                match v.iter_mut().find(|(a, _)| same(a, &t)) {
                    Some(e) => e.1 += 1,
                    None => v.push((t, 1)),
                }
            }
        }
        v.sort_by_cached_key(|a| crate::sorting::key(&a.0));
        Ok(json!(v.into_iter().map(|(t, n)| json!({"tag": t, "count": n})).collect::<Vec<_>>()))
    }),
    cmd!("tags.rename", "Tag umbenennen", ["Einfügen", "Tags"], None, "{from: Tag, to: Tag (leer = löschen), allPages?: bool (alle Seiten der Datei)} – an allen Punkten der Seite, auch in Filter, Regeln und Ansichten", always, |s, p| {
        let from = str_param(p, "from").ok_or("`from` fehlt")?.trim().to_string();
        let to = str_param(p, "to").unwrap_or("").trim().to_string();
        let pages = s.map.page_range(p.get("allPages").and_then(Json::as_bool).unwrap_or(false));
        let mut count = 0;
        for m in pages.clone() {
            count += s.map.page_mut(m).map_or(0, |m| rename_on(m, &from, &to));
        }
        if count == 0 {
            return Err(format!("kein Punkt mit dem Tag „{from}“"));
        }
        for m in pages.filter(|_| !to.is_empty()) {
            if let Some(m) = s.map.page_mut(m) {
                rename_in_conditions(m, &from, &to);
            }
        }
        Ok(json!({"changed": count}))
    }),
    ]
}
