//! Weitere Befehle: Auswahl, Themen-Werkzeuge, Spezial-Einfügen, Sperren, Größe und Aussehen
//! einzelner Punkte, Anhänge, Tag-Verwaltung, Dateien zusammenführen, Versionen und Stapelexport.
//! Sie stehen wie alle Befehle in der Registry ([`crate::engine::command_specs`]).

use crate::engine::{always, cmd, color_param, graft, not_root, parse_outline, str_param, subtree, CommandSpec, Result, Session};
use crate::model::{Map, NodeId, P_ATTACH, P_BORDER, P_FILL, P_HEIGHT, P_LINE, P_LOCKED, P_MILESTONE, P_PADDING, P_SHADOW, P_SHAPE, P_WIDTH, TAGS};
use serde_json::{json, Value as Json};

/// Befehle, die ein gesperrtes Thema nicht ändern dürfen.
pub const LOCK_GUARDED: &[&str] = &[
    "node.edit",
    "node.delete",
    "node.moveUp",
    "node.moveDown",
    "node.moveTop",
    "node.moveBottom",
    "node.outdent",
    "node.indent",
    "node.reparent",
    "node.move",
    "node.float",
    "node.attach",
    "node.split",
    "node.merge",
    "edit.cut",
    "node.changeCase",
    "format.script",
];

/// Ist `id` gesperrt (mit `subtree`: oder ein Punkt darunter)?
pub fn locked_in(map: &Map, id: NodeId, subtree: bool) -> bool {
    if id >= map.nodes.len() {
        return false;
    }
    if !subtree {
        return map.nodes[id].locked();
    }
    let mut stack = vec![id];
    while let Some(n) = stack.pop() {
        if map.nodes[n].locked() {
            return true;
        }
        stack.extend(map.nodes[n].children.iter().copied());
    }
    false
}

/// Punkte aus `ids` (Zahlen oder Pfade); fehlt der Parameter, der Zielpunkt des Befehls.
pub(crate) fn ids_param(s: &Session, p: &Json) -> Result<Vec<NodeId>> {
    match p.get("ids") {
        Some(Json::Array(a)) => {
            let mut out = Vec::new();
            for v in a {
                let id = s.node_ref(Some(v))?;
                if !out.contains(&id) {
                    out.push(id);
                }
            }
            Ok(out)
        }
        Some(Json::Null) | None => Ok(vec![s.target(p)?]),
        Some(_) => Err("`ids` muss eine Liste sein".into()),
    }
}

/// Art eines Punkts wie beim Auswählen „gleicher Typ“.
fn kind_of(map: &Map, id: NodeId) -> &'static str {
    if id == map.root {
        return "root";
    }
    let mut top = id;
    while let Some(p) = map.nodes[top].parent {
        if p == map.root {
            break;
        }
        top = p;
    }
    let free = map.nodes[top].free.is_some();
    match (free, top == id) {
        (true, true) => "floating",
        (true, false) => "floatingSub",
        (false, true) => "main",
        (false, false) => "sub",
    }
}

/// Alle Punkte des Teilbaums (Vorordnung).
fn subtree_ids(map: &Map, id: NodeId) -> Vec<NodeId> {
    let mut out = Vec::new();
    let mut stack = vec![id];
    while let Some(n) = stack.pop() {
        out.push(n);
        for &c in map.nodes[n].children.iter().rev() {
            stack.push(c);
        }
    }
    out
}

fn selection(s: &mut Session, ids: Vec<NodeId>) -> Result<Json> {
    if ids.is_empty() {
        return Err("kein passender Punkt".into());
    }
    s.sel = ids[0];
    Ok(json!({"ids": ids, "count": ids.len()}))
}

/// Text an Zeilen oder an einem Trennzeichen teilen.
fn split_text(t: &str, sep: Option<&str>) -> Vec<String> {
    let parts: Vec<String> = match sep {
        Some("sentences") => {
            let mut out = Vec::new();
            let mut cur = String::new();
            for c in t.chars() {
                cur.push(c);
                if matches!(c, '.' | '!' | '?' | ';') {
                    out.push(std::mem::take(&mut cur));
                }
            }
            out.push(cur);
            out
        }
        Some(sep) if !sep.is_empty() && sep != "lines" => t.split(sep).map(String::from).collect(),
        _ => t.lines().map(String::from).collect(),
    };
    parts.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

const SUPER: [(char, char); 16] = [('0', '⁰'), ('1', '¹'), ('2', '²'), ('3', '³'), ('4', '⁴'), ('5', '⁵'), ('6', '⁶'), ('7', '⁷'), ('8', '⁸'), ('9', '⁹'), ('+', '⁺'), ('-', '⁻'), ('=', '⁼'), ('(', '⁽'), (')', '⁾'), ('n', 'ⁿ')];
const SUB: [(char, char); 15] = [('0', '₀'), ('1', '₁'), ('2', '₂'), ('3', '₃'), ('4', '₄'), ('5', '₅'), ('6', '₆'), ('7', '₇'), ('8', '₈'), ('9', '₉'), ('+', '₊'), ('-', '₋'), ('=', '₌'), ('(', '₍'), (')', '₎')];

/// Hoch- bzw. tiefgestellt mit Unicode-Zeichen (Ziffern, + − = ( )); `normal` macht es rückgängig.
pub fn script_text(t: &str, mode: &str) -> Option<String> {
    let back = |c: char| SUPER.iter().chain(SUB.iter()).find(|(_, s)| *s == c).map_or(c, |(n, _)| *n);
    Some(match mode {
        "super" => t.chars().map(|c| SUPER.iter().find(|(n, _)| *n == back(c)).map_or(c, |(_, s)| *s)).collect(),
        "sub" => t.chars().map(|c| SUB.iter().find(|(n, _)| *n == back(c)).map_or(c, |(_, s)| *s)).collect(),
        "normal" => t.chars().map(back).collect(),
        _ => return None,
    })
}

/// Tabelle aus Text mit Tabulatoren, Semikolons oder Kommas (erste Zeile = Kopf).
pub fn parse_table(t: &str) -> Option<Vec<Vec<String>>> {
    let lines: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).collect();
    let first = lines.first()?;
    let sep = ['\t', ';', ','].into_iter().find(|c| first.contains(*c))?;
    let rows: Vec<Vec<String>> = lines
        .iter()
        .map(|l| l.split(sep).map(|c| c.trim().trim_matches('"').to_string()).collect())
        .collect();
    let w = rows.iter().map(Vec::len).max()?;
    (w >= 2).then(|| {
        rows.into_iter()
            .map(|mut r| {
                r.resize(w, String::new());
                r
            })
            .collect()
    })
}

/// Ein Wert als Zahl in einem Bereich oder `null` (löschen).
fn num_prop(p: &Json, key: &str, lo: f64, hi: f64) -> Result<Option<Option<String>>> {
    match p.get(key) {
        None => Ok(None),
        Some(Json::Null) => Ok(Some(None)),
        Some(v) => {
            let x = v
                .as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("`{key}` muss eine Zahl oder null sein"))?;
            Ok(Some(Some(format!("{}", x.clamp(lo, hi) as f32))))
        }
    }
}

/// Strichart: solid | dashed | dotted.
fn dash_ok(v: &str) -> Result<()> {
    if matches!(v, "solid" | "dashed" | "dotted") {
        Ok(())
    } else {
        Err(format!("unbekannte Strichart „{v}“ (solid, dashed, dotted)"))
    }
}

/// Liest eine Eigenschaft „k=v;k=v“.
pub fn kv(s: Option<&str>) -> Vec<(String, String)> {
    let Some(s) = s.filter(|s| !s.is_empty()) else { return Vec::new() };
    s
        .split(';')
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}
pub fn kv_get<'a>(v: &'a [(String, String)], k: &str) -> Option<&'a str> {
    v.iter().find(|(a, _)| a == k).map(|(_, b)| b.as_str())
}
fn kv_set(v: &mut Vec<(String, String)>, k: &str, val: Option<String>) {
    v.retain(|(a, _)| a != k);
    if let Some(x) = val {
        v.push((k.into(), x));
    }
}
fn kv_encode(v: &[(String, String)]) -> Option<String> {
    (!v.is_empty()).then(|| v.iter().map(|(k, x)| format!("{k}={x}")).collect::<Vec<_>>().join(";"))
}

