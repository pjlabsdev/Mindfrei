//! Befehle für Brainstorming, Kanban, Symbole, Aufgaben und Tags.

use super::*;

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        // ----- Brainstorming und Kanban -----
        cmd!("brainstorm.idea", "Idee festhalten", ["Ansicht", "Brainstorming"], None, "{text: string, group?: Name|id (Hauptast; fehlt er, entsteht er; ohne group: Hauptast „Ideen“)}", always, |s, p| {
            let text = str_param(p, "text").map(str::trim).filter(|t| !t.is_empty()).ok_or("text fehlt")?.to_string();
            let group = column_ref(s, p.get("group"), "Ideen")?;
            let id = s.map.add_child(group, &text);
            Ok(json!({"id": id, "group": group, "path": s.path_of(id)}))
        }),
        cmd!("kanban.move", "Karte verschieben", ["Ansicht", "Kanban"], None, "{id|path: Karte, column: Name|id (Hauptast), index?: Platz in der Spalte (0 = oben)}", always, |s, p| {
            let id = s.target(p)?;
            if s.map.depth(id) != 2 {
                return Err("nur Karten (direkte Unterpunkte der Spalten) lassen sich verschieben".into());
            }
            let index = p.get("index").map(|v| {
                v.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or("`index` muss eine ganze Zahl ab 0 sein")
            }).transpose()?;
            let col = column_ref(s, p.get("column"), "Neu")?;
            if s.map.nodes[id].parent != Some(col) && !s.map.reparent(id, col) {
                return Err("dorthin kann die Karte nicht".into());
            }
            // Die freie Lage in der Map ist unabhängig von der Reihenfolge auf der Tafel.
            if let Some(i) = index {
                let kids = &mut s.map.nodes[col].children;
                kids.retain(|&c| c != id);
                kids.insert(i.min(kids.len()), id);
            }
            Ok(json!({"path": s.path_of(id)}))
        }),
        cmd!("node.fontStep", "Schrift eine Stufe größer/kleiner", ["Format", "Schrift"], None, "{id|path|find?, delta: 1|-1 (Stufen der Größenliste), points?: bool (um delta Punkt statt Stufen), all?: bool (ganze Map)} – jeder Punkt behält sein Verhältnis zu den anderen", always, |s, p| {
            let delta = p.get("delta").and_then(Json::as_i64).ok_or("`delta` fehlt (1 oder -1)")?;
            let points = p.get("points").and_then(Json::as_bool) == Some(true);
            let ids = if p.get("all").and_then(Json::as_bool) == Some(true) { s.map.preorder() } else { vec![s.target(p)?] };
            let mut changed = 0;
            for id in ids {
                let base = crate::model::base_font_size(s.map.depth(id));
                let n = &mut s.map.nodes[id];
                let cur = base * n.font_scale.unwrap_or(1.0);
                // um einen Punkt wie Strg+] / Strg+[, sonst zur nächsten Größe der Liste
                let next = if !points {
                    crate::model::font_step(cur, delta)
                } else {
                    // nie über die Grenzen hinaus und nie in die falsche Richtung
                    let t = cur.round() + delta.clamp(-100, 100) as f32;
                    if delta > 0 { t.min(crate::model::FONT_PT_MAX).max(cur) } else { t.max(crate::model::FONT_PT_MIN).min(cur) }
                };
                if (next - cur).abs() > 0.01 {
                    let f = next / base;
                    n.font_scale = ((f - 1.0).abs() > 0.01).then_some(f);
                    changed += 1;
                }
            }
            Ok(json!({"changed": changed}))
        }),
        cmd!("node.font", "Schrift", ["Format", "Schrift"], None, "{id|path|find?, family?: Schriftname|null (inspect.fonts), size?: 1–400 (Punkte, auch 11.5), scale?: Faktor (null = Standard), italic?: bool, bold?: bool, underline?: bool|words|single|double|thick|dotted|dashed|longDash|dotDash|dotDotDash|wavy, letterSpacing?: -10–100 (zusätzliche Punkte zwischen den Zeichen, null = normal), strike?: bool|double, caps?: small|all|null (Kapitälchen, Großbuchstaben; der Text bleibt), align?: left|center|right|null, color?: \"#rrggbb\"|null}", always, |s, p| {
            let id = s.target(p)?;
            let depth = s.map.depth(id);
            let n = &mut s.map.nodes[id];
            if let Some(v) = p.get("size") {
                let pt = v.as_f64().ok_or("`size` muss eine Zahl sein")? as f32;
                if !(crate::model::FONT_PT_MIN..=crate::model::FONT_PT_MAX).contains(&pt) {
                    return Err("Schriftgröße von 1 bis 400".into());
                }
                let f = pt / crate::model::base_font_size(depth);
                n.font_scale = ((f - 1.0).abs() > 0.01).then_some(f);
            }
            if let Some(v) = p.get("underline") {
                crate::look::set_underline(n, crate::look::underline_param(v)?);
            }
            if let Some(v) = p.get("letterSpacing") {
                crate::look::set_letter_spacing(n, crate::look::letter_spacing_param(v)?);
            }
            if let Some(v) = p.get("strike") {
                crate::look::set_strike(n, crate::look::strike_param(v)?);
            }
            if let Some(v) = p.get("caps") {
                crate::look::set_caps(n, crate::look::caps_param(v)?);
            }
            if let Some(v) = p.get("align") {
                n.align = match v.as_str() {
                    None => None,
                    Some(a @ ("left" | "center" | "right")) => Some(a.to_string()),
                    Some(a) => return Err(format!("unbekannte Ausrichtung „{a}“")),
                };
            }
            if let Some(v) = p.get("family") {
                n.font = match v.as_str() {
                    None | Some("") => None,
                    Some(f) => Some(crate::fonts::choose(f).ok_or_else(|| format!("unbekannte Schrift „{f}“"))?.to_string()),
                };
            }
            if let Some(v) = p.get("scale") {
                n.font_scale = v.as_f64().map(|x| (x as f32).clamp(crate::model::FONT_SCALE_MIN, crate::model::FONT_SCALE_MAX)).filter(|x| (x - 1.0).abs() > 0.01);
            }
            if let Some(v) = p.get("italic").and_then(Json::as_bool) {
                n.italic = v;
            }
            if let Some(v) = p.get("bold").and_then(Json::as_bool) {
                n.bold = v;
                n.not_bold = !v && depth <= 1;
            }
            if p.get("color").is_some() {
                n.text_color = color_param(p, "color")?;
            }
            Ok(json!({}))
        }),
        cmd!("node.changeCase", "Groß-/Kleinschreibung", ["Start", "Schriftart"], None, "{id|path|find?, mode: sentence|lower|upper|title|toggle} – Satzanfang groß, kleinbuchstaben, GROSSBUCHSTABEN, Ersten Buchstaben groß, gROSS/kLEIN umkehren", always, |s, p| {
            let id = s.target(p)?;
            let mode = p.get("mode").and_then(Json::as_str).ok_or("`mode` fehlt: sentence, lower, upper, title oder toggle")?;
            let t = change_case(&s.map.nodes[id].text, mode).ok_or_else(|| format!("unbekannte Schreibweise „{mode}“"))?;
            s.map.nodes[id].text = t.clone();
            Ok(json!({"text": t}))
        }),
        cmd!("format.clear", "Formatierung löschen", ["Format", "Schrift"], None, "{id|path|find?} – Schrift, Größe, Farbe, Markierung, Hervorhebung, Zeichenabstand, Zeilenabstand und Ausrichtung auf Standard", always, |s, p| {
            let id = s.target(p)?;
            let n = &mut s.map.nodes[id];
            n.bold = false;
            n.not_bold = false;
            n.italic = false;
            crate::look::set_underline(n, None);
            crate::look::set_letter_spacing(n, 0.0);
            crate::look::set_strike(n, None);
            crate::look::set_caps(n, None);
            n.font = None;
            n.font_scale = None;
            n.text_color = None;
            n.background = None;
            n.align = None;
            n.set_prop(crate::model::P_LINE_SPACING, None);
            Ok(json!({}))
        }),
        cmd!("node.callout", "Callout", ["Einfügen", "Callout"], None, "{id|path|find?, text?: string|null} – ohne text umschalten", always, |s, p| {
            let id = s.target(p)?;
            let n = &mut s.map.nodes[id];
            n.callout = match p.get("text") {
                Some(Json::String(t)) if !t.trim().is_empty() => Some(t.clone()),
                Some(_) => None,
                None => if n.callout.is_some() { None } else { Some("Hinweis".into()) },
            };
            Ok(json!({}))
        }),
        cmd!("format.copyFrom", "Format übertragen", ["Start", "Format"], None, "{id|path|find?: Ziel, from: id, page?: Seite der Quelle (0-basiert, Standard: die offene; from dort auch als Pfad), palette?: [\"#rrggbb\"] (automatische Astfarben, Standard: Design der Map), fromPalette? (dasselbe für die andere Seite), fromAuto?/toAuto?: left|center (Ausrichtung ohne eigene Angabe)} – Schriftart, Größe (in Punkt), Fett, Kursiv, Unterstrichen, Durchgestrichen, Zeichenabstand, Ausrichtung, Zeilenabstand, Text-, Ast- und Markierungsfarbe, Rahmen, Füllung, Astlinie, Schatten, Leuchten und Innenrand; Inhalt, Form und Symbole bleiben", always, |s, p| {
            let id = s.target(p)?;
            let named = |m: &Map| -> Vec<String> {
                let all = crate::theme::themes();
                let t = all.iter().find(|t| m.style.theme.as_deref() == Some(t.name)).or(all.first());
                t.map(|t| t.branches.iter().map(|&c| crate::theme::to_hex(c)).collect()).unwrap_or_default()
            };
            let colors = |key: &str| p.get(key).and_then(Json::as_array).map(|a| a.iter().filter_map(|v| v.as_str().and_then(crate::theme::valid_color)).collect::<Vec<_>>());
            let palette = colors("palette").unwrap_or_else(|| named(&s.map));
            let auto = [str_param(p, "fromAuto"), str_param(p, "toAuto")];
            if let Some((page, from)) = s.other_page_ref(p, "from")? {
                let look = s.map.page(page).map(|m| Painted::of(m, from, &colors("fromPalette").unwrap_or_else(|| named(m)))).ok_or_else(|| format!("Seite {page} gibt es nicht"))?;
                look.give(&mut s.map, id, &palette, auto);
            } else {
                let from = s.node_ref(p.get("from")).map_err(|e| format!("from: {e}"))?;
                copy_format(&mut s.map, from, id, &palette, auto);
            }
            Ok(json!({}))
        }),
        cmd!("node.linkTo", "Link zu Punkt", ["Einfügen", "Link"], None, "{id|path|find?: Quelle, target: id|path, page?: Seite des Ziels (0-basiert, Standard: die offene)}", always, |s, p| {
            let id = s.target(p)?;
            let uid = if let Some((page, t)) = s.other_page_ref(p, "target")? {
                // hat die eigene Seite dieselbe Kennung (Kopie aus 0.8.0 oder früher), führte der Link dorthin
                let uid = s.map.page_mut(page).ok_or_else(|| format!("Seite {page} gibt es nicht"))?.ensure_uid(t);
                if crate::slides::node_of(&s.map, &uid).is_some() {
                    return Err("Der Punkt steht auf beiden Seiten: Ein Link führte zum Punkt dieser Seite".into());
                }
                uid
            } else {
                let t = s.node_ref(p.get("target")).map_err(|e| format!("target: {e}"))?;
                s.map.ensure_uid(t)
            };
            s.map.nodes[id].link = Some(format!("#{uid}"));
            Ok(json!({"link": format!("#{uid}")}))
        }),
        // ----- Symbole, Aufgaben, Tags -----
        cmd!("node.icon", "Symbol", ["Einfügen", "Symbol"], None, "{id|path|find?, icon: string} – schaltet um; in Skalen (Priorität, Fortschritt, Pfeile, Ampel, Bewertung …) ersetzt es das bisherige Symbol der Gruppe", always, |s, p| {
            let id = s.target(p)?;
            let icon = str_param(p, "icon").ok_or("`icon` fehlt")?.to_string();
            let n = &mut s.map.nodes[id];
            let group = crate::model::icon_group(&icon);
            if !n.icons.contains(&icon) && group.is_none() {
                return Err(format!("unbekanntes Symbol „{icon}“ – bekannt: {}", crate::model::icons().collect::<Vec<_>>().join(", ")));
            }
            if n.icons.contains(&icon) {
                n.icons.retain(|i| i != &icon);
            } else {
                // Skalen (Priorität, Ampel, Bewertung …): das neue Symbol ersetzt das alte
                if let Some(g) = group.filter(|g| g.exclusive) {
                    n.icons.retain(|i| !g.icons.iter().any(|(x, _)| x == i));
                }
                n.icons.push(icon);
            }
            Ok(json!({"icons": n.icons}))
        }),
        cmd!("node.clearIcons", "Symbole entfernen", [], None, "{id|path|find?}", always, |s, p| {
            let id = s.target(p)?;
            s.map.nodes[id].icons.clear();
            Ok(json!({}))
        }),
        cmd!("node.task", "Aufgabe", ["Einfügen", "Aufgabe"], None, "{id|path|find?, start?, end?: JJJJ-MM-TT (auch 30.12.2026; ohne Jahr, z. B. 30.12, ergänzt Mindfrei das passende), owner?: string, progress?: 0-100} – leere Werte löschen; verknüpfte Nachfolger rücken bei Bedarf nach (`moved`)", always, |s, p| {
            let id = s.target(p)?;
            let n = &mut s.map.nodes[id];
            let today = crate::model::today_day();
            // ein mitgegebenes vollständiges Ende bestimmt auch das Jahr des Starts
            let new_end = str_param(p, "end").and_then(crate::model::date_day);
            for (key, attr) in [("start", TASK_START), ("end", TASK_END)] {
                if let Some(v) = p.get(key) {
                    match v.as_str().map(str::trim).filter(|t| !t.is_empty()) {
                        None => n.set_attr(attr, None),
                        Some(t) => {
                            let d = match new_end {
                                Some(e) if key == "start" => crate::model::complete_date(t, crate::model::YearHint::Until(e)),
                                _ => crate::model::complete_task_date(n, key == "end", t, today),
                            };
                            let d = d.ok_or_else(|| format!("`{key}`: kein gültiges Datum „{t}“ (z. B. 2026-12-30, 30.12.2026 oder nur 30.12)"))?;
                            n.set_attr(attr, Some(&d));
                        }
                    }
                }
            }
            if let (Some(a), Some(b)) = (n.attr(TASK_START), n.attr(TASK_END)) {
                if a > b {
                    return Err("Ende liegt vor dem Start".into());
                }
            }
            if let Some(v) = p.get("owner") {
                n.set_attr(TASK_OWNER, v.as_str());
            }
            if let Some(v) = p.get("progress") {
                let t = match v {
                    Json::Number(x) => Some((x.as_f64().unwrap_or(0.0).round().clamp(0.0, 100.0) as u32).to_string()),
                    Json::String(x) if !x.trim().is_empty() => {
                        let v: f64 = x.trim_end_matches('%').trim().replace(',', ".").parse().map_err(|_| format!("Fortschritt „{x}“ ist keine Zahl"))?;
                        Some((v.round().clamp(0.0, 100.0) as u32).to_string())
                    }
                    _ => None,
                };
                n.set_attr(TASK_PROGRESS, t.as_deref());
            }
            // Aufgabe ganz entfernt: auch kein Meilenstein mehr
            if ["start", "end", "owner", "progress"].iter().all(|k| p.get(k).is_some_and(Json::is_null)) {
                n.set_prop(crate::model::P_MILESTONE, None);
            }
            // Abhängigkeiten: hinter die Vorgänger rücken, Nachfolger nachrücken lassen
            use crate::plan::Change;
            let given = |k: &str| p.get(k).is_some_and(|v| !v.is_null());
            let moved = match (given("start"), given("end")) {
                (true, true) => crate::plan::push(&mut s.map, id, Change::Move),
                (true, false) => crate::plan::push(&mut s.map, id, Change::Start),
                (false, true) => crate::plan::push(&mut s.map, id, Change::End),
                _ => Vec::new(),
            };
            Ok(json!({"task": s.map.nodes[id].attributes, "moved": moved}))
        }),
        cmd!("node.tags", "Tags", ["Einfügen", "Tags"], None, "{id|path|find?, tags: string[] | \"a, b\"}", always, |s, p| {
            let id = s.target(p)?;
            let tags = match p.get("tags") {
                Some(Json::Array(a)) => a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", "),
                Some(Json::String(t)) => t.clone(),
                _ => String::new(),
            };
            s.map.nodes[id].set_attr(TAGS, Some(&tags));
            Ok(json!({"tags": s.map.nodes[id].tags()}))
        }),
        cmd!("node.attribute", "Attribut", [], None, "{id|path|find?, name: string, value?: string} – bei „Start“ und „Ende“ rücken verknüpfte Nachfolger wie mit node.task nach (`moved`)", always, |s, p| {
            let id = s.target(p)?;
            let given = str_param(p, "name").ok_or("`name` fehlt")?;
            // ohne Steuerzeichen und Leerraum am Rand, außer eine fremde Datei hat genau diesen Namen
            let clean = crate::model::clean_text(given);
            let name = if s.map.nodes[id].attr(given).is_some() { given } else { clean.trim() };
            if name.is_empty() {
                return Err("`name` fehlt".into());
            }
            s.map.nodes[id].set_attr(name, str_param(p, "value"));
            // ein Termin wirkt wie mit node.task eingetragen
            let moved = match name {
                TASK_START => crate::plan::push(&mut s.map, id, crate::plan::Change::Start),
                TASK_END => crate::plan::push(&mut s.map, id, crate::plan::Change::End),
                _ => return Ok(json!({})),
            };
            Ok(json!({"moved": moved}))
        }),
    ]
}
