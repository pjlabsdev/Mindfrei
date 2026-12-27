//! Einlesen einer Seite im mm-Format.

use super::*;

/// Merkt sich eine Angabe, die nur andere Programme auswerten, damit sie das Speichern übersteht.
fn keep(n: &mut Node, key: &str, a: &[(String, String)], usual: &str) {
    let name = key.split(':').next_back().unwrap_or(key);
    if let Some((_, v)) = a.iter().find(|(k, v)| k == name && v != usual) {
        n.extra_attrs.push((key.into(), v.clone()));
    }
}

pub(super) fn parse_page(xml: &str) -> Result<Map, MmError> {
    let mut reader = Reader::from_str(xml);
    let mut map = Map { nodes: Default::default(), root: 0, arrows: Vec::new(), style: Default::default(), page_title: String::new(), pages: Vec::new(), page_index: 0 };
    // Beziehungen: (Quelle, Ziel-ID, Beschriftung, Farbe)
    #[allow(clippy::type_complexity)]
    let mut pending_arrows: Vec<PendingArrow> = Vec::new();
    let mut stack: Vec<NodeId> = Vec::new();
    // Für richcontent: Rohtext sammeln
    let mut rich: Option<(String, usize, String)> = None; // (TYPE, depth, html)
    let mut rich_depth = 0usize;
    // unbekannte Container (Stilvorlagen, hook, properties …) roh übernehmen
    let mut skip: Option<(usize, usize, Option<NodeId>)> = None; // (Start-Byte, Tiefe, Besitzer)
    let mut saw_position = false;
    let mut skip_discard = false;
    let mut map_raw: Vec<String> = Vec::new();

    loop {
        let before = reader.buffer_position() as usize;
        let ev = reader.read_event().map_err(|e| MmError(format!("XML-Fehler: {e}")))?;
        if let Some((start, depth, owner)) = skip.as_mut() {
            match &ev {
                Event::Start(_) => *depth += 1,
                Event::End(_) if *depth > 0 => *depth -= 1,
                Event::End(_) => {
                    let end = reader.buffer_position() as usize;
                    let raw = xml.get(*start..end).unwrap_or("").to_string();
                    if !std::mem::take(&mut skip_discard) {
                        match owner.and_then(|o| map.nodes.get_mut(o)) {
                            Some(n) => n.raw_xml.push(raw),
                            None => map_raw.push(raw),
                        }
                    }
                    skip = None;
                }
                Event::Eof => return Err(MmError("Die Datei ist unvollständig (abgeschnitten) – bitte eine Sicherung öffnen.".into())),
                _ => {}
            }
            continue;
        }
        if let Some((_, _, buf)) = rich.as_mut() {
            match &ev {
                Event::Start(e) => {
                    rich_depth += 1;
                    buf.push('<');
                    buf.push_str(e.name().as_ref());
                    buf.push('>');
                    continue;
                }
                Event::Empty(e) => {
                    buf.push('<');
                    buf.push_str(e.name().as_ref());
                    buf.push_str("/>");
                    continue;
                }
                Event::Text(t) => {
                    buf.push_str(t.as_ref());
                    continue;
                }
                Event::End(e) => {
                    if e.name().as_ref() == "richcontent" && rich_depth == 0 {
                        let (kind, _, html) = rich.take().unwrap();
                        if let Some(&cur) = stack.last() {
                            let text = html_to_text(&html);
                            match kind.as_str() {
                                "NODE" => {
                                    if map.nodes[cur].text.is_empty() {
                                        map.nodes[cur].text = text;
                                    }
                                }
                                _ => {
                                    let n = &mut map.nodes[cur].note;
                                    if !n.is_empty() {
                                        n.push('\n');
                                    }
                                    n.push_str(&text);
                                }
                            }
                        }
                        continue;
                    }
                    rich_depth = rich_depth.saturating_sub(1);
                    buf.push_str("</");
                    buf.push_str(e.name().as_ref());
                    buf.push('>');
                    continue;
                }
                Event::Eof => return Err(MmError("Die Datei ist unvollständig (abgeschnitten) – bitte eine Sicherung öffnen.".into())),
                _ => {
                    // Entitätsreferenzen u. Ä. als Text übernehmen
                    if let Event::GeneralRef(r) = &ev {
                        buf.push('&');
                        buf.push_str(r.as_ref());
                        buf.push(';');
                    }
                    continue;
                }
            }
        }

        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                let name = e.name();
                match name.as_ref() {
                    "node" => {
                        let mut n = Node::new("");
                        let a = attrs(e);
                        if stack.len() == 1 && a.iter().any(|(k, _)| k == "POSITION") {
                            saw_position = true;
                        }
                        apply_node_attrs(&mut n, a);
                        let id = map.nodes.len();
                        if let Some(&p) = stack.last() {
                            n.parent = Some(p);
                            map.nodes.push(n);
                            map.nodes[p].children.push(id);
                        } else if map.nodes.is_empty() {
                            map.nodes.push(n);
                            map.root = id;
                        } else {
                            // weitere Wurzeln: als freies Thema neben die erste
                            n.parent = Some(map.root);
                            let k = map.nodes[map.root].children.iter().filter(|&&c| map.nodes[c].free.is_some()).count() as f32;
                            n.free = Some((0.0, 360.0 + 240.0 * k));
                            map.nodes.push(n);
                            map.nodes[map.root].children.push(id);
                        }
                        if !empty {
                            stack.push(id);
                        }
                    }
                    "edge" => {
                        if let Some(&cur) = stack.last() {
                            for (k, v) in attrs(e) {
                                if k == "COLOR" {
                                    map.nodes[cur].color = Some(v);
                                } else {
                                    map.nodes[cur].extra_attrs.push((format!("edge:{k}"), v));
                                }
                            }
                        }
                    }
                    "font" => {
                        if let Some(&cur) = stack.last() {
                            for (k, v) in attrs(e) {
                                match k.as_str() {
                                    "BOLD" if v == "true" => map.nodes[cur].bold = true,
                                    "BOLD" if v == "false" => map.nodes[cur].not_bold = true,
                                    "ITALIC" if v == "true" => map.nodes[cur].italic = true,
                                    "NAME" if !v.is_empty() => map.nodes[cur].font = Some(v),
                                    "UNDERLINE" | "UNDERLINED" if v == "true" => map.nodes[cur].underline = true,
                                    "STRIKETHROUGH" if v == "true" => map.nodes[cur].strike = true,
                                    "SIZE" if cur != map.root => {
                                        if let Ok(sz) = v.parse::<f32>() {
                                            // Freeplane-Standard 12 pt → Faktor
                                            if (sz - 12.0).abs() > 0.5 {
                                                map.nodes[cur].font_scale = Some((sz / 12.0).clamp(crate::model::FONT_SCALE_MIN, crate::model::FONT_SCALE_MAX));
                                            }
                                        }
                                    }
                                    "MINDFREI_SCALE" => {
                                        if let Ok(f) = v.parse::<f32>() {
                                            map.nodes[cur].font_scale = ((f - 1.0).abs() > 0.001).then_some(f.clamp(crate::model::FONT_SCALE_MIN, crate::model::FONT_SCALE_MAX));
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    "hook" => {
                        let a = attrs(e);
                        if a.iter().any(|(k, v)| k == "NAME" && v == "ExternalObject") {
                            if let Some(&cur) = stack.last() {
                                if let Some((_, uri)) = a.iter().find(|(k, _)| k == "URI") {
                                    map.nodes[cur].image = Some(picture_from_uri(uri.clone()).into());
                                }
                                keep(&mut map.nodes[cur], "hook:SIZE", &a, "1.0");
                            }
                            if !empty {
                                skip = Some((before, 0, None));
                                // Inhalt eines Bild-Hooks verwerfen
                                skip_discard = true;
                            }
                        } else if empty {
                            let raw = xml.get(before..reader.buffer_position() as usize).unwrap_or("").to_string();
                            let owner = stack.last().copied().unwrap_or(map.root);
                            if let Some(n) = map.nodes.get_mut(owner) {
                                n.raw_xml.push(raw);
                            }
                        } else {
                            skip = Some((before, 0, stack.last().copied()));
                        }
                    }
                    "arrowlink" => {
                        if let Some(&cur) = stack.last() {
                            let a = attrs(e);
                            let get = |k: &str| a.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
                            if let Some(dest) = get("DESTINATION") {
                                let label = get("MIDDLE_LABEL").or_else(|| get("SOURCE_LABEL")).unwrap_or_default();
                                let look = get("MINDFREI_LOOK").or_else(|| crate::look::from_freeplane(get("SHAPE").as_deref(), get("DASH").as_deref(), get("WIDTH").as_deref(), get("STARTARROW").as_deref(), get("ENDARROW").as_deref()));
                                pending_arrows.push((cur, dest, label, get("COLOR"), get("MINDFREI_BEND").and_then(|b| decode_bend(&b)), look));
                            }
                        }
                    }
                    "cloud" => {
                        if let Some(&cur) = stack.last() {
                            let a = attrs(e);
                            keep(&mut map.nodes[cur], "cloud:SHAPE", &a, "ROUND_RECT");
                            let c = a.into_iter().find(|(k, _)| k == "COLOR").map(|(_, v)| v);
                            map.nodes[cur].boundary = Some(c.unwrap_or_else(|| "#d8e7f8".into()));
                        }
                    }
                    "attribute" => {
                        if let Some(&cur) = stack.last() {
                            let a = attrs(e);
                            let name = a.iter().find(|(k, _)| k == "NAME").map(|(_, v)| v.clone());
                            let value = a.iter().find(|(k, _)| k == "VALUE").map(|(_, v)| v.clone()).unwrap_or_default();
                            if let Some(name) = name {
                                map.nodes[cur].attributes.push((name, value));
                            }
                        }
                    }
                    "icon" => {
                        if let Some(&cur) = stack.last() {
                            for (k, v) in attrs(e) {
                                if k == "BUILTIN" {
                                    map.nodes[cur].icons.push(v);
                                }
                            }
                        }
                    }
                    "richcontent" => {
                        let kind = attrs(e)
                            .into_iter()
                            .find(|(k, _)| k == "TYPE")
                            .map(|(_, v)| v)
                            .unwrap_or_else(|| "NOTE".into());
                        if kind == "DETAILS" && !empty {
                            skip = Some((before, 0, stack.last().copied()));
                        } else if !empty {
                            rich = Some((kind, 0, String::new()));
                            rich_depth = 0;
                        }
                    }
                    "map" => {}
                    // alles Unbekannte (map_styles, properties, attribute_registry, text, …) roh behalten
                    _ => {
                        if empty {
                            let raw = xml.get(before..reader.buffer_position() as usize).unwrap_or("").to_string();
                            let owner = stack.last().copied().unwrap_or(usize::MAX);
                            if let Some(n) = map.nodes.get_mut(owner) {
                                n.raw_xml.push(raw);
                            } else {
                                map_raw.push(raw);
                            }
                        } else {
                            skip = Some((before, 0, stack.last().copied()));
                        }
                    }
                }
            }
            Event::End(ref e) => {
                if e.name().as_ref() == "node" {
                    stack.pop();
                }
            }
            Event::Eof => {
                if !stack.is_empty() {
                    return Err(MmError("Die Datei ist unvollständig (abgeschnitten) – bitte eine Sicherung öffnen.".into()));
                }
                break;
            }
            _ => {}
        }
    }

    if map.nodes.is_empty() {
        return Err(MmError("Die Datei enthält keine Knoten.".into()));
    }
    // Freie Themen: Abstand aus HGAP/VSHIFT übernehmen; Map-Stil vom zentralen Thema
    for n in map.nodes.iter_mut() {
        let hv = n.extra_attrs.iter().find(|(k, _)| k == "__HGAP_QUANTITY").and_then(|(_, v)| v.parse::<f32>().ok());
        let vv = n.extra_attrs.iter().find(|(k, _)| k == "__VSHIFT_QUANTITY").and_then(|(_, v)| v.parse::<f32>().ok());
        let (h, v) = (hv.unwrap_or(0.0), vv.unwrap_or(0.0));
        if let Some((fx, fy)) = n.free {
            // ohne Angaben in der Datei bleibt die beim Lesen gesetzte Lage (z. B. zweite Wurzel)
            n.free = Some((hv.unwrap_or(fx), vv.unwrap_or(fy)));
            n.extra_attrs.retain(|(k, _)| !k.starts_with("__"));
        } else {
            // nicht freie Punkte: Freeplane-Verschiebung = freie Lage im Layout
            if h != 0.0 || v != 0.0 {
                n.offset = Some((h, v));
            }
            n.extra_attrs.retain(|(k, _)| !k.starts_with("__"));
        }
    }
    let root = map.root;
    // frei liegen nur Hauptthemen; tiefer liegende „freie“ Punkte (z. B. aus Freeplane) als Verschiebung behandeln
    for n in map.nodes.iter_mut() {
        if n.parent.is_some_and(|p| p != root) {
            if let Some(f) = n.free.take() {
                n.offset = Some(f).filter(|&(x, y)| x != 0.0 || y != 0.0);
            }
        }
    }
    if let Some(pos) = map.nodes[root].extra_attrs.iter().position(|(k, _)| k == "MINDFREI_STYLE") {
        let (_, v) = map.nodes[root].extra_attrs.remove(pos);
        map.style = crate::model::MapStyle::decode(&v);
    }
    if let Some(pos) = map.nodes[root].extra_attrs.iter().position(|(k, _)| k == "MINDFREI_PAGE") {
        map.page_title = map.nodes[root].extra_attrs.remove(pos).1;
    }
    if let Some(pos) = map.nodes[root].extra_attrs.iter().position(|(k, _)| k == "MINDFREI_PAGE_INDEX") {
        map.page_index = map.nodes[root].extra_attrs.remove(pos).1.parse().unwrap_or(0);
    }
    // Elemente außerhalb des zentralen Themas (z. B. Stilvorlagen vor dem ersten Knoten) beim Wurzelknoten merken
    if !map_raw.is_empty() {
        let r = map.root;
        let mut raw = map_raw;
        raw.append(&mut map.nodes[r].raw_xml);
        map.nodes[r].raw_xml = raw;
    }
    map.check_depth().map_err(MmError)?;
    // eingeklapptes zentrales Thema ergibt keinen Sinn
    let r = map.root;
    map.nodes[r].folded = false;
    for (from, dest, label, color, bend, look) in pending_arrows {
        if let Some(to) = map.nodes.iter().position(|n| n.uid == dest) {
            map.arrows.push(crate::model::Arrow { from, to, label, color, bend, look });
        }
    }
    // Seiten der Hauptäste: fehlt POSITION, abwechselnd verteilen
    let root = map.root;
    let kids = map.nodes[root].children.clone();
    if !saw_position {
        for (i, &k) in kids.iter().enumerate() {
            map.nodes[k].side = if i % 2 == 0 { Side::Right } else { Side::Left };
        }
    }
    Ok(map)
}
