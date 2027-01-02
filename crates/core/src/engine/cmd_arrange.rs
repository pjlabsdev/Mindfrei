//! Befehle zum Gestalten und Ordnen sowie Abfragen.

use super::*;
use crate::matching::{replace, Matching};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        // ----- Gestalten und Ordnen -----
        cmd!("style.set", "Gestaltung", ["Gestalten"], None, "{theme?: Name|null, font?: Schriftname|null, watermark?: Text|null, watermarkLook?: {layout?: diagonal|horizontal|tiled (wiederholt), size?: pt|null (null = so groß wie das Blatt), color?: \"#rrggbb\"|null, solid?: bool (nicht halbtransparent)}|null, spacing?: 0.4–3, grid?: bool, background?: \"#rrggbb\"|\"none\"|null, page?: \"A4|…|auto|10|true\", layout?: mindmap|right|left|org|tree|timeline|fishbone|… (alle: inspect.layouts; eine andere Anordnung hebt freie Lagen und gebogene Äste auf), shape?: underline|rounded|rect|capsule|plain (alle Themen außer der Mitte), mainShape?: wie shape|null (nur Hauptthemen und freie Themen; null = gefüllte Blöcke), line?: curve|taper|elbow|roundElbow|arc|straight (Achsen, Klammern, Zellen und gerade Speichen bleiben, wie die Anordnung sie zeichnet), numbering?: bool, rainbow?: bool, coloredLines?: bool}", always, |s, p| {
            let st = &mut s.map.style;
            if let Some(v) = str_param(p, "layout") {
                st.layout = LayoutKind::parse(v).ok_or_else(|| format!("unbekanntes Layout „{v}“"))?;
            }
            if let Some(v) = str_param(p, "shape") {
                st.shape = Shape::parse(v).ok_or_else(|| format!("unbekannte Form „{v}“"))?;
                st.main_shape = Some(st.shape);
                // eigene Form bzw. Linie: Farben des Designs bleiben, seine Formen nicht
                st.design = None;
            }
            if let Some(v) = p.get("mainShape") {
                st.main_shape = match v.as_str() {
                    Some(v) => Some(Shape::parse(v).ok_or_else(|| format!("unbekannte Form „{v}“"))?),
                    None => None,
                };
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
            crate::watermark::set(st, p)?;
            if let Some(v) = p.get("font") {
                st.font = match v.as_str() {
                    None | Some("") => None,
                    Some(f) => Some(crate::fonts::choose(f).ok_or_else(|| format!("unbekannte Schrift „{f}“"))?.to_string()),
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
                st.page = v.as_str().filter(|v| !v.trim().is_empty()).map(String::from);
            }
            Ok(json!({"style": st.encode()}))
        }),
        cmd!("style.paper", "Papierformat", ["Design", "Arbeitsfläche"], None, "{paper?: A4|A3|Letter|…|custom|none (none = unbegrenzt), orientation?: auto|portrait|landscape, width?: mm, height?: mm (bei custom), margin?: mm, fitOne?: bool (auf eine Seite einpassen), fitWidth?: bool (auf Seitenbreite einpassen, in der Höhe so viele Seiten wie nötig), scale?: Maßstab als Verhältnis \"1:2\", \"2:1\" … oder Prozent 10–400 (Druckmaßstab, 1:1 = 100 = Originalgröße), header?: [links, Mitte, rechts] mit {titel} {datum} {seite} {seiten} {datei} {maßstab} {format}, footer?: [links, Mitte, rechts] wie header, titleBlock?: {on?: bool, corner?: br|bl|tr|tl, pages?: all|first|last, fields?: [[Bezeichnung, Inhalt, Breite?, groß?, Zeilen?], …] (Inhalt mit Platzhaltern wie bei header; erstes Feld = Titel), reset?: bool (Standardfelder), preset?: standard|compact|iso7200|technical|workshop|building|quality|project|meeting|minimal|… (Vorlage, alle Kennungen in sheet.list, siehe auch sheet.apply), set?: {index, label?, value?} (ein Feld ändern), add?: [Bezeichnung, Inhalt] (Feld anhängen, at?: Position), remove?: index, move?: {from, to}, set.span?: 1–12 (Breite in Zwölfteln), set.big?: bool, set.rows?: 1–4 (Höhe in Zeilen), autoLayout?: bool, size?: Prozent 60–200 (Größe samt Schrift und Breite, 100 = Normgröße, Standard 80), width?: mm (nur die Breite)}, frame?: none|simple|norm oder {kind?, filing?: bool (Heftrand 20 mm), zones?: bool (Feldeinteilung)}, fixed?: bool (Blatt fixieren: Verschieben von Zweigen verschiebt das Blatt nicht, Standard true), realign?: bool (Blatt neu mittig um die Map legen), margins?: standard|normal|narrow|moderate|wide|none oder {left?, top?, right?, bottom?} in mm (0–60), color?: Papierfarbe \"#rrggbb\"|\"none\"|null (null = wie das Design), printColor?: bool (Papierfarbe mitdrucken), canvas?: bool (Blatt auf der Arbeitsfläche zeigen; ohne Angabe zeigen es alle Änderungen am Blatt), guides?: {margin?, breaks?, info?: bool} (Seitenrand, Seitenumbrüche und Blattangabe auf der Arbeitsfläche zeigen), overflow?: add|stay|follow (fixiertes Blatt, wenn die Map hinausragt: Blätter anfügen, Blatt bleibt, neu mittig), onChange?: center|keep (bei anderem Papier/Ausrichtung/Maßstab: neu mittig oder Mitte behalten)} – Format der Arbeitsfläche, gilt auch für Drucken und PDF", always, |s, p| {
            let mut ps = s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
            let was = (ps.paper.clone(), ps.orientation, ps.custom, ps.canvas);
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
            // anderes Papier oder andere Ausrichtung: fixiertes Blatt neu mittig um die Map legen. Wer
            // dasselbe noch einmal wählt, ändert nichts
            if was != (ps.paper.clone(), ps.orientation, ps.custom, ps.canvas) && ps.on_change == crate::page::OnChange::Center {
                ps.pin = None;
            }
            if let Some(m) = num("margin") {
                ps.margin_mm = m.clamp(0.0, 40.0);
                ps.sides = None;
            }
            crate::page::look_params(&mut ps, p)?;
            if let Some(v) = p.get("color") {
                s.map.style.background = match v.as_str() {
                    Some(c) => Some(crate::theme::valid_color(c).ok_or("Farbe als #rrggbb oder none")?),
                    None => None,
                };
            }
            if let Some(f) = p.get("fitOne").and_then(Json::as_bool) {
                ps.fit_one = f;
                ps.fit_width &= !f;
            }
            if let Some(f) = p.get("fitWidth").and_then(Json::as_bool) {
                ps.fit_width = f;
                ps.fit_one &= !f;
            }
            let scale = match p.get("scale") {
                Some(Json::String(t)) => Some(crate::page::parse_scale(t).map(|f| f * 100.0).ok_or_else(|| format!("Maßstab „{t}“ nicht lesbar (z. B. 1:2 oder 2:1)"))?),
                _ => num("scale"),
            };
            if let Some(z) = scale {
                ps.scale_pct = z.clamp(10.0, 400.0);
                (ps.fit_one, ps.fit_width) = (false, false);
            }
            for (key, slots) in [("header", &mut ps.header), ("footer", &mut ps.footer)] {
                for (slot, v) in slots.iter_mut().zip(p.get(key).and_then(Json::as_array).into_iter().flatten()) {
                    *slot = v.as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(200).collect();
                }
            }
            // Maßstab, Ränder und Schriftkopf gelten fürs Blatt: dann auch das Blatt zeigen
            let margins = p.get("margin").is_some() || p.get("margins").is_some();
            if margins || scale.is_some() || p.get("fitOne").is_some() || p.get("fitWidth").is_some() || (p.get("header").is_some() && ps.has_header()) || (p.get("footer").is_some() && ps.has_footer()) {
                ps.canvas = true;
            }
            crate::sheet::paper_params(&mut ps, p)?;
            if let Some(f) = p.get("canvas").and_then(Json::as_bool) {
                ps.canvas = f;
            }
            if let Some(f) = p.get("fixed").and_then(Json::as_bool) {
                ps.fixed = f;
                ps.pin = None;
            }
            if let Some(v) = str_param(p, "overflow") {
                ps.overflow = crate::page::Overflow::parse(v).ok_or_else(|| format!("unbekanntes Verhalten „{v}“ (add, stay, follow)"))?;
            }
            if let Some(v) = str_param(p, "onChange") {
                ps.on_change = crate::page::OnChange::parse(v).ok_or_else(|| format!("unbekanntes Verhalten „{v}“ (center, keep)"))?;
            }
            if p.get("realign").and_then(Json::as_bool) == Some(true) {
                ps.pin = None;
            }
            s.map.style.page = Some(ps.encode());
            Ok(json!({"page": ps.encode(), "canvas": ps.canvas, "label": ps.label()}))
        }),
        cmd!("style.design", "Design", ["Design", "Design"], None, "{name: Designname oder Nummer (inspect.designs)} – Designvorlage: Form, Füllung, Rand, Textfarbe und Linie je Ebene samt Farbschema; die kreativen bringen Hintergrund (Muster „design“) und Schrift mit", always, |s, p| {
            let name = str_param(p, "name").ok_or("`name` fehlt")?;
            let d = crate::edraw::design_named(name).ok_or_else(|| format!("unbekanntes Design „{name}“"))?;
            let st = &mut s.map.style;
            st.set_design(d);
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
        cmd!("node.sortChildren", "Sortieren A–Z", ["Start", "Anordnen"], None, "{id|path|find?, desc?: bool (Z–A), ids?: [id|path] (nur diese Unterpunkte, an ihren Stellen)} – Unterpunkte alphabetisch ordnen: Zahlen nach ihrem Wert, Umlaute beim Grundbuchstaben", always, |s, p| {
            let id = s.target(p)?;
            let desc = p.get("desc").and_then(Json::as_bool).unwrap_or(false);
            match p.get("ids").and_then(Json::as_array) {
                Some(list) => {
                    let only = list.iter().map(|v| s.node_ref(Some(v))).collect::<Result<Vec<_>>>()?;
                    if only.iter().any(|&i| s.map.nodes[i].parent != Some(id)) {
                        return Err("ids: nur Unterpunkte dieses Themas".into());
                    }
                    s.map.sort_some(id, &only, desc);
                }
                None => s.map.sort_children(id, desc),
            }
            Ok(json!({}))
        }),
        cmd!("layout.direction", "Äste ausrichten", ["Gestalten", "Anordnung"], None, "{dir: both|right|left|vertical|down|up} – Äste links/rechts bzw. oben/unten ausrichten; Fischgräte: left = Kopf rechts, right = Kopf links, down = Kopf oben, up = Kopf unten. Eine andere Anordnung hebt freie Lagen und gebogene Äste auf", always, |s, p| {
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
        cmd!("edit.replace", "Ersetzen", ["Start", "Suchen"], Some("Cmd+H"), "{find: string, replace: string, all?: bool, matchCase?: bool (ohne übernimmt ein klein geschriebener Ersatz die Schreibweise der Fundstelle: Haus → Hof, HAUS → HOF), wholeWord?: bool (nur ganze Wörter), regex?: bool (find ist ein regulärer Ausdruck, $1 in replace setzt die erste Klammer ein, \\n einen Zeilenumbruch), notes?: bool (auch in Notizen), allPages?: bool (mit all: alle Seiten der Datei statt nur der offenen)} – ändert Text, Tabelle, Callout, Zusammenfassung und die Beschriftung der Beziehungen; gesperrte Themen bleiben unverändert (locked: ihre Kennungen auf der offenen Seite); mit allPages dazu pages: [{page (0-basiert), replaced, locked}]", always, |s, p| {
            let find = str_param(p, "find").filter(|f| !f.is_empty()).ok_or("`find` fehlt")?.to_string();
            let rep = str_param(p, "replace").unwrap_or("").to_string();
            let all = p.get("all").and_then(Json::as_bool).unwrap_or(true);
            let on = |key: &str| p.get(key).and_then(Json::as_bool).unwrap_or(false);
            let how = Matching { case: on("matchCase"), word: on("wholeWord"), pattern: on("regex") };
            crate::matching::check(&find, how)?;
            let notes = on("notes");
            let replace_in = |t: &str| replace(t, &find, &rep, all, how);
            let everywhere = all && on("allPages");
            let mut count = 0;
            // gesperrte Treffer bleiben unverändert und werden gemeldet; je Seite, was dort geschah
            let (mut locked, mut pages) = (Vec::new(), Vec::new());
            let (here, sel) = (s.map.page_range(false).start, s.sel);
            for j in s.map.page_range(everywhere) {
                let Some(m) = s.map.page_mut(j) else { continue };
                let (mut done, mut shut) = (0, Vec::new());
                for id in if all { m.preorder() } else { vec![sel] } {
                    if !m.written(id, notes).into_iter().any(|t| replace_in(t).is_some()) {
                        continue;
                    }
                    if m.nodes[id].locked() {
                        shut.push(id);
                        continue;
                    }
                    for t in m.written_mut(id, notes) {
                        if let Some((new, k)) = replace_in(t) {
                            *t = new;
                            done += k;
                            // einzeln ersetzt wird nur die erste Fundstelle
                            if !all {
                                break;
                            }
                        }
                    }
                }
                count += done;
                if done > 0 || !shut.is_empty() {
                    pages.push(json!({"page": j, "replaced": done, "locked": shut}));
                }
                if j == here {
                    locked = shut;
                }
            }
            if count == 0 {
                return Err(match (pages.is_empty(), all, everywhere) {
                    (false, ..) => LOCKED,
                    (true, true, true) => "der gesuchte Text kommt auf keiner Seite vor",
                    (true, true, false) => "der gesuchte Text kommt in der Map nicht vor",
                    (true, false, _) => "der gesuchte Text steht nicht im ausgewählten Punkt",
                }
                .into());
            }
            Ok(if everywhere { json!({"replaced": count, "locked": locked, "pages": pages}) } else { json!({"replaced": count, "locked": locked}) })
        }),
        CommandSpec {
            id: "file.import",
            label: "Importieren",
            menu: &["Datei"],
            shortcut: None,
            params: "{path: string} – .mm, .emmx, .xmind, .mmap, .itmz, .smmx, .mindnode, .mup, .opml, .md, .txt, .km, .json, .html, .docx, .pdf (Lesezeichen)",
            enabled: always,
            run: |s, p| {
                let path = str_param(p, "path").ok_or("`path` fehlt")?;
                let map = crate::import::import_file(std::path::Path::new(path))?;
                *s = Session::new(map);
                if path.to_lowercase().ends_with(".mm") {
                    s.path = Some(path.into());
                    s.remember_disk();
                } else {
                    s.came_from = std::path::Path::new(path).parent().map(PathBuf::from);
                }
                Ok(json!({"nodes": s.map.count()}))
            },
            undoable: false,
        },
        // ----- Abfragen -----
        cmd!(query "inspect.find", "Suchen", ["Start", "Suchen"], Some("Cmd+F"), "{query: string}", always, |s, p| {
            let q = str_param(p, "query").unwrap_or("");
            let hits: Vec<Json> = s.map.find(q).into_iter().map(|i| s.node_json(i, false)).collect();
            Ok(json!({"hits": hits}))
        }),
        cmd!(query "inspect.designs", "Designs", [], None, "{} – alle Designvorlagen", always, |_, _| {
            Ok(json!(crate::theme::designs().iter().map(|d| json!({"name": d.name, "group": d.group, "id": d.edraw, "palette": crate::edraw::design(d.edraw).and_then(|e| crate::edraw::palette(e.palette)).map(|p| p.name), "rainbow": d.rainbow})).collect::<Vec<_>>()))
        }),
        cmd!(query "inspect.palettes", "Farbschemata", [], None, "{} – alle Farbschemata (für style.palette)", always, |_, _| {
            Ok(json!(crate::edraw::palettes().iter().map(|p| json!({"name": p.name, "group": crate::design_groups::palette_group(p.id), "id": p.id, "colors": p.acc.iter().map(|c| format!("#{c:06x}")).collect::<Vec<_>>()})).collect::<Vec<_>>()))
        }),
        cmd!(query "node.openLink", "Link öffnen", [], None, "{id|path|find?} – Ziel des Links: {kind: topic|url|file, target, page? (0-basiert) und path? bei einem Punkt, exists?}; die App öffnet es, Kommandozeile und MCP geben es zurück", always, |s, p| {
            use crate::links::{resolve, LinkTarget};
            let id = s.target(p)?;
            let link = s.map.nodes[id].link.clone().ok_or("der Punkt hat keinen Link")?;
            Ok(match resolve(&link, s.folder().as_deref()).ok_or("der Link ist leer")? {
                LinkTarget::Topic(uid) => {
                    let (page, t) = s.map.topic_by_uid(&uid).ok_or("der verlinkte Punkt ist nicht mehr in der Map")?;
                    json!({"kind": "topic", "target": t, "page": page, "path": s.map.page(page).map(|m| m.path_of(t))})
                }
                LinkTarget::Url(u) => json!({"kind": "url", "target": u}),
                LinkTarget::File(f) => json!({"kind": "file", "target": f.to_string_lossy(), "exists": f.exists()}),
            })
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
        cmd!(query "inspect.page", "Papierformat lesen", [], None, "{} – Papier, Ausrichtung, Ränder, Farbe, Maßstab, Rahmen, Schriftkopf mit allen Feldern und Hilfslinien (Namen wie bei style.paper; paper ist none, solange die Arbeitsfläche kein Blatt zeigt, gedruckt wird auf printPaper); Raster: inspect.grid", always, |s, _| {
            let ps = s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
            let mut v = ps.describe();
            v["color"] = json!(s.map.style.background);
            Ok(v)
        }),
        cmd!(query "inspect.fonts", "Schriften", [], None, "{installed?: bool (auch die auf diesem Rechner installierten)} – alle mitgelieferten Schriftarten", always, |_, p| {
            #[allow(unused_mut)]
            let mut all: Vec<Json> = crate::fonts::FONTS.iter().map(|f| json!({"name": f.0, "group": f.1})).collect();
            #[cfg(not(target_arch = "wasm32"))]
            if p.get("installed").and_then(Json::as_bool) == Some(true) {
                all.extend(crate::fonts::system().iter().map(|f| json!({"name": f.name, "group": "Auf diesem Computer"})));
            }
            #[cfg(target_arch = "wasm32")]
            let _ = p;
            Ok(json!(all))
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
        cmd!(query "inspect.commands", "Befehle auflisten", [], None, "{id|path|find?} – enabled: ob der Befehl für diesen Punkt gerade geht (ohne Angabe: für die Auswahl), disabled_reason: warum nicht", always, |s, p| {
            Ok(serde_json::to_value(s.commands(s.target(p)?)).unwrap_or(Json::Null))
        }),
    ]
}
