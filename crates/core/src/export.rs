//! Export nach Markdown, OPML und HTML (Bilder: siehe `app::draw`).

use crate::mm::escape;
use crate::model::{Map, NodeId};

mod details;
mod gantt;
mod selection;
mod targets;
mod view;
pub use gantt::{GanttLook, GanttScale, GanttSummary};
pub(crate) use details::{below, named, told, ATTACHMENT, CALLOUT, FORMULA, SUMMARY};
pub use details::{details, has_details, readable, rest};
mod sheets;
pub use sheets::{grid as sheet_grid, SheetPick, PER_SHEET};
pub use selection::{Selection, Timeline, SELECTION_KEYS};
pub use targets::{existing, plan, same_file, write, Overwrite};
pub use view::{Part, View};

/// Welche Seiten einer Datei exportiert werden.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Scope {
    /// nur die gerade offene Seite
    #[default]
    Current,
    /// alle Seiten der Datei in ihrer Reihenfolge
    All,
}

impl Scope {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "current" | "aktuell" => Some(Scope::Current),
            "all" | "alle" => Some(Scope::All),
            _ => None,
        }
    }
}

/// Seiten in Dateireihenfolge mit Namen; die aktuelle ist `map` selbst.
pub fn pages(map: &Map, scope: Scope) -> Vec<(String, &Map)> {
    if scope == Scope::Current {
        return vec![(map.title_of_page(), map)];
    }
    let titles = map.page_titles();
    let at = map.page_index.min(map.pages.len());
    let mut v: Vec<&Map> = map.pages.iter().map(|p| &p.map).collect();
    v.insert(at, map);
    titles.into_iter().zip(v).collect()
}

/// Formate, die nur mit dem Zeichenkern der Oberfläche entstehen (Bild, Vektorgrafik, PDF).
pub const RENDERED: [&str; 11] = ["png", "jpg", "bmp", "tiff", "webp", "svg", "pdf", "jpeg", "gif", "eps", "ps"];

/// Alle Exportformate, die nicht gezeichnet werden.
pub const DOCUMENTS: [&str; 16] = ["md", "opml", "html", "txt", "mm", "docx", "xlsx", "pptx", "xmind", "mmap", "markdown", "json", "km", "ics", "csv", "enex"];

/// Inhalt einer Exportdatei für Text- und Office-Formate. `pngs`: Bild je Seite für PowerPoint.
/// `mm` enthält immer alle Seiten (es ist das eigene Dateiformat).
pub fn document(map: &Map, format: &str, scope: Scope, pngs: Option<&[Vec<u8>]>) -> Result<Vec<u8>, String> {
    #[cfg(target_arch = "wasm32")]
    let _ = pngs;
    // Verweise auf Quellen gehören in Dokumenten zum Text
    let spelled = if matches!(format, "md" | "markdown" | "html" | "txt" | "outline" | "docx" | "pptx") { crate::sources::spelled_out(map) } else { None };
    let map = spelled.as_ref().unwrap_or(map);
    let list = pages(map, scope);
    let maps: Vec<&Map> = list.iter().map(|p| p.1).collect();
    let join = |f: &dyn Fn(&Map) -> String| maps.iter().map(|m| f(m)).collect::<Vec<_>>().join("\n");
    Ok(match format {
        "md" | "markdown" => markdown_pages(&maps).into_bytes(),
        "opml" => opml_pages(&maps).into_bytes(),
        "html" => html_pages(&maps).into_bytes(),
        "txt" | "outline" => join(&|m| crate::engine::outline_text(m, m.root)).into_bytes(),
        "mm" => crate::mm::write(map).into_bytes(),
        "csv" => crate::more::tasks_csv(&maps).into_bytes(),
        "json" => crate::more::json_pages(&list).into_bytes(),
        "km" => {
            if maps.len() > 1 {
                return Err(".km-Dateien haben nur eine Seite – bitte nur die aktuelle Seite exportieren".into());
            }
            crate::more::km(map).into_bytes()
        }
        "ics" => {
            // jede Seite behält ihre Nummer, auch allein: sonst stünde ihr Termin danach zweimal im Kalender
            let first = if scope == Scope::Current { map.page_index.min(map.pages.len()) } else { 0 };
            crate::more::ics(&maps, first).into_bytes()
        }
        "enex" => crate::formats::to_enex_pages(&maps).into_bytes(),
        #[cfg(not(target_arch = "wasm32"))]
        "docx" => crate::office::docx_pages(&maps)?,
        #[cfg(not(target_arch = "wasm32"))]
        "xlsx" => crate::office::xlsx_pages(&list)?,
        #[cfg(not(target_arch = "wasm32"))]
        "xmind" => crate::office::xmind_pages(&list)?,
        #[cfg(not(target_arch = "wasm32"))]
        "pptx" => {
            let slides: Vec<(&Map, Option<&[u8]>)> = maps.iter().enumerate().map(|(i, m)| (*m, pngs.and_then(|p| p.get(i)).map(Vec::as_slice))).collect();
            crate::office::pptx_pages(&slides)?
        }
        #[cfg(not(target_arch = "wasm32"))]
        "mmap" => {
            if maps.len() > 1 {
                return Err("MindManager-Dateien haben nur eine Seite – bitte nur die aktuelle Seite exportieren".into());
            }
            crate::office::mmap(map)?
        }
        other if RENDERED.contains(&other) => return Err(format!("„{other}“ wird gezeichnet und braucht die Oberfläche bzw. mindfrei-cli")),
        other => return Err(format!("unbekanntes Format „{other}“")),
    })
}

