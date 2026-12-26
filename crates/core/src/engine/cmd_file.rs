//! Befehle für Datei und Einfügen (freie Themen, Beziehungen, Umrandung, Zusammenfassung).

use super::*;

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        // ----- Datei -----
        CommandSpec {
            id: "file.new",
            label: "Neu",
            menu: &["Datei"],
            shortcut: Some("Cmd+N"),
            params: "{title?: string, template?: Nummer der Vorlage (0 = leer, siehe Datei › Neu), own?: Name einer eigenen Vorlage (template.save), sheet?: bool (Standard-Normblatt aus der Verwaltung einsetzen, Vorgabe true), grid?: bool (eigenes Standardraster einsetzen, Vorgabe true), defaults?: bool (nur leere Vorlage: eigenes Standarddesign und Punktformat einsetzen, Vorgabe true)}",
            enabled: always,
            run: |s, p| {
                let t = p.get("template").and_then(Json::as_u64).unwrap_or(0) as usize;
                if t >= crate::templates::TEMPLATES.len() {
                    return Err(format!("Vorlage {t} gibt es nicht (0–{})", crate::templates::TEMPLATES.len() - 1));
                }
                let own = str_param(p, "own");
                let mut map = match own {
                    Some(name) => crate::templates::own::load(&crate::templates::own::dir().ok_or("der Datenordner ist nicht bekannt")?, name)?,
                    None => crate::templates::template(t),
                };
                // eigenes Design und Punktformat (style.setDefault, format.setDefault)
                if t == 0 && own.is_none() && p.get("defaults").and_then(Json::as_bool).unwrap_or(true) {
                    crate::standard::apply(&mut map, &crate::standard::load());
                }
                if let Some(t) = str_param(p, "title") {
                    map.nodes[map.root].text = t.into();
                }
                *s = Session::new(map);
                // eigenes Raster für neue Maps (grid.setDefault)
                if p.get("grid").and_then(Json::as_bool).unwrap_or(own.is_none()) {
                    if let Some(g) = crate::grid::standard::file().and_then(|f| crate::grid::standard::load(&f)) {
                        crate::grid::standard::apply(&mut s.map, &g);
                    }
                }
                // Standard-Normblatt aus der Verwaltung (gleich in App, CLI und MCP)
                if p.get("sheet").and_then(Json::as_bool).unwrap_or(own.is_none()) {
                    let dir = crate::sheet::library_dir();
                    if let Some(t) = dir.as_deref().and_then(crate::sheet::default_template).and_then(|id| crate::sheet::find_template(dir.as_deref(), &id)) {
                        crate::sheet::apply_template(s, &t, &Json::Null);
                        return Ok(json!({"sheet": t.id}));
                    }
                }
                Ok(json!({}))
            },
            undoable: false,
        },
        CommandSpec {
            id: "file.open",
            label: "Öffnen",
            menu: &["Datei"],
            shortcut: Some("Cmd+O"),
            params: "{path: string, password?: string (bei geschützten Dateien)}",
            enabled: always,
            run: |s, p| {
                let Some(path) = str_param(p, "path") else {
                    s.ui_requests.push(UiRequest::Dialog("open"));
                    return Ok(json!({}));
                };
                *s = Session::open_with(path, str_param(p, "password"))?;
                Ok(json!({"nodes": s.map.count()}))
            },
            undoable: false,
        },
        CommandSpec {
            id: "file.save",
            label: "Speichern",
            menu: &["Datei"],
            shortcut: Some("Cmd+S"),
            params: "{merge?: bool, overwrite?: bool} – hat jemand die Datei seit dem Öffnen geändert, wird nur mit merge (beide Fassungen zusammenführen, siehe file.mergeVersions) oder overwrite (fremde Änderungen gehen verloren) gespeichert; ist sie verschoben oder gelöscht, nur mit overwrite",
            enabled: always,
            run: |s, p| {
                let Some(path) = s.path.clone() else {
                    s.ui_requests.push(UiRequest::Dialog("saveAs"));
                    return Ok(json!({}));
                };
                if p.get("overwrite").and_then(Json::as_bool) == Some(true) {
                    s.save_over(path)?;
                } else {
                    let merge = p.get("merge").and_then(Json::as_bool) == Some(true);
                    match s.save_to(path.clone()) {
                        Err(e) if merge && e == super::CHANGED_ON_DISK => {
                            let r = s.merge_from_disk()?;
                            s.save_to(path)?;
                            return Ok(json!({"path": s.path.as_ref().map(|p| p.display().to_string()), "merged": r.told()}));
                        }
                        other => other?,
                    }
                }
                Ok(json!({"path": s.path.as_ref().map(|p| p.display().to_string())}))
            },
            undoable: false,
        },
        CommandSpec {
            id: "file.saveAs",
            label: "Speichern unter",
            menu: &["Datei"],
            shortcut: Some("Cmd+Shift+S"),
            params: "{path: string, overwrite?: bool (eine vorhandene andere Datei ersetzen)}",
            enabled: always,
            run: |s, p| {
                let Some(path) = str_param(p, "path") else {
                    s.ui_requests.push(UiRequest::Dialog("saveAs"));
                    return Ok(json!({}));
                };
                let mut path = PathBuf::from(path);
                if path.extension().is_none() {
                    path.set_extension("mm");
                }
                if p.get("overwrite").and_then(Json::as_bool) == Some(true) {
                    s.save_over(path)?;
                } else {
                    let own = s.path.as_deref().is_some_and(|o| super::session::same_file(o, &path));
                    if !own && path.exists() {
                        return Err(format!("{} gibt es schon – mit `overwrite: true` ersetzen", path.display()));
                    }
                    s.save_to(path)?;
                }
                Ok(json!({"path": s.path.as_ref().map(|p| p.display().to_string())}))
            },
            undoable: false,
        },
        CommandSpec {
            id: "file.protect",
            label: "Mit Kennwort schützen",
            menu: &["Datei"],
            shortcut: None,
            params: "{password?: string, remove?: bool} – verschlüsselt die Datei beim nächsten Speichern (Argon2id + XChaCha20-Poly1305); remove: Schutz aufheben; ohne Angaben fragt die Oberfläche",
            enabled: always,
            run: |s, p| {
                if p.get("remove").and_then(Json::as_bool).unwrap_or(false) {
                    if s.password.take().is_some() {
                        s.dirty = true;
                    }
                    return Ok(json!({"protected": false}));
                }
                let Some(pw) = str_param(p, "password") else {
                    s.ui_requests.push(UiRequest::Dialog("password"));
                    return Ok(json!({"protected": s.password.is_some()}));
                };
                if pw.is_empty() {
                    return Err("Das Kennwort darf nicht leer sein – zum Aufheben `remove: true`".into());
                }
                s.password = Some(pw.to_string());
                s.dirty = true;
                Ok(json!({"protected": true}))
            },
            undoable: false,
        },
        CommandSpec {
            id: "file.export",
            label: "Exportieren",
            menu: &["Datei"],
            shortcut: None,
            params: "{format?: (sonst nach Endung von path) md|opml|html|mm|txt|docx|xlsx|pptx|xmind|mmap|json|km|ics|csv|enex|png|jpg|bmp|tiff|webp|gif|svg|pdf|eps|ps, path?: string, pages?: current|all|[1, 3] (Standard current; Bilder und SVG bei all: eine Datei je Seite mit -1, -2 … im Namen), overwrite?: bool (vorhandene nummerierte Dateien ersetzen), view?: all|map|gantt|outline|kanban|brainstorm|slides|details oder eine Liste davon (gezeichnete Ansicht; all = alle Ansichten nacheinander mit allen Seiten und aufgeklappten Ästen; details = Notizen, Kommentare, Links und Anhänge im Wortlaut; bei Dokumenten beschränkt gantt auf Aufgaben mit Datum), branches?: [Punkte] (nur diese Äste, ein einzelner als eigene Map), levels?: Zahl der Ebenen, unfold?: bool (eingeklappte Äste aufklappen), omit?: [notes|comments|tasks|tags|links|attachments|icons|images|callouts|relations], from?/to?: Datum und timeline?: [today|year|weeks] für das Gantt-Diagramm, gantt?: {scale?: fit|days|weeks|months (Zeitskala), critical?: bool (kritischer Pfad), baseline?: bool (festgehaltener Plan), overdue?: bool (Überfälliges rot), weekLabel?: bool („KW“ vor der Wochenzahl), summary?: none|line|slim|bold (Sammelbalken), summaryGrey?: bool, summaryProgress?: bool} für das gezeichnete Diagramm (Standard wie in der App eingestellt), onSheet?: bool (Bilder als ganzes Blatt mit Papierformat, Rahmen und Schriftkopf aus style.paper; PDF immer), sheets?: all|odd|even|\"1-3, 5\" (nur diese Blätter), perSheet?: 1|2|4|6|8|9|16 (Seiten je Blatt), sameSetup?: bool (Seiteneinrichtung der aktuellen Seite für alle Seiten), paper?: light|dark (Mindmap ohne Designvorlage auf hellem oder dunklem Papier; Standard wie die Arbeitsfläche, ohne App hell; Designvorlagen sehen immer gleich aus), markup?: all|none|original (offene Änderungen der Nachverfolgung: gezeichnete Mindmap mit Markierungen, Ergebnis wie nach dem Annehmen (Standard) oder Stand davor; .mm behält sie immer)} – nie die geöffnete Datei selbst; ohne path kommt der Inhalt zurück (nur Textformate)",
            enabled: always,
            run: |s, p| {
                // ohne Angabe gilt die Endung des Ziels, sonst stünde Markdown in einer .html oder .pdf
                let ending = str_param(p, "path").map(std::path::Path::new).and_then(|p| p.extension()).map(|e| e.to_string_lossy().into_owned());
                let fmt = norm_format(str_param(p, "format").or(ending.as_deref()).unwrap_or("md"));
                let sel = export::Selection::from_params(s, p, export::Scope::Current)?;
                let path = str_param(p, "path");
                let parts = export_parts(s, &fmt, &sel)?;
                let text = is_text(&fmt);
                let Some(path) = path else {
                    return match parts.as_slice() {
                        [one] if text => Ok(json!({"content": String::from_utf8_lossy(one)})),
                        _ if text => Ok(json!({"content": parts.iter().map(|b| String::from_utf8_lossy(b).into_owned()).collect::<Vec<_>>()})),
                        _ => Err("`path` fehlt (Binärformat)".into()),
                    };
                };
                let mode = if p.get("overwrite").and_then(Json::as_bool) == Some(true) { export::Overwrite::All } else { export::Overwrite::Chosen };
                let written = write_parts(s, &parts, std::path::Path::new(path), mode, &[], &Default::default())?;
                let bytes: usize = parts.iter().map(Vec::len).sum();
                if let [one] = written.as_slice() {
                    Ok(json!({"path": one.display().to_string(), "bytes": bytes}))
                } else {
                    Ok(json!({"paths": written.iter().map(|w| w.display().to_string()).collect::<Vec<_>>(), "bytes": bytes}))
                }
            },
            undoable: false,
        },
        // ----- Einfügen: freie Themen, Beziehungen, Umrandung, Zusammenfassung -----
        cmd!("node.addFloating", "Freies Thema", ["Einfügen", "Thema"], None, "{text?: string, x?: number, y?: number} – Lage relativ zur Mitte", always, |s, p| {
            let root = s.map.root;
            let n = s.map.nodes[root].children.iter().filter(|&&c| s.map.nodes[c].free.is_some()).count() as f64;
            let x = coord(p, "x", 260.0 + 40.0 * n);
            let y = coord(p, "y", -220.0 - 60.0 * n);
            let id = s.map.add_child(root, str_param(p, "text").unwrap_or(""));
            s.map.nodes[id].free = Some((x, y));
            s.sel = id;
            Ok(json!({"id": id}))
        }),
        cmd!("node.float", "Als freies Thema lösen", [], None, "{id|path|find?, x: number, y: number}", not_root, |s, p| {
            let id = s.target(p)?;
            let root = s.map.root;
            let x = coord(p, "x", 250.0);
            let y = coord(p, "y", -200.0);
            if s.map.nodes[id].parent != Some(root) && !s.map.reparent(id, root) {
                return Err("nicht möglich".into());
            }
            // die Lage ist jetzt fest: eine frühere Verschiebung käme sonst noch dazu
            s.map.nodes[id].offset = None;
            s.map.nodes[id].free = Some((x, y));
            Ok(json!({}))
        }),
        cmd!("node.move", "Frei verschieben", [], None, "{id|path|find?, ids?: [id|path], dx: number, dy: number, avoid?: bool} – verschiebt den Punkt samt Unterpunkten frei (relativ), mit ids mehrere gemeinsam; avoid: wie beim Ziehen in der App nie auf andere Themen, Sprechblasen und Zusammenfassungen: davor anhalten und entlanggleiten, dahinter weiter, wenn dort Platz ist (Größen geschätzt); gibt den ausgeführten Versatz zurück. Beim zentralen Thema bewegt sich nur das Thema, die Äste bleiben (ganze Map: map.move)", always, |s, p| {
            let ids = topmost(&s.map, &crate::more::ids_param(s, p)?);
            let mut dx = coord(p, "dx", 0.0);
            let mut dy = coord(p, "dy", 0.0);
            if ids.iter().any(|&i| s.map.nodes[i].locked()) {
                return Err(LOCKED.into());
            }
            if ids.contains(&s.map.root) && !s.map.style.layout.center_moves_alone() {
                // Mitte ist fester Teil der Zeichnung (Achse, Tabelle, Ringe): die ganze Map bewegt sich
                s.map.move_all((dx, dy));
                return Ok(json!({"dx": dx, "dy": dy, "map": true}));
            }
            if p.get("avoid").and_then(Json::as_bool) == Some(true) {
                (dx, dy) = avoid_move(&s.map, &ids, (dx, dy));
            }
            for id in ids {
                let n = &mut s.map.nodes[id];
                if let Some((x, y)) = n.free {
                    n.free = Some(((x + dx).clamp(-COORD_MAX, COORD_MAX), (y + dy).clamp(-COORD_MAX, COORD_MAX)));
                } else {
                    let (x, y) = n.offset.unwrap_or((0.0, 0.0));
                    let (nx, ny) = ((x + dx).clamp(-COORD_MAX, COORD_MAX), (y + dy).clamp(-COORD_MAX, COORD_MAX));
                    n.offset = if nx.abs() < 0.5 && ny.abs() < 0.5 { None } else { Some((nx, ny)) };
                }
            }
            Ok(json!({"dx": dx, "dy": dy}))
        }),
        cmd!("map.move", "Map verschieben", [], None, "{dx: number, dy: number} – verschiebt die ganze Map (alle Punkte) auf der Arbeitsfläche; Blatt und Raster bleiben liegen", always, |s, p| {
            let (dx, dy) = (coord(p, "dx", 0.0), coord(p, "dy", 0.0));
            s.map.move_all((dx, dy));
            let (x, y) = s.map.shift();
            Ok(json!({"x": x, "y": y}))
        }),
        cmd!("node.resetPosition", "Lage zurücksetzen", ["Gestalten", "Anordnung"], None, "{id|path|find?, all?: bool, only?: bool} – hebt freie Verschiebungen auf (Teilbaum oder ganze Map; only: nur dieser Punkt); beim zentralen Thema auch die Verschiebung der ganzen Map", always, |s, p| {
            let all = p.get("all").and_then(Json::as_bool).unwrap_or(false);
            let start = if all { s.map.root } else { s.target(p)? };
            let mut count = 0;
            if start == s.map.root && s.map.shift() != (0.0, 0.0) {
                s.map.set_shift((0.0, 0.0));
                count += 1;
            }
            if !all && p.get("only").and_then(Json::as_bool) == Some(true) {
                count += usize::from(s.map.nodes[start].offset.take().is_some());
                return Ok(json!({"reset": count}));
            }
            let mut stack = vec![start];
            while let Some(id) = stack.pop() {
                if s.map.nodes[id].offset.take().is_some() {
                    count += 1;
                }
                stack.extend(s.map.nodes[id].children.iter().copied());
            }
            Ok(json!({"reset": count}))
        }),
        cmd!("node.bend", "Ast biegen", [], None, "{id|path|find?, bend: [[x1, y1], [x2, y2]]|null} – Ziehpunkte der Linie zum Elternpunkt relativ zu ihrem Anfang bzw. Ende; null = automatische Führung", not_root, |s, p| {
            let id = s.target(p)?;
            s.map.nodes[id].bend = bend_param(p, "bend")?;
            Ok(json!({}))
        }),
        cmd!("line.reset", "Linienform zurücksetzen", ["Gestalten", "Anordnung"], None, "{id|path|find?, all?: bool} – hebt von Hand gebogene Äste (Teilbaum oder ganze Map) und Beziehungen auf", always, |s, p| {
            let all = p.get("all").and_then(Json::as_bool).unwrap_or(false);
            let start = if all { s.map.root } else { s.target(p)? };
            let mut stack = vec![start];
            let mut inside = Vec::new();
            let mut count = 0;
            while let Some(id) = stack.pop() {
                if s.map.nodes[id].bend.take().is_some() {
                    count += 1;
                }
                inside.push(id);
                stack.extend(s.map.nodes[id].children.iter().copied());
            }
            for a in s.map.arrows.iter_mut().filter(|a| all || inside.contains(&a.from) || inside.contains(&a.to)) {
                if a.bend.take().is_some() {
                    count += 1;
                }
            }
            Ok(json!({"reset": count}))
        }),
        cmd!("node.attach", "Freies Thema anhängen", [], None, "{id|path|find?}", always, |s, p| {
            let id = s.target(p)?;
            s.map.nodes[id].free = None;
            Ok(json!({}))
        }),
        cmd!("arrow.add", "Beziehung", ["Einfügen", "Beziehung"], None, "{from: id|path, to: id|path, label?: string}", always, |s, p| {
            let from = if p.get("from").is_some() { s.node_ref(p.get("from"))? } else { s.sel };
            let to = s.node_ref(p.get("to")).map_err(|e| format!("to: {e}"))?;
            if from == to || !s.map.nodes[from].alive || !s.map.nodes[to].alive {
                return Err("ungültige Punkte".into());
            }
            s.map.arrows.push(Arrow { from, to, label: str_param(p, "label").unwrap_or("").into(), color: None, bend: None, look: None });
            Ok(json!({"index": s.map.arrows.len() - 1}))
        }),
        cmd!("arrow.set", "Beziehung ändern", [], None, "{index: number, label?: string, color?: \"#rrggbb\"|null, bend?: [[x1, y1], [x2, y2]]|null (Ziehpunkte relativ zur Mitte von Anfangs- und Zielpunkt; null = automatisch), from?: Punkt, to?: Punkt (Linie an einen anderen Punkt hängen)}", always, |s, p| {
            let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt")? as usize;
            let bend = if p.get("bend").is_some() { Some(bend_param(p, "bend")?) } else { None };
            let from = p.get("from").map(|v| s.node_ref(Some(v))).transpose()?;
            let to = p.get("to").map(|v| s.node_ref(Some(v))).transpose()?;
            if let Some(a) = s.map.arrows.get(i) {
                let (f, t) = (from.unwrap_or(a.from), to.unwrap_or(a.to));
                if f == t {
                    return Err("Anfang und Ende einer Beziehung müssen verschiedene Punkte sein".into());
                }
            }
            let a = s.map.arrows.get_mut(i).ok_or("keine solche Beziehung")?;
            if let Some(b) = bend {
                a.bend = b;
            }
            if from.is_some_and(|f| f != a.from) || to.is_some_and(|t| t != a.to) {
                // umgehängt: die alte Biegung passt nicht mehr
                a.from = from.unwrap_or(a.from);
                a.to = to.unwrap_or(a.to);
                if bend.is_none() {
                    a.bend = None;
                }
            }
            if let Some(l) = str_param(p, "label") {
                a.label = l.into();
            }
            if p.get("color").is_some() {
                a.color = color_param(p, "color")?;
            }
            Ok(json!({}))
        }),
        cmd!("arrow.remove", "Beziehung löschen", [], None, "{index: number}", always, |s, p| {
            let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt")? as usize;
            if i >= s.map.arrows.len() {
                return Err("keine solche Beziehung".into());
            }
            s.map.arrows.remove(i);
            Ok(json!({}))
        }),
        cmd!("node.boundary", "Umrandung", ["Einfügen", "Umrandung"], None, "{id|path|find?, color?: \"#rrggbb\"|null} – ohne color umschalten", always, |s, p| {
            let id = s.target(p)?;
            let n = &mut s.map.nodes[id];
            n.boundary = match p.get("color") {
                Some(Json::String(_)) => color_param(p, "color")?,
                Some(Json::Null) => None,
                _ => if n.boundary.is_some() { None } else { Some("#9ad7d3".into()) },
            };
            Ok(json!({"boundary": n.boundary}))
        }),
        cmd!("node.summary", "Zusammenfassung", ["Einfügen", "Zusammenfassung"], None, "{id|path|find?, text?: string|null} – fasst die Unterpunkte zusammen", always, |s, p| {
            let id = s.target(p)?;
            if s.map.nodes[id].children.is_empty() {
                return Err("der Punkt hat keine Unterpunkte".into());
            }
            s.map.nodes[id].summary = match p.get("text") {
                Some(Json::String(t)) if !t.trim().is_empty() => Some(t.clone()),
                Some(Json::Null) => None,
                Some(_) => None,
                None => if s.map.nodes[id].summary.is_some() { None } else { Some("Zusammenfassung".into()) },
            };
            Ok(json!({}))
        }),
    ]
}
