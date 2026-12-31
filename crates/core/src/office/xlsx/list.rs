//! Liste aller Punkte: eine Zeile je Punkt, der Text je Ebene in einer eigenen Spalte.

use super::*;
use std::collections::HashMap;

/// Tiefere Ebenen stehen in der letzten Textspalte: Excel hat nicht beliebig viele Spalten, und die
/// Spalten dahinter wären nicht mehr zu finden.
const MAX_LEVELS: usize = 100;

pub(super) const HEAD: Style = Style { bold: true, fill: Some(Color32::from_rgb(0xE8, 0xEE, 0xF2)), border: Border::Thin, ..Style::PLAIN };

/// `tables` nennt das Blatt jedes Punkts mit Tabelle; ein Klick auf den Punkt springt dorthin.
pub(super) fn sheet(book: &mut Book, map: &Map, plan: Option<&Plan>, tables: &HashMap<NodeId, String>) -> R<Sheet> {
    let mut s = Sheet { grid: true, freeze: (0, 1), titles: Some((1, 1)), ..Default::default() };
    let ids = map.preorder();
    let depths: Vec<usize> = ids.iter().map(|&i| map.depth(i)).collect();
    let levels = depths.iter().copied().max().unwrap_or(0).min(MAX_LEVELS);
    let mut head: Vec<String> = vec![word("Ebene"), word("Nr.")];
    head.extend((0..=levels).map(|d| if d == 0 { word("Zentrales Thema") } else { format!("{} {d}", word("Ebene")) }));
    let base = head.len();
    head.extend(["Notiz", "Link", TASK_START, TASK_END, TASK_OWNER, TASK_PROGRESS, "Tags", "Weiteres"].map(word));
    let relations = Relations::new(map, ids.iter().enumerate().map(|(i, &id)| (id, i + 2)).collect());
    for (c, h) in head.iter().enumerate() {
        s.text(book, 1, c, h, &HEAD);
    }
    s.width(0, 0, 8.0);
    let longest = ids.iter().filter_map(|&i| map.number(i)).map(|n| n.len()).max().unwrap_or(0);
    s.width(1, 1, (longest as f32 + 2.0).clamp(8.0, 40.0));
    s.width(2, base - 1, 28.0);
    for (k, w) in [44.0, 30.0, 12.0, 12.0, 20.0, 12.0, 20.0, 36.0].into_iter().enumerate() {
        s.width(base + k, base + k, w);
    }
    relations.head(&mut s, book, head.len());
    let top = Style { wrap: true, ..Default::default() };
    let date = Style { num: DATE, align: "left", ..top };
    for (i, &id) in ids.iter().enumerate() {
        let (r, n, d) = (i + 2, &map.nodes[id], depths[i]);
        s.number(book, r, 0, d as f64, &Style { align: "left", ..top });
        if let Some(no) = map.number(id) {
            s.text(book, r, 1, &no, &top);
        }
        let table = tables.get(&id);
        let style = Letters::of(n).cell(book, Style { bold: d <= 1, link: table.is_some(), ..top });
        s.text(book, r, 2 + d.min(levels), &one_line(&n.text), &style);
        if let Some(t) = table {
            s.jump(r, 2 + d.min(levels), format!("{}!A1", book::quoted(t)));
        }
        s.text(book, r, base, &n.note, &top);
        put_link(&mut s, book, (r, base + 1), (map, n, &relations.rows), &top);
        let percent = Style { num: PERCENT, align: "left", ..top };
        put_task(&mut s, book, (r, [base + 2, base + 3, base + 5]), n, plan.and_then(|p| p.row(map, id)), (&date, &percent));
        s.text(book, r, base + 4, n.attr(TASK_OWNER).unwrap_or(""), &top);
        s.text(book, r, base + 6, &n.tags().join(", "), &top);
        s.text(book, r, base + 7, &rest(n), &top);
        relations.put(&mut s, book, (r, head.len()), id, &top);
    }
    s.filter = Some((ids.len() + 1, head.len() + relations.columns() - 1));
    Ok(s)
}

/// Link des Punkts; Adressen im Netz lassen sich in Excel anklicken. Führt er zu einem anderen Punkt,
/// steht dessen Text da, und ein Klick springt in seine Zeile (`rows`).
pub(super) fn put_link(s: &mut Sheet, book: &mut Book, (r, c): (usize, usize), (map, n, rows): (&Map, &Node, &HashMap<NodeId, usize>), style: &Style) {
    let link = n.link.as_deref().unwrap_or("");
    if let Some(uid) = link.trim().strip_prefix('#') {
        let row = crate::slides::node_of(map, uid).and_then(|t| Some((t, *rows.get(&t)?)));
        let name = row.map(|(t, _)| one_line(&map.nodes[t].text)).or_else(|| book.topics.get(uid).cloned());
        if let Some(name) = name {
            s.text(book, r, c, &format!("→ {name}"), &Style { link: row.is_some(), ..*style });
        }
        if let Some((_, to)) = row {
            s.jump(r, c, Sheet::at(to, 1));
        }
        return;
    }
    let web = crate::links::address(link).is_some_and(|u| sheet::web_link(&u).is_some());
    s.text(book, r, c, link, &Style { link: web, ..*style });
    s.link(r, c, link);
}
