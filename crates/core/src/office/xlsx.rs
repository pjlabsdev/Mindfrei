//! Ausgabe als Excel-Arbeitsmappe: Liste aller Punkte, Tabellen, Gantt-Diagramm und Kanban-Tafel.
//!
//! Termine stehen als echte Excel-Daten und Fortschritt als Prozentwert in den Zellen. Die Balken des
//! Gantt-Diagramms sind bedingte Formate, folgen also jeder Änderung der Termine in Excel.

use super::letters::Letters;
use super::*;
use crate::export::{Selection, Timeline, View};
use crate::model::{Node, NodeId};
use ecolor::Color32;

mod after;
mod axis;
mod board;
mod book;
mod dress;
mod gantt;
mod list;
mod refs;
mod sheet;
mod table;
use book::Book;
use refs::{put_task, Plan, Relations};
pub(crate) use sheet::web_link;
use sheet::{col_name, Border, Sheet, Style};
#[cfg(test)]
mod tests;

/// Excel: eine Zeile je Punkt – Ebene, Nummer, Text eingerückt in Spalten, Notiz, Link, Aufgabe, Tags.
pub fn xlsx(map: &Map) -> R<Vec<u8>> {
    xlsx_pages(&[(word("Mindmap"), map)])
}

/// Excel mit einem Arbeitsblatt je Seite.
pub fn xlsx_pages(pages: &[(String, &Map)]) -> R<Vec<u8>> {
    let Some((_, first)) = pages.first() else { return Err("keine Seite".into()) };
    let mut book = Book::default();
    // erst alle Seiten, dann die Tabellen: So behalten die Seiten ihre Namen
    for (title, _) in pages {
        book.add(title, Sheet::default());
    }
    for (i, (_, map)) in pages.iter().enumerate() {
        let tables = table::sheets(&mut book, map);
        let sheet = list::sheet(&mut book, map, None, &tables)?;
        book.set(i, sheet);
    }
    book.finish(first)
}

/// Arbeitsmappe mit den gewählten Ansichten: Gantt-Diagramm und Kanban-Tafel als eigene Blätter,
/// jeweils mit einer Liste dahinter, alles andere als Liste der Punkte.
pub fn workbook(map: &Map, sel: &Selection) -> R<Vec<u8>> {
    workbook_on(map, sel, crate::model::today_day())
}

/// [`workbook`] an einem bestimmten Tag.
fn workbook_on(map: &Map, sel: &Selection, today: i64) -> R<Vec<u8>> {
    let mut map = map.clone();
    keep_colors(&mut map);
    // ein einzelner Ast wird zur eigenen Map: seine Unterpunkte behalten seine Farbe
    if let [one] = sel.branches[..] {
        if map.nodes.get(one).is_some_and(|n| n.alive) {
            let color = crate::theme::to_hex(color_of(&map, one));
            for id in map.nodes[one].children.clone() {
                map.nodes[id].color.get_or_insert_with(|| color.clone());
            }
        }
    }
    for p in &mut map.pages {
        keep_colors(&mut p.map);
    }
    let all = sel.view == View::All;
    let mut book = Book::default();
    let mut listed = false;
    let mut singles = sel.singles();
    // beide Tafeln zeigen dieselben Spalten und Karten: bei „Alles“ genügt eine
    if singles.iter().any(|s| s.view == View::Kanban) {
        singles.retain(|s| s.view != View::Brainstorm);
    }
    // Listen und Karten holen ihre Termine aus dem Gantt-Blatt, deshalb kommt es zuerst dran; die Liste
    // der Punkte steht trotzdem vor ihm
    let mut plans: Vec<Plan> = Vec::new();
    let list_first = singles.first().is_some_and(|s| !matches!(s.view, View::Gantt | View::Kanban | View::Brainstorm));
    singles.sort_by_key(|s| s.view != View::Gantt);
    for one in singles {
        let kind = match one.view {
            View::Gantt | View::Kanban | View::Brainstorm => one.view,
            // Folien und Einzelheiten stehen schon in der Liste
            _ if listed => continue,
            _ => View::Map,
        };
        let (part, scope) = one.apply(&map, true)?;
        let pages = crate::export::pages(&part, scope);
        let name = |base: &str, title: &str| if pages.len() > 1 { format!("{} – {title}", word(base)) } else { word(base) };
        for (i, (title, page)) in pages.iter().enumerate() {
            let plan = plans.iter().find(|p| p.title == *title);
            match kind {
                View::Gantt => {
                    let rows = crate::plan::rows(page, |id| crate::plan::dates_of(&page.nodes[id]), &Default::default());
                    if rows.is_empty() {
                        continue;
                    }
                    let (sheet, placed) = gantt::sheet(&mut book, page, &rows, &one, today)?;
                    let plan = Plan::new(&book.add(&name("Gantt", title), sheet), title, page, placed);
                    if !all {
                        let sheet = list::sheet(&mut book, page, Some(&plan), &Default::default())?;
                        book.add(&name("Aufgaben", title), sheet);
                    }
                    plans.push(plan);
                }
                View::Kanban | View::Brainstorm => {
                    if page.nodes[page.root].children.is_empty() {
                        continue;
                    }
                    let sheet = board::board(&mut book, page)?;
                    book.add(&name(if kind == View::Kanban { "Kanban" } else { "Brainstorming" }, title), sheet);
                    let sheet = board::cards(&mut book, page, plan)?;
                    book.add(&name("Karten", title), sheet);
                }
                _ => {
                    listed = true;
                    let at = if list_first { i } else { book.len() };
                    book.insert(at, &if pages.len() > 1 { title.clone() } else { word("Mindmap") }, Sheet::default());
                    let tables = table::sheets(&mut book, page);
                    let sheet = list::sheet(&mut book, page, plan, &tables)?;
                    book.set(at, sheet);
                }
            }
        }
    }
    if book.is_empty() {
        return Err(if sel.view == View::Gantt { "Keine Aufgaben mit Datum in dieser Auswahl" } else { "In dieser Auswahl gibt es nichts zu zeigen" }.into());
    }
    book.finish(&map)
}

