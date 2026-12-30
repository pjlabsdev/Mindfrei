//! Tabelle aus der Zwischenablage: Word, Excel, LibreOffice und Browser legen sie als HTML ab.

use super::look::{ground, size, Open};
use super::*;
use crate::table::{Edges, HAlign, Sides, Table, MAX_COLS, MAX_ROWS};

struct Cell {
    row: usize,
    col: usize,
    /// Zeilen und Spalten, über die sie reicht
    span: (usize, usize),
    text: String,
    look: Option<Look>,
    fill: Option<String>,
    align: Option<HAlign>,
    lines: Sides,
}

/// Regeln aus `<style>`: Excel schreibt das Format jeder Zelle in eine Klasse.
struct Rules<'a>(std::collections::HashMap<&'a str, &'a str>);

impl<'a> Rules<'a> {
    fn read(html: &'a str) -> Rules<'a> {
        let mut all = std::collections::HashMap::new();
        let low = html.to_ascii_lowercase();
        if let Some((from, to)) = low.find("<style").and_then(|a| Some((a, a + low[a..].find("</style")?))) {
            let sheet = html[from..to].split_once('>').map_or("", |s| s.1);
            for (names, body) in sheet.split('}').filter_map(|r| r.split_once('{')) {
                // vor der ersten Regel steht der Anfang eines Kommentars
                let names = names.rsplit("<!--").next().unwrap_or(names);
                all.extend(names.split(',').map(|n| (n.trim(), body)));
            }
        }
        Rules(all)
    }

    /// Angaben für eine Zelle oder Zeile: Marke, Klasse, eigene.
    fn style(&self, name: &str, tag: &str) -> String {
        let class = value(tag, "class").unwrap_or("");
        let own = value(tag, "style").unwrap_or("");
        [self.0.get(name).copied().unwrap_or(""), self.0.get(format!(".{class}").as_str()).copied().unwrap_or(""), own].join(";").replace('"', "'")
    }
}

/// Wert der letzten Angabe `key` in `style`.
fn prop<'a>(style: &'a str, key: &str) -> Option<&'a str> {
    style.split(';').filter_map(|d| d.split_once(':')).filter(|d| d.0.trim().eq_ignore_ascii_case(key)).map(|d| d.1.trim()).next_back()
}

fn align(style: &str, tag: &str) -> Option<HAlign> {
    // Excel sagt in der Vorlage „general“ und LibreOffice „left“, an der Stelle selbst steht, was gilt
    [value(tag, "style").and_then(|s| prop(s, "text-align")), value(tag, "align"), prop(style, "text-align")].into_iter().flatten().find_map(|v| HAlign::from_id(&v.to_ascii_lowercase().replace("end", "right")))
}

/// Füllung; Weiß ist das Papier und keine Einstellung.
fn fill(style: &str, tag: &str) -> Option<String> {
    let v = prop(style, "background-color").or_else(|| prop(style, "background")).or_else(|| value(tag, "bgcolor"))?;
    ground(v).filter(|c| c != "#ffffff")
}

/// Zellen mit ihrem Platz; `None`, wenn es nicht genau eine Tabelle ist.
fn cells(html: &str, rules: &Rules) -> Option<Vec<Cell>> {
    let mut out: Vec<Cell> = Vec::new();
    let mut open = Open::default();
    // bis zu welcher Zeile eine Spalte von oben belegt ist
    let mut busy = [0usize; MAX_COLS];
    let (mut rows, mut col, mut tables) = (0usize, 0, 0);
    let (mut inside, mut line_fill) = (false, None);
    let mut rest = html;
    let text = |t: &str, inside: bool, out: &mut Vec<Cell>, open: &Open| {
        let t = crate::more::decode_entities(t);
        let blank = t.trim().is_empty();
        let Some(c) = out.last_mut().filter(|_| inside) else { return blank };
        for ch in t.chars() {
            match ch.is_whitespace() {
                true if c.text.is_empty() || c.text.ends_with([' ', '\n']) => {}
                true => c.text.push(' '),
                false => c.text.push(ch),
            }
        }
        if !blank {
            add_look(&mut c.look, open.now());
        }
        true
    };
    while let Some(at) = rest.find('<') {
        if !text(&rest[..at], inside, &mut out, &open) {
            return None;
        }
        rest = &rest[at..];
        if rest.starts_with("<!--") {
            rest = &rest[rest.find("-->").map_or(rest.len(), |i| i + 3)..];
            continue;
        }
        // Excel misst hier mit einer leeren Zeile die Spalten aus
        if starts(rest, "<![if supportMisalignedColumns]>") {
            rest = &rest[rest.find("<![endif]>").unwrap_or(rest.len())..];
        }
        let (tag, after) = split_tag(rest);
        rest = after;
        let name = tag.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("").to_ascii_lowercase();
        let shut = tag.starts_with('/');
        if matches!(name.as_str(), "style" | "script" | "title" | "xml") && !shut {
            let shut = format!("</{name}");
            let at = rest.as_bytes().windows(shut.len()).position(|w| w.eq_ignore_ascii_case(shut.as_bytes()));
            rest = &rest[at.unwrap_or(rest.len())..];
            continue;
        }
        let style = rules.style(&name, tag);
        match name.as_str() {
            "table" if !shut => {
                tables += 1;
                if tables > 1 {
                    return None;
                }
            }
            // die Schlussmarken dürfen fehlen
            "tr" | "td" | "th" | "table" => {
                inside = false;
                for old in ["/td", "/th"] {
                    open.tag(&old[1..], old);
                }
                if matches!(name.as_str(), "tr" | "table") {
                    open.tag("tr", "/tr");
                }
            }
            "br" | "p" | "div" if inside && (shut || name == "br") => {
                if let Some(c) = out.last_mut() {
                    c.text.truncate(c.text.trim_end_matches(' ').len());
                    c.text.push('\n');
                }
            }
            "p" | "div" if inside => {
                if let Some(c) = out.last_mut() {
                    c.align = align("", tag).or(c.align);
                }
            }
            _ => {}
        }
        match name.as_str() {
            "tr" if !shut => {
                (rows, col, line_fill) = (rows + 1, 0, fill(&style, tag));
                if rows > MAX_ROWS {
                    return None;
                }
                open.tag("tr", &format!("tr style=\"{style}\""));
            }
            "td" | "th" if !shut => {
                let row = rows.checked_sub(1)?;
                let many = |k: &str, most: usize| value(tag, k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, most);
                let span = (many("rowspan", MAX_ROWS), many("colspan", MAX_COLS));
                while busy.get(col).is_some_and(|b| *b > row) {
                    col += 1;
                }
                if col + span.1 > MAX_COLS {
                    return None;
                }
                busy[col..col + span.1].fill(row + span.0);
                let head = if name == "th" { "font-weight:bold;" } else { "" };
                open.tag(&name, &format!("{name} style=\"{head}{style}\""));
                let align = align(&style, tag).or((name == "th").then_some(HAlign::Center));
                out.push(Cell { row, col, span, text: String::new(), look: None, fill: fill(&style, tag).or(line_fill.clone()), align, lines: super::borders::sides(&style) });
                inside = true;
                col += span.1;
            }
            "tr" | "td" | "th" => {}
            // damit ist nur die Seite eingeteilt
            "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "form" => return None,
            _ => open.tag(&name, tag),
        }
    }
    (text(rest, inside, &mut out, &open) && !out.is_empty()).then_some(out)
}

