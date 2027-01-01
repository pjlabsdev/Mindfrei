//! Befehle für Datei: Austausch, Versionen, Anhänge.

use super::*;

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
    // ----- Datei -----
    cmd!("file.merge", "Dateien zusammenführen", ["Datei"], None, "{path: Datei (jedes lesbare Format), as?: branch|pages} – als Hauptast oder als weitere Seiten einfügen", always, |s, p| {
        let path = str_param(p, "path").ok_or("`path` fehlt")?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let other = crate::import::import_file(std::path::Path::new(path))?;
            match str_param(p, "as").unwrap_or("branch") {
                "pages" => {
                    // Seiten in Dateireihenfolge, die aktuelle an ihrem Platz, mit ihren Namen
                    let titles = other.page_titles();
                    let mut o = other;
                    let mut all: Vec<Map> = std::mem::take(&mut o.pages).into_iter().map(|pg| pg.map).collect();
                    let at = o.page_index.min(all.len());
                    all.insert(at, o);
                    let n = all.len();
                    // dieselbe Mindmap noch einmal, etwa eine Kopie der Datei: Ihre Seiten sind eigene
                    let here = crate::compare::pages(&s.map);
                    let twice = all.iter().any(|m| {
                        let uid = &m.nodes[m.root].uid;
                        !uid.is_empty() && here.iter().any(|h| h.nodes[h.root].uid == *uid)
                    });
                    if twice {
                        crate::merge::make_all_own(&mut all);
                    }
                    for (k, mut m) in all.into_iter().enumerate() {
                        m.pages.clear();
                        m.page_title.clear();
                        m.page_index = 0;
                        let title = titles.get(k).cloned().unwrap_or_else(|| m.nodes[m.root].text.clone());
                        s.map.pages.push(crate::model::Page { title, map: m });
                    }
                    Ok(json!({"pages": n}))
                }
                "branch" => {
                    let root = s.map.root;
                    let mut first = other;
                    first.pages.clear();
                    let id = graft(&mut s.map, root, &first, None);
                    s.sel = id;
                    Ok(json!({"id": id}))
                }
                a => Err(format!("unbekannte Art „{a}“ (branch, pages)")),
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = path;
            Err("geht hier nicht".into())
        }
    }),
    cmd!(query "file.exportBranch", "Ast exportieren", ["Datei"], None, "{id|branch|find?: Ast (branch = Pfad wie „2/1“), format und weitere Angaben wie file.export, path?: Zieldatei} – nur dieser Ast als eigene Map", always, |s, p| {
        let id = match p.get("branch") {
            Some(b) => s.node_ref(Some(b)).map_err(|e| format!("branch: {e}"))?,
            None => {
                let mut t = p.clone();
                if let Some(o) = t.as_object_mut() {
                    o.remove("path");
                }
                s.target(&t)?
            }
        };
        let mut q = p.clone();
        if let Some(o) = q.as_object_mut() {
            o.remove("id");
            o.remove("find");
            o.remove("branch");
            o.insert("pages".into(), json!("current"));
            o.insert("branches".into(), json!([id]));
        }
        s.execute("file.export", q)
    }),
    cmd!(query "file.versions", "Versionen", ["Datei"], None, "{} – Sicherungen der gespeicherten Datei (älteste zuerst)", always, |s, _| {
        let path = s.path.clone().ok_or("die Map ist noch nicht gespeichert")?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            Ok(json!({"dir": versions_dir(&path).display().to_string(), "versions": list_versions(&path)}))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = path;
            Ok(json!({"versions": []}))
        }
    }),
    cmd!(query "file.backup", "Version sichern", ["Datei"], None, "{keep?: Anzahl (Standard 50)} – Kopie der gespeicherten Datei (im Datenordner der App bzw. im Ordner <Datei>.versionen)", always, |s, p| {
        let path = s.path.clone().ok_or("die Map ist noch nicht gespeichert")?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let keep = p.get("keep").and_then(Json::as_u64).unwrap_or(50).clamp(1, 10_000) as usize;
            let t = backup(&path, keep)?;
            Ok(json!({"path": t.display().to_string()}))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (path, p);
            Err("geht hier nicht".into())
        }
    }),
    cmd!("file.restoreVersion", "Version wiederherstellen", ["Datei"], None, "{name: Version aus file.versions} – lädt die Sicherung in die offene Map (rückgängig machbar)", always, |s, p| {
        let path = s.path.clone().ok_or("die Map ist noch nicht gespeichert")?;
        let name = str_param(p, "name").ok_or("`name` fehlt")?;
        if name.contains(['/', '\\']) || name.contains("..") {
            return Err("ungültiger Name".into());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let file = versions_dir(&path).join(name);
            // Sicherungen geschützter Maps sind verschlüsselt wie die Datei selbst
            let data = crate::disk::read(&file).map_err(|e| crate::disk::failed(&file, &e))?;
            let m = Session::from_bytes(&data, s.password.as_deref())?.map;
            // steht in beiden dasselbe, gibt es nichts wiederherzustellen
            if crate::mm::write(&m) != crate::mm::write(&s.map) {
                s.map = m;
                s.sel = s.map.root;
            }
            Ok(json!({"restored": name}))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (path, name);
            Err("geht hier nicht".into())
        }
    }),
    cmd!(query "file.exportBatch", "Stapelexport", ["Datei"], None, "{files: [Pfade], format: wie file.export, dir: Zielordner, pages?: current|all (Standard all), view?, levels?, unfold?, omit?, from?, to?, timeline?, gantt? wie file.export} – jede Datei einzeln exportieren; vorhandene oder doppelte Namen bekommen „ (2)“, written = alle geschriebenen Dateien, exported = Zahl der Eingaben", always, |_, p| {
        let files: Vec<String> = p.get("files").and_then(Json::as_array).ok_or("`files` fehlt")?.iter().filter_map(|v| v.as_str().map(String::from)).collect();
        let fmt = str_param(p, "format").ok_or("`format` fehlt")?.to_lowercase();
        let dir = str_param(p, "dir").ok_or("`dir` fehlt")?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::fs::create_dir_all(dir).map_err(|e| crate::disk::failed(std::path::Path::new(dir), &e))?;
            let fmt = crate::engine::norm_format(&fmt);
            if p.get("branches").is_some() {
                return Err("`branches` geht im Stapel nicht: die Punkte sind in jeder Datei andere".into());
            }
            // alle Eingaben sind geschützt; Namen werden im ganzen Stapel nur einmal vergeben
            let sources: Vec<std::path::PathBuf> = files.iter().map(std::path::PathBuf::from).collect();
            let mut reserved = std::collections::HashSet::new();
            let mut done = Vec::new();
            let mut failed = Vec::new();
            let mut exported = 0usize;
            for f in &files {
                let path = std::path::Path::new(f);
                let stem = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "map".into());
                let out = std::path::Path::new(dir).join(format!("{stem}.{fmt}"));
                let r = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")) { Session::open(path) } else { crate::import::import_file(path).map(Session::new) };
                let r = r.and_then(|s| {
                    let sel = crate::export::Selection::from_params(&s, p, crate::export::Scope::All)?;
                    let parts = crate::engine::export_parts(&s, &fmt, &sel)?;
                    crate::engine::write_parts(&s, &parts, &out, crate::export::Overwrite::Rename, &sources, &reserved)
                });
                match r {
                    Ok(written) => {
                        exported += 1;
                        for w in written {
                            done.push(w.display().to_string());
                            reserved.insert(w);
                        }
                    }
                    Err(e) => failed.push(json!({"file": f, "error": e})),
                }
            }
            Ok(json!({"written": done, "exported": exported, "failed": failed}))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (files, fmt, dir);
            Err("geht hier nicht".into())
        }
    }),
    cmd!("file.importFolder", "Ordnerstruktur importieren", ["Datei"], None, "{path: Ordner, max?: Einträge (Standard 2000), as?: branch|new} – Ordner und Dateien als Punkte", always, |s, p| {
        let path = str_param(p, "path").ok_or("`path` fehlt")?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let max = p.get("max").and_then(Json::as_u64).unwrap_or(2000).clamp(1, 50_000) as usize;
            let dir = std::path::Path::new(path);
            if !dir.is_dir() {
                return Err(format!("{path}: kein Ordner"));
            }
            let m = folder(dir, max)?;
            if str_param(p, "as") == Some("branch") {
                let root = s.map.root;
                let id = graft(&mut s.map, root, &m, None);
                s.sel = id;
                Ok(json!({"id": id}))
            } else {
                let n = m.count();
                // neues Dokument: ohne Datei, Kennwort und Verlauf der alten Map
                s.map = m;
                s.path = None;
                s.password = None;
                s.line = Default::default();
                s.undo.clear();
                s.redo.clear();
                s.new_document = true;
                s.sel = s.map.root;
                Ok(json!({"nodes": n}))
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (s, path);
            Err("geht hier nicht".into())
        }
    }),
    ]
}