/// Excel-Arbeitsmappe mit den gewählten Ansichten; `None` bei allen anderen Formaten.
pub fn workbook(map: &Map, format: &str, sel: &Selection) -> Option<Result<Vec<u8>, String>> {
    #[cfg(not(target_arch = "wasm32"))]
    if format == "xlsx" {
        return Some(crate::office::workbook(map, sel));
    }
    let _ = (map, format, sel);
    None
}

/// Dateiname der Seite `i` von `total`: bei mehreren Dateien `name-1.png`, `name-2.png` …
pub fn numbered_path(path: &std::path::Path, i: usize, total: usize) -> std::path::PathBuf {
    if total <= 1 {
        return path.to_path_buf();
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let name = match path.extension() {
        Some(e) => format!("{stem}-{}.{}", i + 1, e.to_string_lossy()),
        None => format!("{stem}-{}", i + 1),
    };
    path.with_file_name(name)
}

/// Nur ungefährliche Link-Schemata nach außen geben (kein javascript: o. Ä.).
pub fn safe_link(l: &str) -> Option<&str> {
    let low = l.trim().to_ascii_lowercase();
    let ok = ["http://", "https://", "mailto:", "tel:", "file:", "#", "./", "../", "/"].iter().any(|p| low.starts_with(p)) || !low.contains(':');
    ok.then_some(l.trim())
}

/// Der Link so, wie ein anderes Programm ihn öffnen kann: „www.beispiel.de“ wäre dort eine Datei neben dem
/// Dokument und „name@beispiel.de“ auch.
pub fn href(l: &str) -> Option<String> {
    match crate::links::address(l) {
        Some(u) => safe_link(&u).map(String::from),
        None => safe_link(l).map(String::from),
    }
}

pub(crate) fn md_escape(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    // nur Striche wären eine Trennlinie
    let line = t.find('-').filter(|_| t.chars().all(|c| c == '-' || c.is_whitespace()));
    for (i, c) in t.char_indices() {
        // „&amp;“ im Wortlaut wäre in Markdown ein „&“
        let entity = c == '&' && t[i..].find(';').is_some_and(|e| e < 12 && crate::mm::unescape(&t[i..=i + e]) != t[i..=i + e]);
        if entity || line == Some(i) || matches!(c, '\\' | '*' | '_' | '[' | ']' | '`' | '<' | '>' | '#' | '~') {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

/// Inhalt einer Zelle in einer Zeile mit `|`.
pub(crate) fn md_cell(t: &str) -> String {
    md_escape(t).replace('|', "\\|").replace('\n', "<br>")
}

pub fn markdown(map: &Map) -> String {
    markdown_pages(&[map])
}

/// Alle angegebenen Seiten untereinander. Punkte, zu denen ein Link führt, bekommen ein Sprungziel.
pub fn markdown_pages(maps: &[&Map]) -> String {
    let goals = crate::links::goals(maps);
    maps.iter().enumerate().map(|(i, _)| markdown_page((maps, i), &goals)).collect::<Vec<_>>().join("\n")
}

type Goals = std::collections::HashSet<(usize, NodeId)>;

fn markdown_page((maps, page): (&[&Map], usize), goals: &Goals) -> String {
    let map = maps[page];
    /// Notiz und alles, was in Markdown keinen eigenen Platz hat, als Zitat unter dem Punkt.
    fn quoted(map: &Map, id: NodeId, to: &crate::office::Leaving, pad: &str, s: &mut String) {
        let n = &map.nodes[id];
        let to = to.get(&id).into_iter().flatten().map(|(_, t)| ("Beziehung".to_string(), t.clone()));
        let more = below(n, true).into_iter().chain(to).map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>();
        let mut lines = n.note.lines().chain(more.iter().flat_map(|l| l.lines())).peekable();
        while let Some(l) = lines.next() {
            // zwei Leerzeichen halten den Umbruch, sonst liefen die Zeilen beim Anzeigen in eine
            let end = if !l.trim().is_empty() && lines.peek().is_some_and(|l| !l.trim().is_empty()) { "  " } else { "" };
            s.push_str(&format!("{pad}> {}{end}\n", l.trim_end()));
        }
    }
    /// Formel und Tabelle unter dem Punkt
    fn objects(n: &crate::model::Node, pad: &str, s: &mut String) {
        if let Some(f) = &n.formula {
            s.push_str(&format!("{pad}${}$\n", f.replace('$', "\\$")));
        }
        if let Some(t) = &n.table {
            let cell = |c: &String| md_cell(c);
            for (i, row) in t.iter().enumerate() {
                s.push_str(&format!("{pad}| {} |\n", row.iter().map(cell).collect::<Vec<_>>().join(" | ")));
                if i == 0 {
                    s.push_str(&format!("{pad}|{}\n", " --- |".repeat(row.len())));
                }
            }
        }
    }
    let root = &map.nodes[map.root];
    let label = |id: NodeId| -> String {
        let n = &map.nodes[id];
        let goal = if goals.contains(&(page, id)) { format!("<a id=\"{}\"></a>", escape(&anchor(maps, page, &n.uid))) } else { String::new() };
        let text = md_escape(&n.text.replace('\n', " "));
        let link = n.link.as_deref().and_then(|l| link_to(maps, page, l));
        goal + &match link {
            Some(l) if l.contains([' ', '(', ')']) => format!("[{text}](<{l}>)"),
            Some(l) => format!("[{text}]({l})"),
            None => text,
        }
    };
    let mut s = format!("# {}\n\n", label(map.root));
    let before = s.len();
    let to = crate::office::leaving(map);
    quoted(map, map.root, &to, "", &mut s);
    objects(root, "", &mut s);
    if s.len() > before {
        s.push('\n');
    }
    fn walk(map: &Map, id: NodeId, (to, label): (&crate::office::Leaving, &dyn Fn(NodeId) -> String), level: usize, s: &mut String) {
        for &c in &map.nodes[id].children {
            let n = &map.nodes[c];
            let text = label(c);
            if level == 0 {
                s.push_str(&format!("## {text}\n\n"));
            } else {
                s.push_str(&"  ".repeat(level - 1));
                s.push_str(&format!("- {text}\n"));
            }
            let pad = if level == 0 { String::new() } else { "  ".repeat(level) };
            quoted(map, c, to, &pad, s);
            objects(n, &pad, s);
            if level == 0 && (n.formula.is_some() || n.table.is_some()) {
                s.push('\n');
            }
            crate::model::deep(|| walk(map, c, (to, label), level + 1, s));
            if level == 0 {
                s.push('\n');
            }
        }
    }
    walk(map, map.root, (&to, &label), 0, &mut s);
    s
}

pub fn opml(map: &Map) -> String {
    opml_pages(&[map])
}

/// OPML mit allen angegebenen Seiten: je Seite ein oberster Eintrag.
pub fn opml_pages(maps: &[&Map]) -> String {
    let Some(first) = maps.first() else { return String::new() };
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\">\n<head><title>");
    s.push_str(&escape(&first.nodes[first.root].text));
    s.push_str("</title></head>\n<body>\n");
    fn walk(map: &Map, id: NodeId, d: usize, s: &mut String) {
        let n = &map.nodes[id];
        s.push_str(&"  ".repeat(d + 1));
        s.push_str(&format!("<outline text=\"{}\"", escape(&n.text)));
        let done = n.attr(crate::model::TASK_PROGRESS) == Some("100");
        let note = crate::carry::note(n, if done { &[crate::model::TASK_PROGRESS] } else { &[] });
        if !note.is_empty() {
            s.push_str(&format!(" _note=\"{}\"", escape(&note)));
        }
        if let Some(l) = crate::links::outside(n).and_then(href) {
            s.push_str(&format!(" url=\"{}\"", escape(&l)));
        }
        if done {
            s.push_str(" _complete=\"true\"");
        }
        if n.children.is_empty() {
            s.push_str("/>\n");
        } else {
            s.push_str(">\n");
            for &c in &n.children {
                crate::model::deep(|| walk(map, c, d + 1, s));
            }
            s.push_str(&"  ".repeat(d + 1));
            s.push_str("</outline>\n");
        }
    }
    for map in maps {
        walk(map, map.root, 0, &mut s);
    }
    s.push_str("</body>\n</opml>\n");
    s
}

/// Eigenständige HTML-Seite: aufklappbare Gliederung mit Notizen, Links, Aufgaben und Tags.
/// Bild, Formel und Tabelle eines Punkts als HTML (für den HTML-Export).
fn objects_html(n: &crate::model::Node) -> String {
    let mut s = String::new();
    if let Some(img) = n.image.as_deref().filter(|i| crate::media::is_embedded(i) || i.starts_with("https://")) {
        let shown = crate::imaging::rendered_uri(n);
        let alt = escape(crate::imaging::alt(n));
        s.push_str(&format!("<div class=\"leaf\"><img src=\"{}\" alt=\"{alt}\" style=\"max-width:320px;max-height:240px\"></div>", escape(shown.as_deref().unwrap_or(img))));
    }
    if let Some(f) = &n.formula {
        s.push_str(&format!("<div class=\"leaf\" title=\"{}\"><i>{}</i></div>", escape(f), escape(&crate::formula::to_text(f))));
    }
    if let Some(t) = crate::table::Table::of(n) {
        s.push_str(&t.html());
    }
    s
}

/// Beschriftungen, Kommentare, Anhänge, eigene Attribute und Beziehungen eines Punkts als HTML. Ein Klick
/// auf eine Beziehung springt zum anderen Punkt.
fn rest_html((maps, page): (&[&Map], usize), id: NodeId, to: &crate::office::Leaving) -> String {
    let map = maps[page];
    let line = |k: &str, v: String| format!("<div class=\"note\"><b>{}:</b> {v}</div>", escape(k));
    let rest = below(&map.nodes[id], false).into_iter().map(|(k, v)| line(&named(k), escape(&v)));
    let to = to.get(&id).into_iter().flatten().map(|(other, t)| {
        let (uid, t) = (&map.nodes[*other].uid, escape(t));
        line(&crate::office::word("Beziehung"), if uid.is_empty() { t } else { format!("<a href=\"#{}\">{t}</a>", escape(&anchor(maps, page, uid))) })
    });
    rest.chain(to).collect()
}

/// Name eines Sprungziels. Auf einer kopierten Seite kommt dieselbe Kennung noch einmal vor und braucht
/// einen eigenen Namen, sonst springt der Browser zur ersten.
fn anchor(maps: &[&Map], page: usize, uid: &str) -> String {
    let again = maps[..page].iter().any(|m| crate::slides::node_of(m, uid).is_some());
    if again { format!("{uid}-{}", page + 1) } else { uid.to_string() }
}

/// Ziel des Links `l` von der Seite `page` in einem Dokument mit allen `maps`. Keines, wenn es den
/// verlinkten Punkt nicht mehr gibt oder seine Seite nicht dabei ist.
fn link_to(maps: &[&Map], page: usize, l: &str) -> Option<String> {
    let l = href(l)?;
    let Some(uid) = l.strip_prefix('#') else { return Some(l) };
    let (to, _) = crate::links::topic_on(maps, page, uid)?;
    Some(format!("#{}", anchor(maps, to, uid)))
}

/// `id="…"` eines Punkts, zu dem ein Link führen kann.
fn anchor_attr(maps: &[&Map], page: usize, id: NodeId) -> String {
    let uid = &maps[page].nodes[id].uid;
    if uid.is_empty() { String::new() } else { format!(" id=\"{}\"", escape(&anchor(maps, page, uid))) }
}

pub fn html(map: &Map) -> String {
    html_pages(&[map])
}

/// Fußzeile der HTML-Seite.
const HTML_FOOT: &str = "Erstellt mit Mindfrei";

/// HTML-Seite mit allen angegebenen Mindmap-Seiten untereinander.
pub fn html_pages(maps: &[&Map]) -> String {
    let Some(map) = maps.first().copied() else { return String::new() };
    let props = crate::props::DocProps::of(map);
    let meta: String = [("author", &props.author), ("description", if props.subject.is_empty() { &props.comments } else { &props.subject }), ("keywords", &props.keywords)]
        .iter()
        .filter(|m| !m.1.is_empty())
        .map(|(k, v)| format!("<meta name=\"{k}\" content=\"{}\">\n", escape(&v.replace('\n', " "))))
        .collect();
    let head = escape(&crate::props::DocProps::title_of(map));
    let mut s = format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>{head}</title>\n{meta}\n<style>\nbody{{font-family:system-ui,-apple-system,'Segoe UI',sans-serif;max-width:860px;margin:40px auto;padding:0 20px;color:#242424;line-height:1.5}}\nh1{{color:#00838a}}details{{margin:2px 0 2px 18px}}summary{{cursor:pointer}}\n.leaf{{margin:2px 0 2px 32px}}.note{{color:#616161;font-size:.92em;margin:2px 0 4px 32px;white-space:pre-wrap}}\n.tag{{background:#ddf4f3;border-radius:8px;padding:0 7px;font-size:.8em;margin-left:6px}}.task{{color:#616161;font-size:.85em;margin-left:8px}}\n</style></head><body>\n<h1{root_anchor}>{root_label}</h1>\n",
        lang = crate::office::language(),
        root_label = label((maps, 0), map.root),
        root_anchor = anchor_attr(maps, 0, map.root)
    );
    fn label((maps, page): (&[&Map], usize), id: NodeId) -> String {
        let n = &maps[page].nodes[id];
        let t = crate::office::letters::html(n, &escape(&n.text.replace('\n', " ")), |scale| format!("{scale}em"));
        let mut out = match n.link.as_deref().and_then(|l| link_to(maps, page, l)) {
            Some(l) => format!("<a href=\"{}\">{t}</a>", escape(&l)),
            None => t,
        };
        for tg in n.tags() {
            out.push_str(&format!("<span class=\"tag\">{}</span>", escape(&tg)));
        }
        let task: Vec<String> = crate::model::TASK_KEYS.iter().filter_map(|k| n.attr(k).map(|v| format!("{}: {}", escape(&crate::office::word(k)), escape(&readable(k, v))))).collect();
        if !task.is_empty() {
            out.push_str(&format!("<span class=\"task\">{}</span>", task.join(" · ")));
        }
        out
    }
    fn walk((maps, page): (&[&Map], usize), id: NodeId, to: &crate::office::Leaving, s: &mut String) {
        let map = maps[page];
        for &c in &map.nodes[id].children {
            let n = &map.nodes[c];
            let mut note = if n.note.is_empty() { String::new() } else { format!("<div class=\"note\">{}</div>", escape(&n.note)) };
            note.push_str(&rest_html((maps, page), c, to));
            note.push_str(&objects_html(n));
            // Sprungziel für Themenlinks (#ID_…)
            let anchor = anchor_attr(maps, page, c);
            if n.children.is_empty() {
                s.push_str(&format!("<div class=\"leaf\"{anchor}>{}</div>{note}\n", label((maps, page), c)));
            } else {
                s.push_str(&format!("<details open{anchor}><summary>{}</summary>{note}\n", label((maps, page), c)));
                crate::model::deep(|| walk((maps, page), c, to, s));
                s.push_str("</details>\n");
            }
        }
    }
    for (i, map) in maps.iter().enumerate() {
        if i > 0 {
            let anchor = anchor_attr(maps, i, map.root);
            s.push_str(&format!("<h1{anchor}>{}</h1>\n", label((maps, i), map.root)));
        }
        let root = &map.nodes[map.root];
        if !root.note.is_empty() {
            s.push_str(&format!("<p class=\"note\">{}</p>\n", escape(&root.note)));
        }
        let to = crate::office::leaving(map);
        s.push_str(&rest_html((maps, i), map.root, &to));
        s.push_str(&objects_html(root));
        walk((maps, i), map.root, &to, &mut s);
    }
    s.push_str(&format!("<p style=\"color:#b0b0b0;font-size:.8em;margin-top:40px\">{}</p>\n</body></html>\n", escape(&crate::office::word(HTML_FOOT))));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_outline() {
        let mut m = Map::new("Root");
        let a = m.add_child(m.root, "A");
        let a1 = m.add_child(a, "A1");
        m.nodes[a1].link = Some("https://x.y".into());
        m.add_child(a1, "A1a");
        let md = markdown(&m);
        assert!(md.contains("# Root"));
        assert!(md.contains("## A"));
        assert!(md.contains("- [A1](https://x.y)"));
        assert!(md.contains("  - A1a"));
        assert!(opml(&m).contains("<outline text=\"A1a\"/>"));
    }
}

#[cfg(test)]
mod md_roundtrip {
    #[test]
    fn the_central_topic_keeps_its_formula_and_table() {
        let mut m = crate::model::Map::new("Plan");
        m.add_child(m.root, "Ast");
        m.nodes[0].note = "Notiz".into();
        m.nodes[0].formula = Some("a^2".into());
        m.nodes[0].table = Some(vec![vec!["Lkw".into(), "2".into()], vec!["Pkw".into(), "3".into()]]);
        let back = crate::import::markdown(&super::markdown(&m), "x");
        let (n, was) = (&back.nodes[back.root], &m.nodes[0]);
        assert_eq!((&n.text, &n.note, &n.formula, &n.table), (&was.text, &was.note, &was.formula, &was.table));
        assert_eq!(back.nodes[n.children[0]].text, "Ast");
    }

    /// Notiz und Angaben stehen beim Anzeigen Zeile für Zeile und kommen unverändert zurück.
    #[test]
    fn lines_below_a_topic_stay_apart() {
        let mut m = crate::model::Map::new("R");
        let a = m.add_child(0, "A");
        m.nodes[a].note = "eins\nzwei\n\ndrei".into();
        m.nodes[a].set_attr(crate::model::TASK_OWNER, Some("Kim"));
        let md = super::markdown(&m);
        assert!(md.contains("> eins  \n> zwei\n> \n> drei  \n> Verantwortlich: Kim\n"), "{md}");
        let back = crate::import::markdown(&md, "x");
        let n = &back.nodes[back.nodes[back.root].children[0]];
        assert_eq!((n.note.as_str(), n.attr(crate::model::TASK_OWNER)), ("eins\nzwei\n\ndrei", Some("Kim")));
    }

    #[test]
    fn hash_and_root_survive() {
        let mut m = crate::model::Map::new("*Wurzel* a\\b");
        m.add_child(0, "C#");
        let back = crate::import::markdown(&super::markdown(&m), "x");
        assert_eq!(back.nodes[back.root].text, "*Wurzel* a\\b");
        let c = back.nodes[back.root].children[0];
        assert_eq!(back.nodes[c].text, "C#");
    }
}
