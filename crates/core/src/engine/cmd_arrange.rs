//! Befehle zum Gestalten und Ordnen sowie Abfragen.

use super::*;

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        // ----- Gestalten und Ordnen -----
        cmd!("style.set", "Gestaltung", ["Gestalten"], None, "{theme?: Name|null, font?: Schriftname|null, watermark?: Text|null, spacing?: 0.4–3, grid?: bool, background?: \"#rrggbb\"|\"none\"|null, page?: \"A4|…|auto|10|true\", layout?: mindmap|right|left|org|tree|timeline|fishbone, shape?: underline|rounded|rect|capsule|plain, line?: curve|taper|elbow|straight, numbering?: bool, rainbow?: bool, coloredLines?: bool}", always, |s, p| {
            let st = &mut s.map.style;
            if let Some(v) = str_param(p, "layout") {
                st.layout = LayoutKind::parse(v).ok_or_else(|| format!("unbekanntes Layout „{v}“"))?;
            }
            if let Some(v) = str_param(p, "shape") {
                st.shape = Shape::parse(v).ok_or_else(|| format!("unbekannte Form „{v}“"))?;
                // eigene Form bzw. Linie: Farben des Designs bleiben, seine Formen nicht
                st.design = None;
            }
            if let Some(v) = str_param(p, "line") {
                st.line = LineStyle::parse(v).ok_or_else(|| format!("unbekannte Linie „{v}“"))?;
                st.design = None;
            }
            if let Some(v) = p.get("numbering").and_then(Json::as_bool) {
                st.numbering = v;
            }
            if let Some(v) = p.get("rainbow").and_then(Json::as_bool) {
                st.rainbow = v;
            }
            if let Some(v) = p.get("coloredLines").and_then(Json::as_bool) {
                st.colored_lines = v;
            }
            if let Some(v) = p.get("theme") {
                // anderes Farbthema: Design und Farbschema gelten nicht mehr
                st.design = None;
                st.palette = None;
                st.theme = match v.as_str() {
                    None | Some("") => None,
                    Some(t) => Some(crate::theme::themes().into_iter().find(|x| x.name.eq_ignore_ascii_case(t)).map(|x| x.name.to_string()).ok_or_else(|| format!("unbekanntes Farbthema „{t}“"))?),
                };
            }
            if let Some(v) = p.get("spacing").and_then(Json::as_f64) {
                st.spacing = (v as f32).clamp(0.4, 3.0);
            }
            if let Some(v) = p.get("watermark") {
                st.watermark = v.as_str().map(|t| t.trim().replace([';', '='], " ")).filter(|t| !t.is_empty());
            }
            if let Some(v) = p.get("font") {
                st.font = match v.as_str() {
                    None | Some("") => None,
                    Some(f) => Some(crate::fonts::canonical(f).ok_or_else(|| format!("unbekannte Schrift „{f}“"))?.to_string()),
                };
            }
            if let Some(v) = p.get("grid").and_then(Json::as_bool) {
                st.grid = v;
            }
            if let Some(v) = p.get("background") {
                st.background = match v.as_str() {
                    Some(c) => Some(crate::theme::valid_color(c).ok_or("Farbe als #rrggbb oder none")?),
                    None => None,
                };
            }
            if let Some(v) = p.get("page") {
                st.page = v.as_str().map(String::from);
            }
            Ok(json!({"style": st.encode()}))
        }),
        cmd!("style.paper", "Papierformat", ["Design", "Arbeitsfläche"], None, "{paper?: A4|A3|Letter|…|custom|none (none = unbegrenzt), orientation?: auto|portrait|landscape, width?: mm, height?: mm (bei custom), margin?: mm, fitOne?: bool (auf ein Blatt verkleinern), scale?: Prozent 10–400 (Druckmaßstab, 100 = Originalgröße), header?: [links, Mitte, rechts] mit {titel} {datum} {seite} {seiten} {datei} {maßstab} {format}, titleBlock?: {on?: bool, corner?: br|bl|tr|tl, pages?: all|first|last, fields?: [[Bezeichnung, Inhalt], …] (Inhalt mit Platzhaltern wie bei header; erstes Feld = Titel), reset?: bool (Standardfelder), preset?: standard|compact|technical|project|minimal (Vorlage), set?: {index, label?, value?} (ein Feld ändern), add?: [Bezeichnung, Inhalt] (Feld anhängen, at?: Position), remove?: index, move?: {from, to}}} – Format der Arbeitsfläche, gilt auch für Drucken und PDF", always, |s, p| {
            let mut ps = s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
            if let Some(v) = str_param(p, "paper") {
                if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("unbegrenzt") {
                    ps.canvas = false;
                } else if v.eq_ignore_ascii_case("custom") {
                    ps.paper = "custom".into();
                    ps.canvas = true;
                } else {
                    let paper = crate::page::PAPERS.iter().find(|x| x.id.eq_ignore_ascii_case(v)).ok_or_else(|| format!("unbekanntes Papierformat „{v}“"))?;
                    ps.paper = paper.id.to_string();
                    ps.canvas = true;
                }
            }
            if let Some(v) = str_param(p, "orientation") {
                ps.orientation = match v {
                    "auto" => crate::page::Orientation::Auto,
                    "portrait" | "hoch" => crate::page::Orientation::Portrait,
                    "landscape" | "quer" => crate::page::Orientation::Landscape,
                    _ => return Err(format!("unbekannte Ausrichtung „{v}“ (auto, portrait, landscape)")),
                };
                ps.canvas = true;
            }
            let num = |k: &str| p.get(k).and_then(Json::as_f64).map(|x| x as f32).filter(|x| x.is_finite());
            if let Some(w) = num("width") {
                ps.custom.0 = w.clamp(20.0, 5000.0);
            }
            if let Some(h) = num("height") {
                ps.custom.1 = h.clamp(20.0, 5000.0);
            }
            if let Some(m) = num("margin") {
                ps.margin_mm = m.clamp(0.0, 40.0);
            }
            if let Some(f) = p.get("fitOne").and_then(Json::as_bool) {
                ps.fit_one = f;
            }
            if let Some(z) = num("scale") {
                ps.scale_pct = z.clamp(10.0, 400.0);
                ps.fit_one = false;
            }
            if let Some(h) = p.get("header").and_then(Json::as_array) {
                for (i, v) in h.iter().take(3).enumerate() {
                    ps.header[i] = v.as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(200).collect();
                }
            }
            // Maßstab und Schriftkopf gelten fürs Blatt: dann auch das Blatt zeigen
            if num("scale").is_some() || p.get("fitOne").is_some() || (p.get("header").is_some() && ps.has_header()) {
                ps.canvas = true;
            }
            if let Some(tb) = p.get("titleBlock") {
                let t = &mut ps.title_block;
                let clean = |v: Option<&Json>| v.and_then(Json::as_str).unwrap_or_default().chars().filter(|c| !c.is_control()).take(200).collect::<String>();
                if let Some(f) = tb.get("fields").and_then(Json::as_array) {
                    t.fields = f.iter().take(crate::page::TITLE_BLOCK_MAX).map(|row| (clean(row.get(0)), clean(row.get(1)))).collect();
                }
                if tb.get("reset").and_then(Json::as_bool) == Some(true) {
                    t.fields = crate::page::TITLE_BLOCK_DEFAULT.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect();
                }
                if let Some(id) = tb.get("preset").and_then(Json::as_str) {
                    let pr = crate::page::TbPreset::find(id).ok_or_else(|| format!("unbekannte Vorlage „{id}“ ({})", crate::page::TITLE_BLOCK_PRESETS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")))?;
                    // schon eingetragene Inhalte gleicher Felder bleiben erhalten
                    let old = std::mem::take(&mut t.fields);
                    t.fields = pr
                        .fields_owned()
                        .into_iter()
                        .map(|(l, v)| match old.iter().find(|(ol, ov)| *ol == l && !ov.is_empty()) {
                            Some((_, ov)) => (l, ov.clone()),
                            None => (l, v),
                        })
                        .collect();
                    t.on = true;
                    ps.canvas = true;
                }
                let index = |v: &Json, n: usize| -> std::result::Result<usize, String> {
                    let i = v.as_u64().ok_or("Feldnummer fehlt")? as usize;
                    if i < n {
                        Ok(i)
                    } else {
                        Err(format!("Feld {i} gibt es nicht (0–{})", n.saturating_sub(1)))
                    }
                };
                if let Some(set) = tb.get("set") {
                    let i = index(set.get("index").unwrap_or(&Json::Null), t.fields.len())?;
                    if set.get("label").is_some() {
                        t.fields[i].0 = clean(set.get("label"));
                    }
                    if set.get("value").is_some() {
                        t.fields[i].1 = clean(set.get("value"));
                    }
                }
                if let Some(i) = tb.get("remove") {
                    let i = index(i, t.fields.len())?;
                    t.fields.remove(i);
                }
                if let Some(m) = tb.get("move") {
                    let n = t.fields.len();
                    let from = index(m.get("from").unwrap_or(&Json::Null), n)?;
                    let to = index(m.get("to").unwrap_or(&Json::Null), n)?;
                    let f = t.fields.remove(from);
                    t.fields.insert(to, f);
                }
                if let Some(a) = tb.get("add") {
                    if t.fields.len() >= crate::page::TITLE_BLOCK_MAX {
                        return Err(format!("höchstens {} Felder", crate::page::TITLE_BLOCK_MAX));
                    }
                    let (l, v) = if a.is_array() { (clean(a.get(0)), clean(a.get(1))) } else { ("Feld".to_string(), String::new()) };
                    let at = tb.get("at").and_then(Json::as_u64).map_or(t.fields.len(), |i| (i as usize).min(t.fields.len()));
                    t.fields.insert(at, (l, v));
                    t.on = true;
                    ps.canvas = true;
                }
                if let Some(on) = tb.get("on").and_then(Json::as_bool) {
                    t.on = on;
                    // ein Schriftkopf braucht ein Blatt
                    ps.canvas |= on;
                    if on && t.fields.is_empty() {
                        t.fields = crate::page::TITLE_BLOCK_DEFAULT.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect();
                    }
                }
                if let Some(c) = tb.get("corner").and_then(Json::as_str) {
                    t.corner = crate::page::Corner::parse(c).ok_or_else(|| format!("unbekannte Ecke „{c}“ (br, bl, tr, tl)"))?;
                }
                if let Some(c) = tb.get("pages").and_then(Json::as_str) {
                    t.pages = crate::page::TbPages::parse(c).ok_or_else(|| format!("unbekannte Auswahl „{c}“ (all, first, last)"))?;
                }
            }
            s.map.style.page = Some(ps.encode());
            Ok(json!({"page": ps.encode(), "canvas": ps.canvas, "label": ps.label()}))
        }),
        cmd!("style.design", "Design", ["Design", "Design"], None, "{name: Designname oder Nummer (inspect.designs)} – Designvorlage wie in EdrawMind: Form, Füllung, Rand, Textfarbe und Linie je Ebene samt Farbschema", always, |s, p| {
            let name = str_param(p, "name").ok_or("`name` fehlt")?;
            let d = crate::edraw::design_named(name).ok_or_else(|| format!("unbekanntes Design „{name}“"))?;
            let st = &mut s.map.style;
            st.design = Some(d.id);
            st.palette = None;
            st.theme = Some(d.name.to_string());
            st.shape = d.shape();
            st.line = d.line();
            st.rainbow = d.rainbow;
            st.colored_lines = true;
            st.font = None;
            st.background = None;
            st.hand_drawn = d.hand_drawn();
            st.texture = d.paper.then(|| "paper".to_string());
            Ok(json!({"style": st.encode()}))
        }),
        cmd!("style.palette", "Farben", ["Design", "Design"], None, "{name: Farbschema (Name oder Nummer, inspect.palettes) | null = das des Designs} – nur die Farben wechseln, Formen und Linien bleiben", always, |s, p| {
            let st = &mut s.map.style;
            st.palette = match p.get("name") {
                None | Some(Json::Null) => None,
                Some(v) => {
                    let name = v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
                    Some(crate::edraw::palette_named(&name).ok_or_else(|| format!("unbekanntes Farbschema „{name}“"))?.id)
                }
            };
            Ok(json!({"style": st.encode()}))
        }),
        cmd!("node.sortChildren", "Sortieren A–Z", ["Start", "Anordnen"], None, "{id|path|find?}", always, |s, p| {
            let id = s.target(p)?;
            s.map.sort_children(id);
            Ok(json!({}))
        }),
        cmd!("layout.direction", "Äste ausrichten", ["Gestalten", "Anordnung"], None, "{dir: both|right|left|vertical|down|up} – Äste links/rechts bzw. oben/unten ausrichten", always, |s, p| {
            let v = str_param(p, "dir").ok_or("`dir` fehlt")?;
            let dir = Direction::parse(v).ok_or_else(|| format!("unbekannte Ausrichtung „{v}“ (both, right, left, vertical, down, up)"))?;
            s.map.style.layout = s.map.style.layout.with_direction(dir);
            Ok(json!({"layout": s.map.style.layout.id(), "dir": dir.id()}))
        }),
        cmd!("layout.balance", "Ausgleichen", ["Gestalten", "Anordnung"], None, "{} – Hauptäste gleichmäßig links/rechts", always, |s, _| {
            s.map.balance();
            Ok(json!({}))
        }),
        cmd!("view.showLevel", "Ebenen zeigen", ["Ansicht", "Gliederung"], None, "{level: 1..} – tiefere Ebenen einklappen", always, |s, p| {
            let level = p.get("level").and_then(Json::as_u64).unwrap_or(1) as usize;
            for id in s.map.preorder() {
                let d = s.map.depth(id);
                if !s.map.nodes[id].children.is_empty() && id != s.map.root {
                    s.map.nodes[id].folded = d >= level;
                }
            }
            Ok(json!({}))
        }),
        cmd!("edit.replace", "Ersetzen", ["Start", "Suchen"], Some("Cmd+H"), "{find: string, replace: string, all?: bool, matchCase?: bool, notes?: bool} – gesperrte Themen bleiben unverändert (locked: ihre Kennungen)", always, |s, p| {
            let find = str_param(p, "find").filter(|f| !f.is_empty()).ok_or("`find` fehlt")?.to_string();
            let rep = str_param(p, "replace").unwrap_or("").to_string();
            let all = p.get("all").and_then(Json::as_bool).unwrap_or(true);
            let case = p.get("matchCase").and_then(Json::as_bool).unwrap_or(false);
            let notes = p.get("notes").and_then(Json::as_bool).unwrap_or(false);
            let replace_in = |t: &str| replace_counted(t, &find, &rep, all, case);
            let mut count = 0;
            // gesperrte Treffer bleiben unverändert und werden gemeldet
            let mut locked = Vec::new();
            let ids = if all { s.map.preorder() } else { vec![s.sel] };
            for id in ids {
                let n = &s.map.nodes[id];
                let text = replace_in(&n.text);
                let note = if notes { replace_in(&n.note) } else { None };
                if text.is_none() && note.is_none() {
                    continue;
                }
                if n.locked() {
                    locked.push(id);
                    continue;
                }
                let n = &mut s.map.nodes[id];
                if let Some((t, k)) = text {
                    n.text = t;
                    count += k;
                }
                if let Some((t, k)) = note {
                    n.note = t;
                    count += k;
                }
            }
            if count == 0 {
                return Err(if locked.is_empty() { "nichts gefunden".into() } else { "das Thema ist gesperrt (Start → Sperren hebt es auf)".into() });
            }
            Ok(json!({"replaced": count, "locked": locked}))
        }),
        CommandSpec {
            id: "file.import",
            label: "Importieren",
            menu: &["Datei"],
            shortcut: None,
            params: "{path: string} – .mm, .emmx, .xmind, .mmap, .itmz, .smmx, .mindnode, .mup, .opml, .md, .txt",
            enabled: always,
            run: |s, p| {
                let path = str_param(p, "path").ok_or("`path` fehlt")?;
                let map = crate::import::import_file(std::path::Path::new(path))?;
                let is_mm = path.to_lowercase().ends_with(".mm");
                *s = Session::new(map);
                if is_mm {
                    s.path = Some(path.into());
                }
                Ok(json!({"nodes": s.map.count()}))
            },
            undoable: false,
        },
        // ----- Abfragen -----
        cmd!(query "inspect.map", "Map lesen", [], None, "{id|path?: Teilbaum}", always, |s, p| {
            let id = if p.get("id").is_some() || p.get("path").is_some() { s.target(p)? } else { s.map.root };
            Ok(s.node_json(id, true))
        }),
        cmd!(query "inspect.node", "Punkt lesen", [], None, "{id|path|find?}", always, |s, p| {
            let id = s.target(p)?;
            Ok(s.node_json(id, false))
        }),
        cmd!(query "inspect.find", "Suchen", ["Start", "Suchen"], Some("Cmd+F"), "{query: string}", always, |s, p| {
            let q = str_param(p, "query").unwrap_or("");
            let hits: Vec<Json> = s.map.find(q).into_iter().map(|i| s.node_json(i, false)).collect();
            Ok(json!({"hits": hits}))
        }),
        cmd!(query "inspect.designs", "Designs", [], None, "{} – alle Designvorlagen", always, |_, _| {
            Ok(json!(crate::theme::designs().iter().map(|d| json!({"name": d.name, "group": d.group, "id": d.edraw, "palette": crate::edraw::design(d.edraw).and_then(|e| crate::edraw::palette(e.palette)).map(|p| p.name), "rainbow": d.rainbow})).collect::<Vec<_>>()))
        }),
        cmd!(query "inspect.palettes", "Farbschemata", [], None, "{} – alle Farbschemata (für style.palette)", always, |_, _| {
            Ok(json!(crate::edraw::palettes().iter().map(|p| json!({"name": p.name, "id": p.id, "colors": p.acc.iter().map(|c| format!("#{c:06x}")).collect::<Vec<_>>()})).collect::<Vec<_>>()))
        }),
        cmd!(query "inspect.cliparts", "Cliparts", [], None, "{} – alle eingebauten Cliparts (für node.clipart)", always, |_, _| {
            Ok(json!(crate::media::CLIPARTS.iter().map(|(k, l)| json!({"name": k, "label": l})).collect::<Vec<_>>()))
        }),
        cmd!(query "inspect.layouts", "Anordnungen", [], None, "{} – alle Anordnungen (für style.set layout)", always, |_, _| {
            Ok(json!(LayoutKind::ALL.iter().map(|k| json!({"id": k.id(), "label": k.label()})).collect::<Vec<_>>()))
        }),
        cmd!(query "inspect.pages", "Seiten", [], None, "{} – alle Seiten der Datei", always, |s, _| {
            Ok(json!({"current": s.map.page_index, "pages": s.map.page_titles()}))
        }),
        cmd!(query "inspect.fonts", "Schriften", [], None, "{} – alle mitgelieferten Schriftarten", always, |_, _| {
            Ok(json!(crate::fonts::FONTS.iter().map(|f| json!({"name": f.0, "group": f.1})).collect::<Vec<_>>()))
        }),
        cmd!(query "inspect.stats", "Informationen", ["Datei"], None, "{}", always, |s, _| {
            let ids = s.map.preorder();
            Ok(json!({
                "title": s.map.nodes[s.map.root].text,
                "path": s.path.as_ref().map(|p| p.display().to_string()),
                "dirty": s.dirty,
                "nodes": ids.len(),
                "mainBranches": s.map.nodes[s.map.root].children.len(),
                "maxDepth": ids.iter().map(|&i| s.map.depth(i)).max().unwrap_or(0),
                "notes": ids.iter().filter(|&&i| !s.map.nodes[i].note.is_empty()).count(),
                "links": ids.iter().filter(|&&i| s.map.nodes[i].link.is_some()).count(),
            }))
        }),
        cmd!(query "inspect.commands", "Befehle auflisten", [], None, "{}", always, |s, _| {
            Ok(serde_json::to_value(s.commands()).unwrap_or(Json::Null))
        }),
    ]
}
