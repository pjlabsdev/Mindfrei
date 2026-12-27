//! Befehle für Bild, Schrift, Kommentare, Callout und Seiten.

use super::*;

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        // ----- Bild, Schrift, Kommentare, Callout -----
        cmd!("node.image", "Bild", ["Einfügen", "Bild"], None, "{id|path|find?, file: string|null, embed?: bool (Standard true: Bild in die Datei übernehmen; false: nur Verweis)} – Bilddatei (PNG, JPEG …), data:-Adresse oder clip:Name", always, |s, p| {
            let id = s.target(p)?;
            s.map.nodes[id].image = match p.get("file") {
                Some(Json::String(f)) if !f.is_empty() => {
                    // file:///… ist eine Datei wie jede andere, keine Webadresse
                    let local = f.strip_prefix("file:").map(|r| crate::links::file_url_path(r).to_string_lossy().into_owned());
                    let f = local.as_ref().unwrap_or(f);
                    let embed = p.get("embed").and_then(Json::as_bool).unwrap_or(true);
                    if f.starts_with("data:") || f.starts_with("clip:") || f.contains("://") || !embed {
                        if f.starts_with("clip:") && !crate::media::is_clipart(f) {
                            return Err(format!("unbekanntes Clipart „{f}“ (inspect.cliparts)"));
                        }
                        Some(f.as_str().into())
                    } else {
                        Some(embed_image(s, f)?.into())
                    }
                }
                _ => None,
            };
            if s.map.nodes[id].image.is_none() {
                crate::imaging::clear(&mut s.map.nodes[id]);
            }
            Ok(json!({}))
        }),
        cmd!("node.clipart", "Clipart", ["Einfügen", "Clipart"], None, "{id|path|find?, name: Name|null} – eingebautes Clipart (inspect.cliparts)", always, |s, p| {
            let id = s.target(p)?;
            s.map.nodes[id].image = match str_param(p, "name") {
                Some(n) => {
                    let key = format!("clip:{}", n.trim().trim_start_matches("clip:"));
                    let key = if crate::media::is_clipart(&key) {
                        key
                    } else {
                        // auch der deutsche Name ist erlaubt
                        crate::media::CLIPARTS.iter().find(|(_, l)| l.eq_ignore_ascii_case(n.trim())).map(|(k, _)| format!("clip:{k}")).ok_or_else(|| format!("unbekanntes Clipart „{n}“"))?
                    };
                    Some(key.into())
                }
                None => None,
            };
            if s.map.nodes[id].image.is_none() {
                crate::imaging::clear(&mut s.map.nodes[id]);
            }
            Ok(json!({}))
        }),
        cmd!("file.embedImages", "Bilder einbetten", ["Datei", "Informationen"], None, "{} – alle verknüpften Bilddateien (aller Seiten) in die Datei übernehmen", always, |s, _| {
            let mut done = 0;
            let mut failed = Vec::new();
            for page in 0..s.map.page_count() {
                let keys: Vec<(NodeId, String)> = {
                    let m = if page == s.map.page_index { &s.map } else { &s.map.pages[if page < s.map.page_index { page } else { page - 1 }].map };
                    m.nodes.iter().enumerate().filter(|(_, n)| n.alive).filter_map(|(i, n)| n.image.as_ref().map(|k| (i, k.to_string()))).filter(|(_, k)| !k.starts_with("data:") && !k.starts_with("clip:") && !k.contains("://")).collect()
                };
                for (i, k) in keys {
                    match embed_image(s, &k) {
                        Ok(uri) => {
                            let at = s.map.page_index;
                            let m = if page == at { &mut s.map } else { &mut s.map.pages[if page < at { page } else { page - 1 }].map };
                            m.nodes[i].image = Some(uri.into());
                            done += 1;
                        }
                        Err(e) => failed.push(e),
                    }
                }
            }
            Ok(json!({"embedded": done, "failed": failed}))
        }),
        cmd!("node.formula", "Formel", ["Einfügen", "Formel"], None, "{id|path|find?, tex: string|null} – Formel in TeX-Schreibweise, z. B. \\frac{a}{b}, x^2, \\sqrt{2}, \\sum_{i=1}^{n}", always, |s, p| {
            let id = s.target(p)?;
            s.map.nodes[id].formula = match str_param(p, "tex") {
                Some(t) if !t.trim().is_empty() => {
                    crate::formula::parse(t)?;
                    Some(t.trim().to_string())
                }
                _ => None,
            };
            Ok(json!({}))
        }),
        cmd!("node.table", "Tabelle", ["Einfügen", "Tabelle"], None, "{id|path|find?, rows?: n, cols?: n (neue leere Tabelle), cells?: [[Text]], csv?: Text (Trennzeichen ; , oder Tab), format?: Gestaltung (table.*: verbundene Zellen, Farben, Breiten), set?: {row, col, text}, addRow?: bool, addCol?: bool, deleteRow?: n, deleteCol?: n, remove?: bool}", always, |s, p| {
            use crate::table::{MAX_COLS, MAX_ROWS};
            let id = s.target(p)?;
            let mut t = s.map.nodes[id].table.clone();
            if p.get("remove").and_then(Json::as_bool) == Some(true) {
                s.map.nodes[id].table = None;
                crate::table::set_fmt(&mut s.map.nodes[id], Default::default());
                return Ok(json!({}));
            }
            // neue Zellen von Hand: alte Gestaltung nur behalten, wenn sie noch passt
            let mut fmt = crate::table::fmt_of(&s.map.nodes[id]);
            let mut fresh = false;
            if let Some(c) = p.get("cells").and_then(Json::as_array) {
                if c.is_empty() || c.iter().any(|r| !r.is_array()) || c.iter().all(|r| r.as_array().is_none_or(Vec::is_empty)) {
                    return Err("Keine Tabellendaten".into());
                }
                let rows: Vec<Vec<String>> = c.iter().map(|r| r.as_array().map(|r| r.iter().map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect()).unwrap_or_default()).collect();
                t = crate::model::decode_table(&crate::model::encode_table(&rows));
            } else if let Some(csv) = str_param(p, "csv") {
                let rows = crate::model::parse_table(csv)?;
                t = crate::model::decode_table(&crate::model::encode_table(&rows));
                fresh = true;
            } else if let (Some(r), Some(c)) = (p.get("rows").and_then(Json::as_u64), p.get("cols").and_then(Json::as_u64)) {
                if !(1..=MAX_ROWS as u64).contains(&r) || !(1..=MAX_COLS as u64).contains(&c) {
                    return Err(format!("1–{MAX_ROWS} Zeilen und 1–{MAX_COLS} Spalten"));
                }
                t = Some(vec![vec![String::new(); c as usize]; r as usize]);
                fresh = true;
            }
            if fresh {
                fmt = Default::default();
            }
            if let Some(f) = str_param(p, "format") {
                fmt = crate::table::TableFmt::decode(f);
            }
            let cells = t.ok_or("der Punkt hat keine Tabelle (rows/cols, cells oder csv angeben)")?;
            let mut t = crate::table::Table { cells, fmt };
            if p.get("addRow").and_then(Json::as_bool) == Some(true) {
                t.insert_row(t.rows())?;
            }
            if p.get("addCol").and_then(Json::as_bool) == Some(true) {
                t.insert_col(t.cols())?;
            }
            if let Some(r) = p.get("deleteRow").and_then(Json::as_u64) {
                t.delete_row(r as usize)?;
            }
            if let Some(c) = p.get("deleteCol").and_then(Json::as_u64) {
                t.delete_col(c as usize)?;
            }
            if let Some(set) = p.get("set") {
                let r = set.get("row").and_then(Json::as_u64).ok_or("set.row fehlt")? as usize;
                let c = set.get("col").and_then(Json::as_u64).ok_or("set.col fehlt")? as usize;
                let cell = t.cells.get_mut(r).and_then(|row| row.get_mut(c)).ok_or("Zelle außerhalb der Tabelle")?;
                *cell = set.get("text").and_then(Json::as_str).unwrap_or("").replace(['\t', '\n', '\r'], " ");
            }
            if t.rows() > MAX_ROWS || t.cols() > MAX_COLS {
                return Err(format!("höchstens {MAX_ROWS} Zeilen und {MAX_COLS} Spalten"));
            }
            t.store(&mut s.map.nodes[id]);
            Ok(json!({}))
        }),
        // ----- Seiten -----
        cmd!("page.add", "Neue Seite", ["Seite"], None, "{title?: Name, copy?: bool, source?: Index der zu kopierenden Seite (Standard: aktuelle)} – neue Seite hinter der aktuellen, wird gleich gezeigt", always, |s, p| {
            let n = s.map.page_count();
            if n >= 100 {
                return Err("höchstens 100 Seiten".into());
            }
            let copy = p.get("copy").and_then(Json::as_bool) == Some(true);
            // Wechsel und Kopie gehören in denselben rückgängig machbaren Befehl.
            if copy {
                if let Some(source) = p.get("source") {
                    let index = source.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or("`source`: Nummer einer Seite ab 0")?;
                    s.map.switch_page(index)?;
                }
            }
            let title = str_param(p, "title").map(str::trim).filter(|t| !t.is_empty()).map(String::from).unwrap_or_else(|| {
                let titles = s.map.page_titles();
                let mut i = n + 1;
                while titles.contains(&format!("Seite {i}")) {
                    i += 1;
                }
                format!("Seite {i}")
            });
            let mut m = Map::new(&title);
            m.style = s.map.style.clone();
            if copy {
                m.root = s.map.root;
                m.nodes.clone_from(&s.map.nodes);
                m.arrows.clone_from(&s.map.arrows);
            } else {
                m.style.layout = LayoutKind::Mindmap;
            }
            let at = s.map.page_index;
            s.map.pages.insert(at, crate::model::Page { title, map: m });
            s.map.switch_page(at + 1)?;
            s.sel = s.map.root;
            Ok(json!({"page": at + 1, "pages": s.map.page_titles()}))
        }),
        // Navigation ändert weder den Dokumentinhalt noch die Wiederholen-Liste.
        cmd!(query "page.switch", "Seite wechseln", ["Seite"], None, "{index?: 0-basiert, title?: Name, delta?: -1|1}", always, |s, p| {
            let titles = s.map.page_titles();
            let j = if let Some(i) = p.get("index").and_then(Json::as_u64) {
                i as usize
            } else if let Some(t) = str_param(p, "title") {
                titles.iter().position(|x| x == t).ok_or_else(|| format!("keine Seite „{t}“"))?
            } else if let Some(d) = p.get("delta").and_then(Json::as_i64) {
                let len = titles.len() as i64;
                (s.map.page_index + d.rem_euclid(len) as usize) % titles.len()
            } else {
                return Err("index, title oder delta angeben".into());
            };
            if j != s.map.page_index {
                s.map.switch_page(j)?;
                s.sel = s.map.root;
            }
            Ok(json!({"page": j, "title": s.map.title_of_page()}))
        }),
        cmd!("page.rename", "Seite umbenennen", ["Seite"], None, "{title: Name, index?: 0-basiert (Standard: aktuelle)}", always, |s, p| {
            let t = str_param(p, "title").map(str::trim).filter(|t| !t.is_empty()).ok_or("title fehlt")?.to_string();
            let at = s.map.page_index;
            match p.get("index").and_then(Json::as_u64).map(|i| i as usize) {
                None => s.map.page_title = t,
                Some(i) if i == at => s.map.page_title = t,
                Some(i) if i < s.map.page_count() => {
                    let k = if i < at { i } else { i - 1 };
                    s.map.pages[k].title = t;
                }
                Some(i) => return Err(format!("Seite {} gibt es nicht", i.saturating_add(1))),
            }
            Ok(json!({"pages": s.map.page_titles()}))
        }),
        cmd!("page.delete", "Seite löschen", ["Seite"], None, "{index?: 0-basiert (Standard: aktuelle)} – die letzte Seite bleibt", always, |s, p| {
            if s.map.page_count() < 2 {
                return Err("die einzige Seite kann nicht gelöscht werden".into());
            }
            let at = s.map.page_index;
            let i = p.get("index").and_then(Json::as_u64).map(|i| i as usize).unwrap_or(at);
            if i >= s.map.page_count() {
                return Err(format!("Seite {} gibt es nicht", i.saturating_add(1)));
            }
            crate::props::spread(&mut s.map);
            if i == at {
                // zur Nachbarseite wechseln, dann die alte entfernen
                let next = if at + 1 < s.map.page_count() { at + 1 } else { at - 1 };
                s.map.switch_page(next)?;
                let cur = s.map.page_index;
                let k = if at < cur { at } else { at - 1 };
                s.map.pages.remove(k);
                if at < cur {
                    s.map.page_index -= 1;
                }
            } else {
                let k = if i < at { i } else { i - 1 };
                s.map.pages.remove(k);
                if i < at {
                    s.map.page_index -= 1;
                }
            }
            s.sel = s.map.root;
            Ok(json!({"pages": s.map.page_titles()}))
        }),
        cmd!("page.move", "Seite verschieben", ["Seite"], None, "{to: 0-basiert} – aktuelle Seite an eine andere Stelle", always, |s, p| {
            let to = p.get("to").and_then(Json::as_u64).ok_or("to fehlt")? as usize;
            if to >= s.map.page_count() {
                return Err(format!("Stelle {} gibt es nicht", to.saturating_add(1)));
            }
            s.map.page_index = to;
            Ok(json!({"pages": s.map.page_titles()}))
        }),
    ]
}