/// Die Tabelle, aus der `html` besteht, mit dem Format ihrer Zellen; `None`, wenn noch anderes dabei ist.
pub fn html_table(html: &str) -> Option<Table> {
    let rules = Rules::read(html);
    let mut cells = cells(html, &rules)?;
    let rows = cells.iter().map(|c| c.row).max()? + 1;
    let cols = cells.iter().map(|c| c.col + c.span.1).max()?;
    let mut t = Table { cells: vec![vec![String::new(); cols]; rows], fmt: Default::default() };

    // Grundtext ist, was in mehr als der Hälfte der Zellen steht, sonst was die Vorlage sagt
    let sizes: Vec<f32> = cells.iter().filter_map(|c| c.look.as_ref()?.points()).collect();
    let full = cells.iter().filter(|c| c.look.is_some()).count();
    let most = sizes.iter().copied().find(|p| sizes.iter().filter(|q| *q == p).count() * 2 > full);
    let rule = |n: &str| rules.0.get(n).and_then(|s| size(&prop(s, "font-size")?.to_ascii_lowercase()));
    let base = most.or_else(|| rule("td")).or_else(|| rule("p.MsoNormal")).unwrap_or(BASE_PT);

    let mut top = cells.iter().filter(|c| c.row == 0).filter_map(|c| c.look.as_ref()).peekable();
    t.fmt.options.header = top.peek().is_some() && top.all(Look::heavy);
    let mut lines = Edges::default();
    for c in &mut cells {
        lines.cell((c.row, c.col), c.span, true, &c.lines);
        t.cells[c.row][c.col] = crate::model::clean_text(c.text.trim()).to_string();
        let (h, w) = (c.span.0.min(rows - c.row), c.span.1);
        if h * w > 1 {
            t.merge(c.row, c.col, h, w).ok();
        }
        let usual = t.fmt.look(c.row, c.col, rows, cols);
        let look = c.look.take().unwrap_or_default();
        let mut f = look.cell(base, usual.bold && !c.text.trim().is_empty());
        f.h = Some(c.align.unwrap_or_default()).filter(|a| *a != usual.h);
        if !f.is_empty() {
            t.fmt.cells.insert((c.row, c.col), f);
        }
        if let Some(g) = c.fill.take().or_else(|| look.ground().map(String::from)) {
            t.fmt.fills.push((c.row, c.col, g));
        }
    }
    // Excel sagt auch bei gewöhnlichen Zellen, dass sie keine Linien haben
    lines.put(&mut t, 0, 1.0, false);
    Some(t)
}

/// Tabelle aus eingefügtem Text. `html`: derselbe Inhalt als HTML, falls die Zwischenablage ihn hat; `format`:
/// ob das Aussehen der Zellen mitkommt.
pub fn pasted_table(text: &str, html: Option<&str>, format: bool) -> crate::engine::Result<Table> {
    if let Some(mut t) = html.and_then(html_table) {
        if !format {
            t.fmt = crate::table::TableFmt { merges: t.fmt.merges, ..Default::default() };
        }
        return Ok(t);
    }
    Ok(Table { cells: crate::model::parse_table(&crate::model::clean_text(text))?, fmt: Default::default() })
}

/// Ob eingefügter Text Zellen einer Tabelle sind. Mehrere Absätze in einer Zelle sieht man nur im HTML, eine
/// Liste mit Zeichen und Tabulator ist keine Tabelle.
pub fn is_table(text: &str, html: Option<&str>) -> bool {
    html.and_then(html_table).is_some_and(|t| t.rows() * t.cols() > 1) || (crate::table::is_cells(text) && !is_list(text, html))
}

#[cfg(test)]
#[path = "cells_tests.rs"]
mod tests;
