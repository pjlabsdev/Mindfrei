//! Weitere Befehle: Auswahl, Themen-Werkzeuge, Spezial-Einfügen, Sperren, Größe und Aussehen
//! einzelner Punkte, Anhänge, Tag-Verwaltung, Dateien zusammenführen, Versionen und Stapelexport.
//! Sie stehen wie alle Befehle in der Registry ([`crate::engine::command_specs`]).

use crate::engine::{always, cmd, color_param, graft, not_root, parse_outline, str_param, subtree, CommandSpec, Result, Session};
use crate::model::{Map, NodeId, P_ATTACH, P_BORDER, P_FILL, P_HEIGHT, P_LINE, P_LOCKED, P_MILESTONE, P_MOTIF, P_PADDING, P_SHADOW, P_SHAPE, P_WIDTH, TAGS};
use serde_json::{json, Value as Json};

mod add_files;
pub use add_files::is_image;
mod versions;
mod calendar;
mod html_in;
mod tree_formats;
pub(crate) use html_in::decode_entities;
#[cfg(not(target_arch = "wasm32"))]
mod docx_in;
#[cfg(not(target_arch = "wasm32"))]
pub use docx_in::from_docx;
pub use versions::*;
pub use calendar::ics;
pub use html_in::from_html;
pub use tree_formats::*;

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
    "node.makeMain",
    "node.reparent",
    "node.addParent",
    "node.move",
    "node.float",
    "node.attach",
    "node.split",
    // node.merge prüft selbst alle beteiligten Themen (nicht die Auswahl)
    "edit.cut",
    "node.changeCase",
    "node.table",
    "node.clipart",
    "node.formula",
    "kanban.move",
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

/// Abkürzungen, nach deren Punkt der Satz weitergeht.
const SHORT: [&str; 22] = ["dr", "prof", "mag", "ing", "nr", "st", "ca", "mio", "mrd", "bzw", "inkl", "exkl", "evtl", "ggf", "vgl", "max", "min", "tel", "str", "mr", "mrs", "vs"];

/// Text in Sätze teilen. Punkte in Zahlen, Daten, Adressen und Abkürzungen („3.5“, „30. Dezember“,
/// „z. B.“) beenden keinen. Aneinandergereiht ergeben die Teile wieder den Text.
pub fn sentences(t: &str) -> Vec<String> {
    let c: Vec<char> = t.chars().collect();
    let (mut out, mut from) = (Vec::new(), 0);
    for i in 0..c.len() {
        let stop = matches!(c[i], '.' | '!' | '?' | ';' | '…') || c[i] == '\n';
        // „?!“ und „Halt!“ mit dem Zeichen danach
        let end = i + 1 + c[i + 1..].iter().take_while(|c| matches!(c, '.' | '!' | '?' | '…' | '“' | '”' | '"' | '»' | ')')).count();
        if !stop || end <= from || c[i] != '\n' && c.get(end).is_some_and(|c| !c.is_whitespace()) {
            continue;
        }
        if c[i] == '.' && end == i + 1 {
            let before: Vec<char> = c[from..i].iter().rev().take_while(|c| c.is_alphanumeric()).copied().collect();
            let word: String = before.iter().rev().collect::<String>().to_lowercase();
            let goes_on = c[end..].iter().find(|c| !c.is_whitespace()).is_some_and(|c| c.is_lowercase());
            let number = !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()) && word.len() <= 2;
            if end < c.len() && (goes_on || number || before.len() == 1 || SHORT.contains(&word.as_str())) {
                continue;
            }
        }
        out.push(c[from..end].iter().collect());
        from = end;
    }
    out.push(c[from..].iter().collect());
    out
}

/// Text an Zeilen oder an einem Trennzeichen teilen.
fn split_text(t: &str, sep: Option<&str>) -> Vec<String> {
    let parts: Vec<String> = match sep {
        Some("sentences") => sentences(t),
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

/// Stehen im Text Zeichen, die sich hoch- oder tiefstellen lassen?
pub fn scriptable(t: &str) -> bool {
    ["super", "sub"].iter().any(|m| script_text(t, m).is_some_and(|s| s != t))
}

/// Ob hoch- oder tiefgestellte Zeichen im Text stehen: `super`, `sub`, sonst (auch gemischt) `normal`.
pub fn script_mode(t: &str) -> &'static str {
    let has = |set: &[(char, char)]| t.chars().any(|c| set.iter().any(|(_, s)| *s == c));
    match (has(&SUPER), has(&SUB)) {
        (true, false) => "super",
        (false, true) => "sub",
        _ => "normal",
    }
}

/// Tabelle aus Text mit Tabulatoren, Semikolons oder Kommas (erste Zeile = Kopf), ohne leere Zeilen.
pub fn parse_table(t: &str) -> Option<Vec<Vec<String>>> {
    let mut rows = crate::model::parse_table(t).ok()?;
    rows.retain(|r| r.iter().any(|c| !c.is_empty()));
    rows.first().is_some_and(|r| r.len() >= 2).then_some(rows)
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
pub(crate) fn set_kv(v: &mut Vec<(String, String)>, k: &str, val: Option<String>) {
    v.retain(|(a, _)| a != k);
    if let Some(x) = val {
        v.push((k.into(), x));
    }
}
pub(crate) fn kv_text(v: &[(String, String)]) -> Option<String> {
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
                "percent" => format!("{}", x.as_f64().filter(|f| f.is_finite()).ok_or(format!("`{k}`: Zahl von 0 bis 100 erwartet"))?.clamp(0.0, 100.0) as f32),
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
        set_kv(&mut v, k, val);
    }
    let enc = kv_text(&v);
    s.map.nodes[id].set_prop(prop, enc.as_deref());
    Ok(json!({ prop.trim_start_matches("MINDFREI_").to_lowercase(): enc }))
}

/// Liest eine Datei (relativ zur Map-Datei) für einen Anhang.
#[cfg(not(target_arch = "wasm32"))]
fn read_attachment(s: &Session, file: &str) -> Result<(String, Vec<u8>)> {
    let path = std::path::Path::new(file);
    let path = match (path.is_relative(), s.folder()) {
        (true, Some(dir)) if dir.join(path).exists() => dir.join(path),
        _ => path.to_path_buf(),
    };
    let meta = std::fs::metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.len() > MAX_ATTACH as u64 {
        return Err(format!("Anhänge bis {} MB", MAX_ATTACH / 1_000_000));
    }
    let bytes = crate::disk::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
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

mod cmd_select;
mod cmd_tools;
mod cmd_insert;
mod cmd_file;

pub fn specs() -> Vec<CommandSpec> {
    cmd_select::specs()
        .into_iter()
        .chain(cmd_tools::specs())
        .chain(cmd_insert::specs())
        .chain(cmd_file::specs())
        .chain(add_files::specs())
        .collect()
}

/// Freies Thema beim Ausrichten: (id, x, y, Breite, Höhe).
type Free = (NodeId, f32, f32, f32, f32);

/// Formen, die ein Thema einzeln bekommen kann.
pub const SHAPES: &[&str] = &["underline", "rounded", "rect", "capsule", "plain", "ellipse", "diamond", "hexagon", "cloud", "sticky", "parallelogram", "octagon", "arrow", "speech", "cylinder", "wave", "circle", "flower", "burst", "heart", "leaf", "star", "tag", "triangle"];

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tests_tasks;