/// Farben der Hauptäste festhalten: sie hängen an der Reihenfolge der Hauptäste.
fn keep_colors(map: &mut Map) {
    let theme = theme(map);
    for (i, id) in map.nodes[map.root].children.clone().into_iter().enumerate() {
        if map.nodes[id].color.as_deref().is_none_or(|c| !crate::theme::is_no_color(Some(c)) && crate::theme::parse_hex(c).is_none()) {
            let i = if map.style.rainbow { i } else { 0 };
            let c = theme.branches.get(i % theme.branches.len().max(1)).copied().unwrap_or(Color32::GRAY);
            map.nodes[id].color = Some(crate::theme::to_hex(c));
        }
    }
}

/// Farbschema der Map; ohne eigenes das erste helle.
fn theme(map: &Map) -> crate::theme::Theme {
    let design = map.style.design.and_then(crate::edraw::design).and_then(|d| {
        let pal = map.style.palette.and_then(crate::edraw::palette).or_else(|| crate::edraw::palette(d.palette))?;
        Some(d.theme(pal))
    });
    let all = crate::theme::themes();
    let named = map.style.theme.as_deref().and_then(|n| all.iter().position(|t| t.name == n));
    let light = || all.iter().position(|t| !t.dark).unwrap_or(0);
    design.unwrap_or_else(|| all[named.unwrap_or_else(light)].clone())
}

/// Farbe eines Punkts: eigene oder die seines Hauptasts, sonst Grau.
fn color_of(map: &Map, id: NodeId) -> Color32 {
    let own = |i: NodeId| map.nodes[i].color.as_deref().and_then(crate::theme::parse_hex);
    let own_or_branch = if id == map.root { None } else { own(id).or_else(|| own(map.branch_of(id)?)) };
    own_or_branch.unwrap_or(Color32::from_rgb(0x6B, 0x72, 0x80))
}

fn mix(a: Color32, b: Color32, f: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * f).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

/// Schwarz oder Weiß, je nachdem, was auf `c` besser zu lesen ist.
pub(super) fn ink_on(c: Color32) -> Color32 {
    let lum = 0.299 * f32::from(c.r()) + 0.587 * f32::from(c.g()) + 0.114 * f32::from(c.b());
    if lum < 150.0 { Color32::WHITE } else { Color32::BLACK }
}

/// Tagnummer als Zahl, wie Excel Daten speichert. Excel hält 1900 für ein Schaltjahr, deshalb liegen
/// die ersten beiden Monate um einen Tag daneben.
fn serial(day: i64) -> i64 {
    let n = day + 25569;
    if n < 61 { n - 1 } else { n }
}

/// Fortschritt eines Punkts als Anteil; `None`, wenn keiner oder kein lesbarer eingetragen ist.
fn progress(n: &Node) -> Option<f64> {
    let p = n.attr(TASK_PROGRESS)?.trim().trim_end_matches('%').trim().parse::<f64>().ok()?;
    p.is_finite().then(|| p.clamp(0.0, 100.0) / 100.0)
}

/// Datum einer Aufgabe in die Zelle; was kein Datum ist, bleibt als Text stehen.
fn put_date(s: &mut Sheet, book: &mut Book, r: usize, c: usize, value: Option<&str>, style: &Style) {
    let Some(v) = value.filter(|v| !v.trim().is_empty()) else { return s.blank(book, r, c, style) };
    match crate::model::date_day(v) {
        Some(d) => s.number(book, r, c, serial(d) as f64, style),
        None => s.text(book, r, c, v, style),
    }
}

/// Fortschritt in die Zelle; was keine Zahl ist, bleibt als Text stehen.
fn put_progress(s: &mut Sheet, book: &mut Book, r: usize, c: usize, n: &Node, style: &Style) {
    match (progress(n), n.attr(TASK_PROGRESS)) {
        (Some(p), _) => s.number(book, r, c, p, style),
        (None, Some(t)) => s.text(book, r, c, t, style),
        _ => s.blank(book, r, c, style),
    }
}

/// Beschriftungen, Kommentare, Anhänge und eigene Attribute in einer Zelle.
fn rest(n: &Node) -> String {
    crate::export::below(n, false).into_iter().map(|(k, v)| format!("{}: {v}", crate::export::named(k))).collect::<Vec<_>>().join("\n")
}

/// Zahlenformate: die Datumsformate zeigt jedes Excel in seiner Sprache an.
const DATE: &str = "dd\\.mm\\.yyyy";
const PERCENT: &str = "0%";