/// Ändert eine k=v-Eigenschaft eines Punkts nach den Parametern `keys` (Farben, Zahlen, Strichart, bool).
fn edit_kv(s: &mut Session, id: NodeId, prop: &str, p: &Json, keys: &[(&str, &str)]) -> Result<Json> {
    let mut v = kv(s.map.nodes[id].prop(prop));
    for &(k, kind) in keys {
        let Some(x) = p.get(k) else { continue };
        let val = if x.is_null() {
            None
        } else {
            Some(match kind {
                "color" => color_param(p, k)?.unwrap_or_default(),
                "dash" => {
                    let d = x.as_str().ok_or(format!("`{k}`: Text erwartet"))?;
                    dash_ok(d)?;
                    d.to_string()
                }
                "bool" => x.as_bool().ok_or(format!("`{k}`: true/false erwartet"))?.to_string(),
                "width" => format!("{}", x.as_f64().filter(|f| f.is_finite()).ok_or(format!("`{k}`: Zahl erwartet"))?.clamp(0.0, 20.0) as f32),
                "gradient" => {
                    let g = x.as_str().ok_or(format!("`{k}`: Text erwartet"))?;
                    if !matches!(g, "none" | "vertical" | "horizontal" | "radial") {
                        return Err(format!("unbekannter Verlauf „{g}“ (none, vertical, horizontal, radial)"));
                    }
                    g.to_string()
                }
                "pattern" => {
                    let g = x.as_str().ok_or(format!("`{k}`: Text erwartet"))?;
                    if !matches!(g, "none" | "stripes" | "dots" | "grid" | "cross") {
                        return Err(format!("unbekanntes Muster „{g}“ (none, stripes, dots, grid, cross)"));
                    }
                    g.to_string()
                }
                _ => x.as_str().unwrap_or_default().to_string(),
            })
            .filter(|v| !v.is_empty())
        };
        kv_set(&mut v, k, val);
    }
    let enc = kv_encode(&v);
    s.map.nodes[id].set_prop(prop, enc.as_deref());
    Ok(json!({ prop.trim_start_matches("MINDFREI_").to_lowercase(): enc }))
}

/// Liest eine Datei (relativ zur Map-Datei) für einen Anhang.
#[cfg(not(target_arch = "wasm32"))]
fn read_attachment(s: &Session, file: &str) -> Result<(String, Vec<u8>)> {
    let path = std::path::Path::new(file);
    let path = match (path.is_relative(), s.path.as_ref().and_then(|p| p.parent())) {
        (true, Some(dir)) if dir.join(path).exists() => dir.join(path),
        _ => path.to_path_buf(),
    };
    let meta = std::fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.len() > MAX_ATTACH as u64 {
        return Err(format!("Anhänge bis {} MB", MAX_ATTACH / 1_000_000));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Anhang".into());
    Ok((name, bytes))
}

const MAX_ATTACH: usize = 20_000_000;

/// Anhänge eines Punkts: (Name, Inhalt base64).
pub fn attachments(n: &crate::model::Node) -> Vec<(String, String)> {
    n.prop(P_ATTACH)
        .unwrap_or("")
        .split('|')
        .filter_map(|e| e.split_once(':'))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

fn set_attachments(n: &mut crate::model::Node, list: &[(String, String)]) {
    let enc = list
        .iter()
        .map(|(a, b)| format!("{}:{b}", a.replace([':', '|'], "_")))
        .collect::<Vec<_>>()
        .join("|");
    n.set_prop(P_ATTACH, Some(&enc));
}

/// Ordner für alle Versionen (die App setzt ihren Datenordner); ohne ihn liegen sie neben der Datei.
pub static VERSIONS_BASE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Sicherungsordner einer Datei: `<Basis>/<Name>-<Prüfsumme des Pfads>/` bzw. `<Datei>.versionen/`.
pub fn versions_dir(path: &std::path::Path) -> std::path::PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "map.mm".into());
    match VERSIONS_BASE.get() {
        Some(base) => {
            let full = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            let h = full.to_string_lossy().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
            base.join(format!("{}-{h:016x}", name.replace(['/', '\\', ':'], "_")))
        }
        None => path.with_file_name(format!("{name}.versionen")),
    }
}

/// Zeitstempel JJJJ-MM-TT_hh-mm-ss (UTC).
#[cfg(not(target_arch = "wasm32"))]
fn stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Legt eine Sicherung der gespeicherten Datei an und behält die neuesten `keep`.
#[cfg(not(target_arch = "wasm32"))]
pub fn backup(path: &std::path::Path, keep: usize) -> Result<std::path::PathBuf> {
    let dir = versions_dir(path);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let target = dir.join(format!("{}.mm", stamp()));
    std::fs::copy(path, &target).map_err(|e| format!("{}: {e}", target.display()))?;
    let mut list = list_versions(path);
    while list.len() > keep.max(1) {
        let old = list.remove(0);
        let _ = std::fs::remove_file(dir.join(old));
    }
    Ok(target)
}

/// Sicherungen einer Datei, älteste zuerst.
#[cfg(not(target_arch = "wasm32"))]
pub fn list_versions(path: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(versions_dir(path))
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| n.ends_with(".mm"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Termine (Aufgaben mit Ende) als iCalendar-Datei.
pub fn ics(map: &Map) -> String {
    let mut out = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Mindfrei//DE\r\n");
    for id in map.preorder() {
        let n = &map.nodes[id];
        let Some(end) = n.attr(crate::model::TASK_END).and_then(crate::model::normalize_date) else {
            continue;
        };
        let start = n
            .attr(crate::model::TASK_START)
            .and_then(crate::model::normalize_date)
            .unwrap_or_else(|| end.clone());
        let d = |iso: &str| iso.replace('-', "");
        let esc = |t: &str| t.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n");
        let uid = if n.uid.is_empty() { format!("node-{id}") } else { n.uid.clone() };
        out.push_str("BEGIN:VEVENT\r\n");
        out.push_str(&format!("UID:{}@mindfrei\r\n", esc(&uid)));
        out.push_str(&format!("DTSTART;VALUE=DATE:{}\r\n", d(&start)));
        // Ganztägig: Ende ist exklusiv, deshalb einen Tag dazu
        out.push_str(&format!("DTEND;VALUE=DATE:{}\r\n", d(&next_day(&end))));
        out.push_str(&format!("SUMMARY:{}\r\n", esc(&n.text)));
        if !n.note.is_empty() {
            out.push_str(&format!("DESCRIPTION:{}\r\n", esc(&n.note)));
        }
        if let Some(who) = n.attr(crate::model::TASK_OWNER) {
            out.push_str(&format!("X-MINDFREI-OWNER:{}\r\n", esc(who)));
        }
        out.push_str("BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT9H\r\nDESCRIPTION:Erinnerung\r\nEND:VALARM\r\n");
        out.push_str("END:VEVENT\r\n");
    }
    // Erinnerungen: Termin zur Uhrzeit mit Hinweis genau dann
    for id in map.preorder() {
        let n = &map.nodes[id];
        let Some(at) = n.prop(crate::model::P_REMIND).and_then(crate::content::parse_when) else { continue };
        let esc = |t: &str| t.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n");
        let stamp = format!("{}T{}00", at[..10].replace('-', ""), at[11..].replace(':', ""));
        let uid = if n.uid.is_empty() { format!("node-{id}") } else { n.uid.clone() };
        out.push_str("BEGIN:VEVENT\r\n");
        out.push_str(&format!("UID:{}-erinnerung@mindfrei\r\n", esc(&uid)));
        out.push_str(&format!("DTSTART:{stamp}\r\nDTEND:{stamp}\r\n"));
        out.push_str(&format!("SUMMARY:{}\r\n", esc(&n.text)));
        out.push_str("BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:PT0M\r\nDESCRIPTION:Erinnerung\r\nEND:VALARM\r\nEND:VEVENT\r\n");
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}

/// Tage seit 1970-01-01 für JJJJ-MM-TT (proleptischer gregorianischer Kalender).
pub fn day_number(iso: &str) -> Option<i64> {
    let p: Vec<i64> = iso.split('-').filter_map(|x| x.parse().ok()).collect();
    let [y, m, d] = p[..] else { return None };
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    Some(era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468)
}

/// Arbeitstage (Montag bis Freitag) von `a` bis `b` einschließlich; Tage wie [`day_number`].
pub fn workdays(a: i64, b: i64) -> i64 {
    let (a, b) = (a.min(b), a.max(b));
    // 1970-01-01 war ein Donnerstag: Wochentag 0 = Montag
    (a..=b).filter(|d| (d + 3).rem_euclid(7) < 5).count() as i64
}

/// Meilenstein: als solcher markiert oder Start gleich Ende.
pub fn is_milestone(n: &crate::model::Node) -> bool {
    if n.prop(P_MILESTONE).is_some() {
        return true;
    }
    let s = n.attr(crate::model::TASK_START).and_then(crate::model::normalize_date);
    let e = n.attr(crate::model::TASK_END).and_then(crate::model::normalize_date);
    s.is_some() && s == e
}

/// Aufgabenliste als CSV (Semikolon, UTF-8 mit BOM für Tabellenprogramme).
pub fn tasks_csv(map: &Map) -> String {
    let q = |t: &str| format!("\"{}\"", t.replace('"', "\"\"").replace('\n', " "));
    let mut out = String::from("\u{feff}Thema;Ebene;Start;Ende;Arbeitstage;Fortschritt;Verantwortlich;Meilenstein\n");
    for id in map.preorder() {
        let n = &map.nodes[id];
        let start = n.attr(crate::model::TASK_START).and_then(crate::model::normalize_date);
        let end = n.attr(crate::model::TASK_END).and_then(crate::model::normalize_date);
        if start.is_none() && end.is_none() && n.attr(crate::model::TASK_PROGRESS).is_none() {
            continue;
        }
        let wd = match (start.as_deref().and_then(day_number), end.as_deref().and_then(day_number)) {
            (Some(a), Some(b)) => workdays(a, b).to_string(),
            _ => String::new(),
        };
        out.push_str(&format!(
            "{};{};{};{};{};{};{};{}\n",
            q(&n.text),
            map.depth(id),
            start.unwrap_or_default(),
            end.unwrap_or_default(),
            wd,
            n.attr(crate::model::TASK_PROGRESS).unwrap_or(""),
            q(n.attr(crate::model::TASK_OWNER).unwrap_or("")),
            if is_milestone(n) { "ja" } else { "" }
        ));
    }
    out
}

/// Nächster Tag zu JJJJ-MM-TT.
fn next_day(iso: &str) -> String {
    let p: Vec<i64> = iso.split('-').filter_map(|x| x.parse().ok()).collect();
    let [y, m, d] = p[..] else {
        return iso.to_string();
    };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let len = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][((m - 1).clamp(0, 11)) as usize];
    let (y, m, d) = if d < len {
        (y, m, d + 1)
    } else if m < 12 {
        (y, m + 1, 1)
    } else {
        (y + 1, 1, 1)
    };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Map als JSON-Baum (eigenes, lesbares Austauschformat).
pub fn json_tree(map: &Map) -> Json {
    fn node(map: &Map, id: NodeId) -> Json {
        let n = &map.nodes[id];
        let mut o = serde_json::Map::new();
        o.insert("text".into(), json!(n.text));
        if !n.note.is_empty() {
            o.insert("note".into(), json!(n.note));
        }
        if let Some(l) = &n.link {
            o.insert("link".into(), json!(l));
        }
        if !n.icons.is_empty() {
            o.insert("icons".into(), json!(n.icons));
        }
        if !n.attributes.is_empty() {
            o.insert("attributes".into(), Json::Object(n.attributes.iter().map(|(k, v)| (k.clone(), json!(v))).collect()));
        }
        if let Some(c) = &n.color {
            o.insert("color".into(), json!(c));
        }
        if n.folded {
            o.insert("folded".into(), json!(true));
        }
        let kids: Vec<Json> = n.children.iter().map(|&c| crate::model::deep(|| node(map, c))).collect();
        if !kids.is_empty() {
            o.insert("children".into(), Json::Array(kids));
        }
        Json::Object(o)
    }
    json!({"format": "mindfrei-json", "version": 1, "root": node(map, map.root)})
}

/// Map aus dem eigenen JSON-Baum.
pub fn from_json_tree(v: &Json) -> Result<Map> {
    let root = v.get("root").ok_or("kein `root` im JSON")?;
    let mut m = Map::new(root["text"].as_str().unwrap_or(""));
    fn fill(m: &mut Map, id: NodeId, v: &Json) {
        let n = &mut m.nodes[id];
        n.note = v["note"].as_str().unwrap_or("").into();
        n.link = v["link"].as_str().map(String::from);
        n.icons = v["icons"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if let Some(o) = v["attributes"].as_object() {
            n.attributes = o.iter().map(|(k, x)| (k.clone(), x.as_str().unwrap_or("").to_string())).collect();
        }
        n.color = v["color"].as_str().and_then(crate::theme::valid_color);
        n.folded = v["folded"].as_bool().unwrap_or(false);
        for c in v["children"].as_array().into_iter().flatten() {
            let k = m.add_child(id, c["text"].as_str().unwrap_or(""));
            crate::model::deep(|| fill(m, k, c));
        }
    }
    let r = m.root;
    fill(&mut m, r, root);
    Ok(m)
}

/// Map im Format der Mindmap-Webanwendung „kityminder“ (.km, JSON).
pub fn km(map: &Map) -> String {
    fn node(map: &Map, id: NodeId) -> Json {
        let n = &map.nodes[id];
        let mut data = serde_json::Map::new();
        data.insert("text".into(), json!(n.text));
        if !n.note.is_empty() {
            data.insert("note".into(), json!(n.note));
        }
        if let Some(l) = &n.link {
            data.insert("hyperlink".into(), json!(l));
        }
        if let Some(c) = &n.background {
            data.insert("background".into(), json!(c));
        }
        let kids: Vec<Json> = n.children.iter().map(|&c| crate::model::deep(|| node(map, c))).collect();
        json!({"data": data, "children": kids})
    }
    let layout = match map.style.layout {
        crate::model::LayoutKind::Logic => "right",
        crate::model::LayoutKind::OrgChart => "bottom",
        crate::model::LayoutKind::Fishbone | crate::model::LayoutKind::FishboneLeft => "fish-bone",
        crate::model::LayoutKind::Tree => "filetree",
        _ => "mind",
    };
    serde_json::to_string_pretty(&json!({"root": node(map, map.root), "template": layout, "theme": "fresh-blue", "version": "1.4.43"})).unwrap_or_default()
}

/// Map aus einer .km-Datei.
pub fn from_km(v: &Json) -> Result<Map> {
    let root = v.get("root").ok_or("kein `root` im JSON")?;
    let mut m = Map::new(root["data"]["text"].as_str().unwrap_or(""));
    fn fill(m: &mut Map, id: NodeId, v: &Json) {
        let d = &v["data"];
        let n = &mut m.nodes[id];
        n.note = d["note"].as_str().unwrap_or("").into();
        n.link = d["hyperlink"].as_str().map(String::from);
        n.background = d["background"].as_str().and_then(crate::theme::valid_color);
        if let Some(pr) = d["priority"].as_u64().filter(|p| (1..=9).contains(p)) {
            n.icons.push(format!("full-{pr}"));
        }
        for c in v["children"].as_array().into_iter().flatten() {
            let k = m.add_child(id, c["data"]["text"].as_str().unwrap_or(""));
            crate::model::deep(|| fill(m, k, c));
        }
    }
    let r = m.root;
    fill(&mut m, r, root);
    Ok(m)
}

/// Ordnerstruktur als Map (Ordner und Dateien, bis `max` Einträge).
#[cfg(not(target_arch = "wasm32"))]
pub fn folder(path: &std::path::Path, max: usize) -> Result<Map> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    let mut m = Map::new(&name);
    let mut count = 0usize;
    fn walk(m: &mut Map, id: NodeId, dir: &std::path::Path, count: &mut usize, max: usize, depth: usize) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = rd.flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).collect();
        entries.sort_by_key(|e| (!e.path().is_dir(), e.file_name()));
        for e in entries {
            if *count >= max {
                return;
            }
            *count += 1;
            let p = e.path();
            let k = m.add_child(id, &e.file_name().to_string_lossy());
            // symbolische Links nicht verfolgen (keine Schleifen)
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
            if is_dir && depth < 40 {
                m.nodes[k].folded = depth >= 1;
                walk(m, k, &p, count, max, depth + 1);
                if m.nodes[k].children.is_empty() {
                    m.nodes[k].folded = false;
                }
            } else {
                m.nodes[k].link = Some(format!("file://{}", p.display()));
            }
        }
    }
    let r = m.root;
    walk(&mut m, r, path, &mut count, max, 0);
    Ok(m)
}

/// Text in eine Map: Überschriften und Listen aus HTML.
pub fn from_html(html: &str, title: &str) -> Map {
    // Überschriften und Listenpunkte als eingerückte Gliederung, dann wie Markdown
    let mut out = String::new();
    let mut depth_list = 0usize;
    let mut i = 0;
    let b = html.as_bytes();
    let mut text = String::new();
    let mut prefix: Option<String> = None;
    let lower = html.to_ascii_lowercase();
    let flush = |out: &mut String, prefix: &mut Option<String>, text: &mut String| {
        let t = decode_entities(text.split_whitespace().collect::<Vec<_>>().join(" ").trim());
        if let (Some(p), false) = (prefix.take(), t.is_empty()) {
            out.push_str(&p);
            out.push_str(&t);
            out.push('\n');
        }
        text.clear();
    };
    while i < b.len() {
        if b[i] == b'<' {
            let end = lower[i..].find('>').map_or(b.len(), |e| i + e + 1);
            let tag = &lower[i + 1..end.saturating_sub(1).max(i + 1)];
            let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            let closing = tag.starts_with('/');
            if name == "script" || name == "style" {
                if !closing {
                    let close = format!("</{name}");
                    i = lower[end..].find(&close).map_or(b.len(), |e| end + e);
                    continue;
                }
            } else if let Some(level) = name.strip_prefix('h').and_then(|l| l.parse::<usize>().ok()).filter(|l| (1..=6).contains(l)) {
                flush(&mut out, &mut prefix, &mut text);
                if !closing {
                    prefix = Some(format!("{} ", "#".repeat(level)));
                }
            } else if name == "ul" || name == "ol" {
                flush(&mut out, &mut prefix, &mut text);
                depth_list = if closing { depth_list.saturating_sub(1) } else { depth_list + 1 };
            } else if name == "li" {
                flush(&mut out, &mut prefix, &mut text);
                if !closing {
                    prefix = Some(format!("{}- ", "  ".repeat(depth_list.saturating_sub(1))));
                }
            } else if name == "title" && !closing {
                flush(&mut out, &mut prefix, &mut text);
            } else if matches!(name.as_str(), "p" | "br" | "div" | "tr") {
                if prefix.is_some() && name != "br" && !closing {
                    flush(&mut out, &mut prefix, &mut text);
                }
                text.push(' ');
            }
            i = end;
        } else {
            let next = lower[i..].find('<').map_or(b.len(), |e| i + e);
            text.push_str(&html[i..next]);
            i = next;
        }
    }
    flush(&mut out, &mut prefix, &mut text);
    crate::import::markdown(&out, title)
}

fn decode_entities(t: &str) -> String {
    let mut s = t
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");
    // Zahlenzeichen &#123; und &#x1F;
    while let Some(a) = s.find("&#") {
        let Some(len) = s[a..].find(';') else { break };
        let code = &s[a + 2..a + len];
        let c = if let Some(h) = code.strip_prefix(['x', 'X']) { u32::from_str_radix(h, 16).ok() } else { code.parse().ok() };
        let rep = c.and_then(char::from_u32).map(String::from).unwrap_or_default();
        s.replace_range(a..a + len + 1, &rep);
    }
    s.replace("&amp;", "&")
}

/// Word-Dokument: Überschriften werden Ebenen, Listenabsätze Unterpunkte, Text Notizen.
#[cfg(not(target_arch = "wasm32"))]
pub fn from_docx(bytes: &[u8], title: &str) -> Result<Map> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut xml = String::new();
    z.by_name("word/document.xml")
        .map_err(|e| e.to_string())?
        .take(200_000_000)
        .read_to_string(&mut xml)
        .map_err(|e| e.to_string())?;
    let root = crate::import::parse_xml(&xml)?;
    let mut paras = Vec::new();
    root.descendants(&mut paras);
    let mut out = String::new();
    for p in paras.into_iter().filter(|e| e.local() == "p") {
        let mut els = Vec::new();
        p.descendants(&mut els);
        let style = els.iter().find(|e| e.local() == "pStyle").and_then(|e| e.attr("val")).unwrap_or("").to_lowercase();
        let ilvl = els
            .iter()
            .find(|e| e.local() == "ilvl")
            .and_then(|e| e.attr("val"))
            .and_then(|v| v.parse::<usize>().ok());
        let text: String = els.iter().filter(|e| e.local() == "t").map(|e| e.all_text()).collect();
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let heading = style
            .strip_prefix("heading")
            .or_else(|| style.strip_prefix("berschrift"))
            .or_else(|| style.strip_prefix("überschrift"))
            .and_then(|n| n.trim().parse::<usize>().ok());
        if style == "title" || style == "titel" {
            out.push_str(&format!("# {text}\n"));
        } else if let Some(h) = heading {
            out.push_str(&format!("{} {text}\n", "#".repeat((h + 1).min(6))));
        } else if let Some(l) = ilvl.or(if style.contains("list") || style.contains("liste") { Some(0) } else { None }) {
            out.push_str(&format!("{}- {text}\n", "  ".repeat(l)));
        } else {
            out.push_str(&format!("- {text}\n"));
        }
    }
    Ok(crate::import::markdown(&out, title))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("style.apply", "Eigenes Design übernehmen", ["Design", "Design"], None, "{style: Gestaltung wie in der Datei (layout=…;shape=…;line=…;theme=…)} – ein gespeichertes eigenes Design auf die Map anwenden", always, |s, p| {
            let st = str_param(p, "style").ok_or("style fehlt")?;
            if !st.contains('=') {
                return Err("style: Einträge wie layout=mindmap;shape=rounded".into());
            }
            s.map.style = crate::model::MapStyle::decode(st);
            Ok(json!({"style": s.map.style.encode()}))
        }),
        // ----- Kanban und Gantt -----
        cmd!("kanban.sort", "Karten sortieren", ["Ansicht", "Kanban"], None, "{by: text|due|progress|priority, column?: Name|id (sonst alle Spalten), desc?: bool} – Karten jeder Spalte ordnen", always, |s, p| {
            let by = str_param(p, "by").unwrap_or("text").to_string();
            let desc = p.get("desc").and_then(Json::as_bool).unwrap_or(false);
            let cols: Vec<NodeId> = match p.get("column") {
                Some(v) if !v.is_null() => {
                    let c = match v.as_str() {
                        Some(name) => s.map.nodes[s.map.root].children.iter().copied().find(|&c| s.map.nodes[c].text == name).ok_or_else(|| format!("Spalte „{name}“ gibt es nicht"))?,
                        None => s.node_ref(Some(v))?,
                    };
                    vec![c]
                }
                _ => s.map.attached_children(s.map.root),
            };
            let key = |m: &Map, id: NodeId| -> (i64, String) {
                let n = &m.nodes[id];
                let num = match by.as_str() {
                    "due" => n.attr(crate::model::TASK_END).or(n.attr(crate::model::TASK_START)).and_then(crate::model::normalize_date).and_then(|d| day_number(&d)).unwrap_or(i64::MAX),
                    "progress" => n.attr(crate::model::TASK_PROGRESS).and_then(|v| v.trim_end_matches('%').trim().parse::<f64>().ok()).map_or(-1, |v| v as i64),
                    "priority" => n.icons.iter().find_map(|i| i.strip_prefix("full-").and_then(|x| x.parse::<i64>().ok())).unwrap_or(99),
                    _ => 0,
                };
                (num, n.text.to_lowercase())
            };
            if !matches!(by.as_str(), "text" | "due" | "progress" | "priority") {
                return Err("by: text, due, progress oder priority".into());
            }
            let mut moved = 0;
            for c in cols {
                let mut kids = s.map.nodes[c].children.clone();
                let before = kids.clone();
                kids.sort_by(|&a, &b| {
                    let o = key(&s.map, a).cmp(&key(&s.map, b));
                    if desc { o.reverse() } else { o }
                });
                if kids != before {
                    moved += 1;
                    s.map.nodes[c].children = kids;
                }
            }
            Ok(json!({"columns": moved}))
        }),
        cmd!("task.milestone", "Meilenstein", ["Einfügen", "Aufgabe"], None, "{id|path?, on?: bool} – Aufgabe als Meilenstein (Raute in der Gantt-Ansicht) markieren oder die Markierung entfernen", not_root, |s, p| {
            let id = s.target(p)?;
            let on = p.get("on").and_then(Json::as_bool).unwrap_or(s.map.nodes[id].prop(P_MILESTONE).is_none());
            s.map.nodes[id].set_prop(P_MILESTONE, on.then_some("true"));
            Ok(json!({"milestone": on}))
        }),
        cmd!(query "inspect.tasks", "Aufgaben auflisten", ["Ansicht", "Gantt"], None, "{} – Aufgaben mit Start, Ende, Arbeitstagen, Fortschritt, Meilenstein", always, |s, _p| {
            let rows: Vec<Json> = s
                .map
                .preorder()
                .into_iter()
                .filter_map(|id| {
                    let n = &s.map.nodes[id];
                    let st = n.attr(crate::model::TASK_START).and_then(crate::model::normalize_date);
                    let en = n.attr(crate::model::TASK_END).and_then(crate::model::normalize_date);
                    if st.is_none() && en.is_none() {
                        return None;
                    }
                    let wd = st.as_deref().and_then(day_number).zip(en.as_deref().and_then(day_number)).map(|(a, b)| workdays(a, b));
                    Some(json!({"id": id, "path": s.path_of(id), "text": n.text, "start": st, "end": en, "workdays": wd, "progress": n.attr(crate::model::TASK_PROGRESS), "owner": n.attr(crate::model::TASK_OWNER), "milestone": is_milestone(n)}))
                })
                .collect();
            Ok(json!({"tasks": rows}))
        }),
        // ----- Auswählen -----
        cmd!(query "select.sameLevel", "Gleiche Ebene auswählen", ["Start", "Auswählen"], Some("Cmd+Shift+A"), "{id|path|find?} – alle Punkte auf derselben Ebene (ohne freie Themen); Ergebnis ids", always, |s, p| {
            let id = s.target(p)?;
            let d = s.map.depth(id);
            let k = kind_of(&s.map, id).starts_with("floating");
            let ids: Vec<NodeId> = s.map.preorder().into_iter().filter(|&i| s.map.depth(i) == d && kind_of(&s.map, i).starts_with("floating") == k).collect();
            selection(s, ids)
        }),
        cmd!(query "select.nextLevel", "Nächste Ebene auswählen", ["Start", "Auswählen"], Some("Cmd+Alt+A"), "{ids?: Punkte (sonst id|path|find)} – die Unterpunkte der Punkte", always, |s, p| {
            let from = ids_param(s, p)?;
            let ids: Vec<NodeId> = from.iter().flat_map(|&i| s.map.nodes[i].children.clone()).collect();
            selection(s, ids)
        }),
        cmd!(query "select.sameType", "Gleichen Typ auswählen", ["Start", "Auswählen"], Some("Alt+A"), "{id|path|find?} – Hauptthemen, Unterthemen oder freie Themen wie der Punkt", always, |s, p| {
            let id = s.target(p)?;
            let k = kind_of(&s.map, id);
            let ids: Vec<NodeId> = s.map.preorder().into_iter().filter(|&i| kind_of(&s.map, i) == k).collect();
            selection(s, ids)
        }),
        cmd!(query "select.branch", "Ast auswählen", ["Start", "Auswählen"], None, "{id|path|find?} – der Punkt mit allen Unterpunkten", always, |s, p| {
            let id = s.target(p)?;
            let ids = subtree_ids(&s.map, id);
            selection(s, ids)
        }),
        cmd!(query "select.invert", "Auswahl umkehren", ["Start", "Auswählen"], None, "{ids?: bisherige Auswahl} – alle anderen Punkte", always, |s, p| {
            let from = ids_param(s, p)?;
            let ids: Vec<NodeId> = s.map.preorder().into_iter().filter(|i| !from.contains(i)).collect();
            selection(s, ids)
        }),
        cmd!(query "select.with", "Punkte mit … auswählen", ["Start", "Auswählen"], None, "{what: boundary|summary|callout|floating|note|link|image|task|comment|icon|attachment|locked|arrow|tag:<Name>} – alle Punkte mit dieser Eigenschaft", always, |s, p| {
            let what = str_param(p, "what").ok_or("`what` fehlt")?.to_string();
            let m = &s.map;
            let has = |i: NodeId| -> bool {
                let n = &m.nodes[i];
                match what.as_str() {
                    "boundary" => n.boundary.is_some(),
                    "summary" => n.summary.is_some(),
                    "callout" => n.callout.is_some(),
                    "floating" => n.free.is_some(),
                    "note" => !n.note.trim().is_empty(),
                    "link" => n.link.is_some(),
                    "image" => n.image.is_some(),
                    "task" => n.has_task(),
                    "comment" => !n.comments().is_empty(),
                    "icon" => !n.icons.is_empty(),
                    "attachment" => n.prop(P_ATTACH).is_some(),
                    "locked" => n.locked(),
                    "arrow" => m.arrows.iter().any(|a| a.from == i || a.to == i),
                    t => t.strip_prefix("tag:").is_some_and(|tag| n.tags().iter().any(|x| x.eq_ignore_ascii_case(tag.trim()))),
                }
            };
            let ids: Vec<NodeId> = m.preorder().into_iter().filter(|&i| has(i)).collect();
            selection(s, ids)
        }),
        // ----- Themen-Werkzeuge -----
        cmd!("node.moveTop", "An den Anfang", ["Start", "Anordnen"], Some("Cmd+Shift+Home"), "{id|path?} – an die erste Stelle unter den Nachbarpunkten", not_root, |s, p| {
            let id = s.target(p)?;
            s.map.move_within(id, -1_000_000);
            Ok(json!({"path": s.path_of(id)}))
        }),
        cmd!("node.moveBottom", "An das Ende", ["Start", "Anordnen"], Some("Cmd+Shift+End"), "{id|path?} – an die letzte Stelle unter den Nachbarpunkten", not_root, |s, p| {
            let id = s.target(p)?;
            s.map.move_within(id, 1_000_000);
            Ok(json!({"path": s.path_of(id)}))
        }),
        cmd!(
            "node.copyInto",
            "In Unterthema kopieren",
            ["Start", "Zwischenablage"],
            Some("Cmd+Insert"),
            "{id|path|find?: Punkt, to?: id|path (Standard: der Punkt selbst)} – Kopie des Punkts samt Unterpunkten als Unterpunkt von `to`",
            always,
            |s, p| {
                let id = s.target(p)?;
                let to = match p.get("to") {
                    Some(v) if !v.is_null() => s.node_ref(Some(v)).map_err(|e| format!("to: {e}"))?,
                    _ => id,
                };
                let sub = subtree(&s.map, id);
                let nid = graft(&mut s.map, to, &sub, None);
                s.map.nodes[nid].free = None;
                s.map.nodes[nid].offset = None;
                s.map.nodes[to].folded = false;
                s.sel = nid;
                Ok(json!({"id": nid}))
            }
        ),
        cmd!("node.split", "Thema teilen", ["Start", "Punkte"], None, "{id|path|find?, by?: lines|sentences|<Trennzeichen>} – jede Zeile (jeder Satz, jedes Stück) wird ein eigener Nachbarpunkt", not_root, |s, p| {
            let id = s.target(p)?;
            let parts = split_text(&s.map.nodes[id].text, str_param(p, "by"));
            if parts.len() < 2 {
                return Err("nichts zu teilen (eine Zeile)".into());
            }
            s.map.nodes[id].text = parts[0].clone();
            let mut last = id;
            let mut ids = vec![id];
            for t in &parts[1..] {
                let n = s.map.add_sibling(last, t).ok_or("kein Elternpunkt")?;
                s.map.nodes[n].side = s.map.nodes[id].side;
                ids.push(n);
                last = n;
            }
            Ok(json!({"ids": ids}))
        }),
        cmd!("node.merge", "Themen zusammenführen", ["Start", "Punkte"], None, "{ids: [erster, weitere …], sep?: Text (Standard Zeilenumbruch)} – Text und Unterpunkte der weiteren kommen zum ersten, die weiteren entfallen", always, |s, p| {
            let ids = ids_param(s, p)?;
            if ids.len() < 2 {
                return Err("mindestens zwei Punkte".into());
            }
            let first = ids[0];
            let sep = str_param(p, "sep").unwrap_or("\n").to_string();
            for &o in &ids[1..] {
                if o == s.map.root || s.map.is_ancestor(o, first) {
                    return Err("das zentrale Thema bzw. ein Elternpunkt des ersten lässt sich nicht hineinführen".into());
                }
                if locked_in(&s.map, o, false) {
                    return Err("ein Thema ist gesperrt".into());
                }
            }
            for &o in &ids[1..] {
                if !s.map.nodes[o].alive || s.map.is_ancestor(first, o) && s.map.nodes[o].parent.is_none() {
                    continue;
                }
                let t = s.map.nodes[o].text.clone();
                if !t.trim().is_empty() {
                    let cur = &mut s.map.nodes[first].text;
                    if !cur.is_empty() {
                        cur.push_str(&sep);
                    }
                    cur.push_str(&t);
                }
                let note = s.map.nodes[o].note.clone();
                if !note.trim().is_empty() {
                    let n = &mut s.map.nodes[first].note;
                    if !n.is_empty() {
                        n.push('\n');
                    }
                    n.push_str(&note);
                }
                for c in s.map.nodes[o].children.clone() {
                    if s.map.is_ancestor(c, first) || c == first {
                        continue;
                    }
                    s.map.reparent(c, first);
                }
                // Beziehungen umhängen
                for a in s.map.arrows.iter_mut() {
                    if a.from == o {
                        a.from = first;
                    }
                    if a.to == o {
                        a.to = first;
                    }
                }
                s.map.arrows.retain(|a| a.from != a.to);
                if !s.map.is_ancestor(o, first) {
                    s.map.remove(o);
                }
            }
            s.sel = first;
            Ok(json!({"id": first}))
        }),
        cmd!("node.lock", "Sperren", ["Start", "Punkte"], None, "{id|path|find?, locked?: bool (sonst umschalten)} – gesperrte Themen lassen sich nicht bearbeiten, verschieben oder löschen", always, |s, p| {
            let id = s.target(p)?;
            let on = p.get("locked").and_then(Json::as_bool).unwrap_or(!s.map.nodes[id].locked());
            s.map.nodes[id].set_prop(P_LOCKED, on.then_some("true"));
            Ok(json!({"locked": on}))
        }),
        cmd!("node.size", "Größe des Themas", ["Format", "Thema"], None, "{id|path|find?, width?: px|null (feste Textbreite, umbricht), height?: px|null (Mindesthöhe), padding?: px|null (Innenrand)}", always, |s, p| {
            let id = s.target(p)?;
            let n = &mut s.map.nodes[id];
            for (k, prop, lo, hi) in [("width", P_WIDTH, 20.0, 2000.0), ("height", P_HEIGHT, 8.0, 2000.0), ("padding", P_PADDING, 0.0, 80.0)] {
                if let Some(v) = num_prop(p, k, lo, hi)? {
                    n.set_prop(prop, v.as_deref());
                }
            }
            Ok(json!({"width": n.prop_f32(P_WIDTH), "height": n.prop_f32(P_HEIGHT), "padding": n.prop_f32(P_PADDING)}))
        }),
        cmd!("node.alignFree", "Freie Themen ausrichten", ["Start", "Anordnen"], None, "{ids: freie Themen, mode: left|right|center|top|bottom|middle|distributeH|distributeV, widths?: [px …], heights?: [px …]}", always, |s, p| {
            let ids: Vec<NodeId> = ids_param(s, p)?.into_iter().filter(|&i| s.map.nodes[i].free.is_some()).collect();
            if ids.len() < 2 {
                return Err("mindestens zwei freie Themen".into());
            }
            let mode = str_param(p, "mode").ok_or("`mode` fehlt")?;
            let size = |key: &str, i: usize, def: f32| {
                p.get(key)
                    .and_then(|a| a.get(i))
                    .and_then(Json::as_f64)
                    .filter(|x| x.is_finite())
                    .map_or(def, |x| x as f32)
            };
            // Lage = linke Kante, senkrechte Mitte
            let mut v: Vec<Free> = ids
                .iter()
                .enumerate()
                .map(|(k, &i)| {
                    let (x, y) = s.map.nodes[i].free.unwrap_or_default();
                    let w = size("widths", k, crate::layout::estimate_text_width(&s.map.nodes[i].text) + 24.0);
                    (i, x, y, w, size("heights", k, 30.0))
                })
                .collect();
            let fold = |f: fn(f32, f32) -> f32, g: &dyn Fn(&Free) -> f32, init: f32| v.iter().map(g).fold(init, f);
            match mode {
                "left" => {
                    let m = fold(f32::min, &|e| e.1, f32::MAX);
                    v.iter_mut().for_each(|e| e.1 = m);
                }
                "right" => {
                    let m = fold(f32::max, &|e| e.1 + e.3, f32::MIN);
                    v.iter_mut().for_each(|e| e.1 = m - e.3);
                }
                "center" => {
                    let c = v.iter().map(|e| e.1 + e.3 / 2.0).sum::<f32>() / v.len() as f32;
                    v.iter_mut().for_each(|e| e.1 = c - e.3 / 2.0);
                }
                "middle" => {
                    let c = v.iter().map(|e| e.2).sum::<f32>() / v.len() as f32;
                    v.iter_mut().for_each(|e| e.2 = c);
                }
                "top" => {
                    let m = fold(f32::min, &|e| e.2 - e.4 / 2.0, f32::MAX);
                    v.iter_mut().for_each(|e| e.2 = m + e.4 / 2.0);
                }
                "bottom" => {
                    let m = fold(f32::max, &|e| e.2 + e.4 / 2.0, f32::MIN);
                    v.iter_mut().for_each(|e| e.2 = m - e.4 / 2.0);
                }
                "distributeH" => {
                    v.sort_by(|a, b| a.1.total_cmp(&b.1));
                    let (a, b) = (v[0].1, v[v.len() - 1].1);
                    let step = (b - a) / (v.len() - 1) as f32;
                    v.iter_mut().enumerate().for_each(|(k, e)| e.1 = a + step * k as f32);
                }
                "distributeV" => {
                    v.sort_by(|a, b| a.2.total_cmp(&b.2));
                    let (a, b) = (v[0].2, v[v.len() - 1].2);
                    let step = (b - a) / (v.len() - 1) as f32;
                    v.iter_mut().enumerate().for_each(|(k, e)| e.2 = a + step * k as f32);
                }
                m => return Err(format!("unbekannte Ausrichtung „{m}“")),
            }
            for (i, x, y, _, _) in v {
                s.map.nodes[i].free = Some((x, y));
            }
            Ok(json!({"count": ids.len()}))
        }),
        // ----- Einfügen -----
        cmd!("edit.addMultiple", "Mehrere Themen", ["Einfügen", "Thema"], Some("Cmd+M"), "{id|path|find?: Elternpunkt, text: Zeilen (Einrückung = Ebene)} – jede Zeile ein Unterpunkt", always, |s, p| {
            let parent = s.target(p)?;
            let text = str_param(p, "text").ok_or("`text` fehlt")?;
            let subs = parse_outline(text);
            if subs.is_empty() {
                return Err("keine Zeilen".into());
            }
            let mut ids = Vec::new();
            for m in &subs {
                ids.push(graft(&mut s.map, parent, m, None));
            }
            s.map.nodes[parent].folded = false;
            s.sel = ids[0];
            Ok(json!({"ids": ids}))
        }),
        cmd!(
            "edit.pasteSpecial",
            "Inhalte einfügen",
            ["Start", "Zwischenablage"],
            Some("Cmd+Alt+V"),
            "{id|path|find?: Ziel, text: string, as: outline|single|lines|table|plain} – Gliederung, ein Thema, je Zeile ein Thema, Tabelle im Punkt oder nur Text in den Punkt",
            always,
            |s, p| {
                let target = s.target(p)?;
                let text = crate::model::clean_text(str_param(p, "text").ok_or("`text` fehlt")?);
                let mode = str_param(p, "as").unwrap_or("outline");
                let ids: Vec<NodeId> = match mode {
                    "outline" => parse_outline(&text).iter().map(|m| graft(&mut s.map, target, m, None)).collect(),
                    "single" => vec![s.map.add_child(target, text.trim())],
                    "lines" => text
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(|l| s.map.add_child(target, l))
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
                        let id = s.map.add_child(target, "");
                        s.map.nodes[id].table = Some(t);
                        vec![id]
                    }
                    m => return Err(format!("unbekannte Art „{m}“ (outline, single, lines, table, plain)")),
                };
                if ids.is_empty() {
                    return Err("nichts zum Einfügen".into());
                }
                s.map.nodes[target].folded = false;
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
                    std::fs::write(to, &bytes).map_err(|e| format!("{to}: {e}"))?;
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
        cmd!("node.shadow", "Schatten", ["Format", "Thema"], None, "{id|path|find?, shadow?: bool (sonst umschalten)}", always, |s, p| {
            let id = s.target(p)?;
            let on = p.get("shadow").and_then(Json::as_bool).unwrap_or(s.map.nodes[id].prop(P_SHADOW) != Some("true"));
            s.map.nodes[id].set_prop(P_SHADOW, on.then_some("true"));
            Ok(json!({"shadow": on}))
        }),
        cmd!("node.border", "Rahmen", ["Format", "Thema"], None, "{id|path|find?, color?: #rrggbb|null, width?: 0–20|null, dash?: solid|dashed|dotted|null}", always, |s, p| {
            let id = s.target(p)?;
            edit_kv(s, id, P_BORDER, p, &[("color", "color"), ("width", "width"), ("dash", "dash")])
        }),
        cmd!("node.fill", "Füllung", ["Format", "Thema"], None, "{id|path|find?, gradient?: none|vertical|horizontal|radial|null, to?: #rrggbb|null (zweite Farbe), pattern?: none|stripes|dots|grid|cross|null}", always, |s, p| {
            let id = s.target(p)?;
            edit_kv(s, id, P_FILL, p, &[("gradient", "gradient"), ("to", "color"), ("pattern", "pattern")])
        }),
        cmd!("node.line", "Astlinie", ["Format", "Astfarbe"], None, "{id|path|find?, width?: 0–20|null, dash?: solid|dashed|dotted|null, arrow?: bool|null} – Linie vom Elternpunkt zu diesem Punkt", not_root, |s, p| {
            let id = s.target(p)?;
            edit_kv(s, id, P_LINE, p, &[("width", "width"), ("dash", "dash"), ("arrow", "bool")])
        }),
        cmd!("node.shape", "Form des Themas", ["Format", "Thema"], None, "{id|path|find?, shape: underline|rounded|rect|capsule|plain|ellipse|diamond|hexagon|cloud|sticky|parallelogram|octagon|arrow|speech|cylinder|wave|null} – eigene Form statt der des Designs", always, |s, p| {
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
        // ----- Tags -----
        cmd!(query "inspect.tags", "Tags auflisten", [], None, "{} – alle Tags der Map mit Anzahl", always, |s, _| {
            let mut v: Vec<(String, usize)> = Vec::new();
            for i in s.map.preorder() {
                for t in s.map.nodes[i].tags() {
                    match v.iter_mut().find(|(a, _)| a.eq_ignore_ascii_case(&t)) {
                        Some(e) => e.1 += 1,
                        None => v.push((t, 1)),
                    }
                }
            }
            v.sort_by_key(|a| a.0.to_lowercase());
            Ok(json!(v.into_iter().map(|(t, n)| json!({"tag": t, "count": n})).collect::<Vec<_>>()))
        }),
        cmd!("tags.rename", "Tag umbenennen", ["Einfügen", "Tags"], None, "{from: Tag, to: Tag (leer = löschen)} – in der ganzen Map", always, |s, p| {
            let from = str_param(p, "from").ok_or("`from` fehlt")?.trim().to_string();
            let to = str_param(p, "to").unwrap_or("").trim().to_string();
            let mut count = 0;
            for i in s.map.preorder() {
                let tags = s.map.nodes[i].tags();
                if !tags.iter().any(|t| t.eq_ignore_ascii_case(&from)) {
                    continue;
                }
                count += 1;
                let mut new: Vec<String> = Vec::new();
                for t in tags {
                    let t = if t.eq_ignore_ascii_case(&from) { to.clone() } else { t };
                    if !t.is_empty() && !new.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                        new.push(t);
                    }
                }
                s.map.nodes[i].set_attr(TAGS, Some(&new.join(", ")));
            }
            if count == 0 {
                return Err(format!("kein Punkt mit dem Tag „{from}“"));
            }
            Ok(json!({"changed": count}))
        }),
        // ----- Datei -----
        cmd!("file.merge", "Dateien zusammenführen", ["Datei"], None, "{path: Datei (jedes lesbare Format), as?: branch|pages} – als Hauptast oder als weitere Seiten einfügen", always, |s, p| {
            let path = str_param(p, "path").ok_or("`path` fehlt")?;
            #[cfg(not(target_arch = "wasm32"))]
            {
                let other = crate::import::import_file(std::path::Path::new(path))?;
                match str_param(p, "as").unwrap_or("branch") {
                    "pages" => {
                        let mut all = vec![other.clone()];
                        let mut o = other;
                        all.extend(std::mem::take(&mut o.pages).into_iter().map(|pg| pg.map));
                        let n = all.len();
                        for (k, mut m) in all.into_iter().enumerate() {
                            m.pages.clear();
                            let title = if k == 0 {
                                if o.page_title.is_empty() {
                                    m.nodes[m.root].text.clone()
                                } else {
                                    o.page_title.clone()
                                }
                            } else {
                                m.page_title.clone()
                            };
                            m.page_index = 0;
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
        cmd!(query "file.exportBranch", "Ast exportieren", ["Datei"], None, "{id|branch|find?: Ast (branch = Pfad wie „2/1“), format: md|opml|html|mm|txt|docx|xlsx|pptx|xmind|mmap|json|km|ics, path?: Zieldatei} – nur dieser Ast als eigene Map", always, |s, p| {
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
            let sub = subtree(&s.map, id);
            let mut tmp = Session::new(sub);
            let mut q = p.clone();
            if let Some(o) = q.as_object_mut() {
                o.remove("id");
                o.remove("find");
                o.remove("branch");
                o.insert("pages".into(), json!("current"));
            }
            tmp.execute("file.export", q)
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
                let t = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
                let m = crate::mm::parse(&t).map_err(|e| e.0)?;
                s.map = m;
                s.sel = s.map.root;
                Ok(json!({"restored": name}))
            }
            #[cfg(target_arch = "wasm32")]
            {
                let _ = (path, name);
                Err("geht hier nicht".into())
            }
        }),
        cmd!(query "file.exportBatch", "Stapelexport", ["Datei"], None, "{files: [Pfade], format: wie file.export, dir: Zielordner, pages?: current|all} – jede Datei einzeln exportieren", always, |_, p| {
            let files: Vec<String> = p.get("files").and_then(Json::as_array).ok_or("`files` fehlt")?.iter().filter_map(|v| v.as_str().map(String::from)).collect();
            let fmt = str_param(p, "format").ok_or("`format` fehlt")?.to_lowercase();
            let dir = str_param(p, "dir").ok_or("`dir` fehlt")?;
            #[cfg(not(target_arch = "wasm32"))]
            {
                std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
                let mut done = Vec::new();
                let mut failed = Vec::new();
                for f in files {
                    let path = std::path::Path::new(&f);
                    let stem = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "map".into());
                    let out = std::path::Path::new(dir).join(format!("{stem}.{fmt}"));
                    let r = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")) { Session::open(path) } else { crate::import::import_file(path).map(Session::new) };
                    match r.and_then(|mut s| s.execute("file.export", json!({"format": fmt, "path": out.display().to_string(), "pages": str_param(p, "pages").unwrap_or("all")}))) {
                        Ok(_) => done.push(out.display().to_string()),
                        Err(e) => failed.push(json!({"file": f, "error": e})),
                    }
                }
                Ok(json!({"written": done, "failed": failed}))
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
                    s.map = m;
                    s.path = None;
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

/// Freies Thema beim Ausrichten: (id, x, y, Breite, Höhe).
type Free = (NodeId, f32, f32, f32, f32);

/// Formen, die ein Thema einzeln bekommen kann.
pub const SHAPES: &[&str] = &["underline", "rounded", "rect", "capsule", "plain", "ellipse", "diamond", "hexagon", "cloud", "sticky", "parallelogram", "octagon", "arrow", "speech", "cylinder", "wave"];

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Session {
        let mut s = Session::default();
        let a = s.map.add_child(0, "A");
        let b = s.map.add_child(0, "B");
        s.map.add_child(a, "A1");
        s.map.add_child(a, "A2");
        s.map.add_child(b, "B1");
        s
    }

    #[test]
    fn selection_commands() {
        let mut s = sample();
        let r = s.execute("select.sameLevel", json!({"path": "0/0"})).unwrap();
        assert_eq!(r["count"], 3);
        let r = s.execute("select.nextLevel", json!({"ids": [0]})).unwrap();
        assert_eq!(r["count"], 2);
        let r = s.execute("select.sameType", json!({"path": "0"})).unwrap();
        assert_eq!(r["count"], 2);
        let r = s.execute("select.invert", json!({"ids": [0]})).unwrap();
        assert_eq!(r["count"], 5);
        let r = s.execute("select.branch", json!({"path": "0"})).unwrap();
        assert_eq!(r["count"], 3);
        s.execute("node.callout", json!({"path": "1", "text": "x"})).ok();
        assert!(s.execute("select.with", json!({"what": "locked"})).is_err());
    }

    #[test]
    fn move_split_merge_lock() {
        let mut s = sample();
        s.execute("node.moveBottom", json!({"path": "0"})).unwrap();
        assert_eq!(s.map.nodes[s.map.nodes[0].children[1]].text, "A");
        s.execute("node.moveTop", json!({"find": "A"})).unwrap();
        assert_eq!(s.map.nodes[s.map.nodes[0].children[0]].text, "A");
        s.execute("node.edit", json!({"find": "A1", "newText": "x\ny\nz"})).unwrap();
        let r = s.execute("node.split", json!({"find": "x\ny\nz"})).unwrap();
        assert_eq!(r["ids"].as_array().unwrap().len(), 3);
        let ids: Vec<u64> = r["ids"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
        s.execute("node.merge", json!({"ids": ids, "sep": " "})).unwrap();
        assert!(s.map.nodes.iter().any(|n| n.alive && n.text == "x y z"));
        s.execute("node.lock", json!({"find": "B"})).unwrap();
        assert!(s.execute("node.delete", json!({"find": "B"})).is_err());
        assert!(s.execute("node.edit", json!({"find": "B", "newText": "C"})).is_err());
        s.execute("node.lock", json!({"find": "B", "locked": false})).unwrap();
        s.execute("node.edit", json!({"find": "B", "newText": "C"})).unwrap();
        // gesperrter Unterpunkt schützt beim Löschen den Ast
        s.execute("node.lock", json!({"find": "B1"})).unwrap();
        assert!(s.execute("node.delete", json!({"find": "C"})).is_err());
    }

    #[test]
    fn paste_special_and_multiple() {
        let mut s = sample();
        let r = s.execute("edit.addMultiple", json!({"text": "eins\n  zwei\ndrei"})).unwrap();
        assert_eq!(r["ids"].as_array().unwrap().len(), 2);
        s.execute("edit.pasteSpecial", json!({"path": "0", "text": "a;b\n1;2", "as": "table"})).unwrap();
        assert!(s.map.nodes.iter().any(|n| n.table.as_ref().is_some_and(|t| t.len() == 2)));
        let r = s.execute("edit.pasteSpecial", json!({"path": "1", "text": "x\ny", "as": "lines"})).unwrap();
        assert_eq!(r["ids"].as_array().unwrap().len(), 2);
        s.execute("node.copyInto", json!({"path": "0", "to": "1"})).unwrap();
        assert_eq!(s.map.nodes[s.map.nodes[0].children[1]].children.len(), 4);
    }

    #[test]
    fn script_and_props_roundtrip() {
        assert_eq!(script_text("H2O x2", "sub").as_deref(), Some("H₂O x₂"));
        assert_eq!(script_text("x²", "normal").as_deref(), Some("x2"));
        assert_eq!(script_text("m2", "super").as_deref(), Some("m²"));
        let mut s = sample();
        s.execute("node.border", json!({"path": "0", "color": "#ff0000", "width": 2, "dash": "dashed"}))
            .unwrap();
        s.execute("node.shadow", json!({"path": "0"})).unwrap();
        s.execute("node.size", json!({"path": "0", "width": 200})).unwrap();
        s.execute("node.line", json!({"path": "0", "arrow": true, "dash": "dotted"})).unwrap();
        s.execute("node.shape", json!({"path": "0", "shape": "hexagon"})).unwrap();
        assert!(s.execute("node.border", json!({"path": "0", "dash": "wellig"})).is_err());
        let text = crate::mm::write(&s.map);
        let m = crate::mm::parse(&text).unwrap();
        let n = &m.nodes[m.nodes[0].children[0]];
        assert_eq!(n.prop(P_SHADOW), Some("true"));
        assert_eq!(n.prop_f32(P_WIDTH), Some(200.0));
        assert_eq!(kv_get(&kv(n.prop(P_BORDER)), "dash"), Some("dashed"));
        assert_eq!(kv_get(&kv(n.prop(P_LINE)), "arrow"), Some("true"));
        assert_eq!(n.prop(P_SHAPE), Some("hexagon"));
    }

    #[test]
    fn tags_links_formats() {
        let mut s = sample();
        s.execute("node.tags", json!({"find": "A", "tags": "rot, blau"})).unwrap();
        s.execute("node.tags", json!({"find": "B", "tags": "Rot"})).unwrap();
        let r = s.execute("inspect.tags", json!({})).unwrap();
        assert_eq!(r[1]["count"], 2);
        s.execute("tags.rename", json!({"from": "rot", "to": "grün"})).unwrap();
        assert!(s.map.nodes.iter().filter(|n| n.alive).any(|n| n.tags() == vec!["grün", "blau"]));
        s.execute("node.linkBoth", json!({"find": "A", "target": "1"})).unwrap();
        let b = s.map.nodes[0].children[1];
        assert!(s.map.nodes[b].link.as_deref().is_some_and(|l| l.starts_with('#')));
        // JSON und km hin und zurück
        let j = json_tree(&s.map);
        let m = from_json_tree(&j).unwrap();
        assert_eq!(m.count(), s.map.count());
        let k: Json = serde_json::from_str(&km(&s.map)).unwrap();
        assert_eq!(from_km(&k).unwrap().count(), s.map.count());
        // Termine
        s.execute("node.task", json!({"find": "A", "end": "2026-12-31"})).unwrap();
        let cal = ics(&s.map);
        assert!(cal.contains("DTEND;VALUE=DATE:20270101"));
        assert!(cal.contains("SUMMARY:A"));
    }

    #[test]
    fn html_import() {
        let m = from_html("<html><title>T</title><h1>Projekt</h1><h2>Teil &amp; Plan</h2><ul><li>eins<ul><li>zwei</li></ul></li><li>drei</li></ul><script>x</script></html>", "T");
        let texts: Vec<&str> = m.preorder().into_iter().map(|i| m.nodes[i].text.as_str()).collect();
        assert!(texts.contains(&"Teil & Plan"), "{texts:?}");
        assert!(texts.contains(&"zwei"));
        assert!(!texts.iter().any(|t| t.contains('x') && t.len() == 1));
    }

    #[test]
    fn align_free_topics() {
        let mut s = Session::default();
        let a = s.execute("node.addFloating", json!({"x": 10, "y": 0})).unwrap()["id"].as_u64().unwrap();
        let b = s.execute("node.addFloating", json!({"x": 50, "y": 100})).unwrap()["id"].as_u64().unwrap();
        let c = s.execute("node.addFloating", json!({"x": 90, "y": 400})).unwrap()["id"].as_u64().unwrap();
        s.execute("node.alignFree", json!({"ids": [a, b, c], "mode": "left"})).unwrap();
        assert!(s.map.nodes.iter().filter(|n| n.free.is_some()).all(|n| n.free.unwrap().0 == 10.0));
        s.execute("node.alignFree", json!({"ids": [a, b, c], "mode": "distributeV"})).unwrap();
        assert_eq!(s.map.nodes[b as usize].free.unwrap().1, 200.0);
    }

    #[test]
    fn versions_and_merge() {
        let dir = std::env::temp_dir().join(format!("mindfrei-more-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("a.mm");
        let mut s = sample();
        s.save_to(f.clone()).unwrap();
        s.execute("file.backup", json!({})).unwrap();
        let v = s.execute("file.versions", json!({})).unwrap();
        let name = v["versions"][0].as_str().unwrap().to_string();
        s.execute("node.edit", json!({"find": "A", "newText": "geändert"})).unwrap();
        s.execute("file.restoreVersion", json!({"name": name})).unwrap();
        assert!(s.map.nodes.iter().any(|n| n.alive && n.text == "A"));
        assert!(s.execute("file.restoreVersion", json!({"name": "../x.mm"})).is_err());
        let before = s.map.count();
        s.execute("file.merge", json!({"path": f.display().to_string()})).unwrap();
        assert_eq!(s.map.count(), before * 2);
        s.execute("file.merge", json!({"path": f.display().to_string(), "as": "pages"})).unwrap();
        assert_eq!(s.map.page_count(), 2);
        let r = s
            .execute("file.exportBatch", json!({"files": [f.display().to_string()], "format": "md", "dir": dir.join("out").display().to_string()}))
            .unwrap();
        assert_eq!(r["written"].as_array().unwrap().len(), 1);
        let r = s.execute("file.exportBranch", json!({"branch": "0", "format": "md"})).unwrap();
        assert!(r["content"].to_string().contains("A1"), "{r}");
        let sub = dir.join("ordner");
        std::fs::create_dir_all(sub.join("innen")).unwrap();
        std::fs::write(sub.join("innen/datei.txt"), "x").unwrap();
        s.execute("file.importFolder", json!({"path": sub.display().to_string()})).unwrap();
        assert_eq!(s.map.count(), 3);
        let att = dir.join("anhang.txt");
        std::fs::write(&att, "Hallo").unwrap();
        s.execute("node.attachment", json!({"file": att.display().to_string()})).unwrap();
        let back = dir.join("zurueck.txt");
        s.execute("node.attachment", json!({"save": "anhang.txt", "to": back.display().to_string()}))
            .unwrap();
        assert_eq!(std::fs::read_to_string(back).unwrap(), "Hallo");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests_tasks {
    use super::*;

    #[test]
    fn kanban_sort_milestone_workdays_csv() {
        let mut s = Session::new(Map::new("Board"));
        let col = s.execute("node.addChild", json!({"id": 0, "text": "Offen"})).unwrap()["id"].as_u64().unwrap() as usize;
        for (t, end, prio) in [("Zeta", "2026-03-10", "full-3"), ("Alpha", "2026-03-02", "full-1"), ("Mitte", "2026-03-05", "full-2")] {
            let id = s.execute("node.addChild", json!({"id": col, "text": t})).unwrap()["id"].as_u64().unwrap() as usize;
            s.map.nodes[id].set_attr(crate::model::TASK_START, Some("2026-03-02"));
            s.map.nodes[id].set_attr(crate::model::TASK_END, Some(end));
            s.map.nodes[id].icons.push(prio.into());
        }
        let names = |s: &Session| s.map.nodes[col].children.iter().map(|&c| s.map.nodes[c].text.clone()).collect::<Vec<_>>();
        s.execute("kanban.sort", json!({"by": "text"})).unwrap();
        assert_eq!(names(&s), ["Alpha", "Mitte", "Zeta"]);
        s.execute("kanban.sort", json!({"by": "due", "desc": true})).unwrap();
        assert_eq!(names(&s), ["Zeta", "Mitte", "Alpha"]);
        s.execute("kanban.sort", json!({"by": "priority", "column": "Offen"})).unwrap();
        assert_eq!(names(&s), ["Alpha", "Mitte", "Zeta"]);
        assert!(s.execute("kanban.sort", json!({"by": "farbe"})).is_err());
        // Alpha: Start = Ende → Meilenstein; 2.–10. März 2026 (Mo–Di der übernächsten Woche) = 7 Arbeitstage
        let enc = "layout=sunburst;shape=rect;line=straight;numbering=true;rainbow=false;coloredLines=true";
        s.execute("style.apply", json!({"style": enc})).unwrap();
        assert_eq!(s.map.style.layout, crate::model::LayoutKind::Sunburst);
        assert!(s.map.style.numbering);
        assert!(s.execute("style.apply", json!({"style": "quatsch"})).is_err());
        let alpha = s.map.nodes[col].children[0];
        assert!(is_milestone(&s.map.nodes[alpha]));
        assert_eq!(workdays(day_number("2026-03-02").unwrap(), day_number("2026-03-10").unwrap()), 7);
        assert_eq!(day_number("1970-01-01"), Some(0));
        let zeta = s.map.nodes[col].children[2];
        s.execute("task.milestone", json!({"id": zeta})).unwrap();
        assert!(is_milestone(&s.map.nodes[zeta]));
        let t = s.execute("inspect.tasks", json!({})).unwrap();
        assert_eq!(t["tasks"].as_array().unwrap().len(), 3);
        let csv = tasks_csv(&s.map);
        assert!(csv.contains("\"Zeta\";2;2026-03-02;2026-03-10;7;;\"\";ja"), "{csv}");
        let bytes = crate::export::document(&s.map, "csv", crate::export::Scope::Current, None).unwrap();
        assert!(String::from_utf8(bytes).unwrap().starts_with('\u{feff}'));
    }
}
