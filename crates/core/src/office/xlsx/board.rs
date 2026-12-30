//! Kanban-Tafel: Hauptäste als Spalten, ihre Unterpunkte als Karten (eine Zelle je Karte, lässt sich
//! in Excel in eine andere Spalte ziehen), dazu eine Liste der Karten mit Filterknöpfen.

use super::*;

/// Priorität aus dem Symbol des Punkts.
fn priority(n: &Node) -> Option<f64> {
    n.icons.iter().find_map(|i| i.strip_prefix("full-")?.parse::<u8>().ok()).map(f64::from)
}

/// Zweite Zeile einer Karte, wie auf der Tafel in der App.
fn meta(n: &Node) -> String {
    let some = |k: &str| n.attr(k).map(str::trim).filter(|t| !t.is_empty());
    let mut v = Vec::new();
    v.extend(some(TASK_OWNER).map(String::from));
    v.extend(some(TASK_END).map(|e| format!("bis {}", crate::model::normalize_date(e).map_or(e.to_string(), |d| german(&d)))));
    v.extend(progress(n).map(|p| format!("{:.0} %", p * 100.0)));
    v.extend(priority(n).map(|p| format!("Priorität {p}")));
    match n.children.len() {
        0 => {}
        1 => v.push("1 Unterpunkt".into()),
        k => v.push(format!("{k} Unterpunkte")),
    }
    if !n.note.trim().is_empty() {
        v.push("Notiz".into());
    }
    let tags = n.tags();
    [v.join(" · "), tags.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" ")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n")
}

/// JJJJ-MM-TT als TT.MM.JJJJ.
fn german(iso: &str) -> String {
    let p: Vec<&str> = iso.split('-').collect();
    if let [y, m, d] = p[..] { format!("{d}.{m}.{y}") } else { iso.to_string() }
}

pub(super) fn board(book: &mut Book, map: &Map) -> R<Sheet> {
    // Links stehen in der Liste der Karten: als Link ließe sich eine Karte kaum anfassen
    // Titel, Spaltenköpfe, Anzahl der Karten
    const FIRST: usize = 4;
    let cols = &map.nodes[map.root].children;
    if cols.len() > 16_000 {
        return Err("Zu viele Spalten für ein Excel-Blatt".into());
    }
    let mut s = Sheet { freeze: (0, FIRST - 1), titles: Some((2, 3)), tab: Some(Color32::from_rgb(0x00, 0x83, 0x8A)), ..Default::default() };
    s.text(book, 1, 0, &one_line(&map.nodes[map.root].text), &Style { bold: true, size: 16, ..Default::default() });
    s.height(1, 26.0);
    s.height(2, 22.0);
    s.width(0, cols.len() - 1, 34.0);
    let longest = cols.iter().map(|&c| map.nodes[c].children.len()).max().unwrap_or(0);
    // Platz für Karten, die in Excel dazukommen
    let last = FIRST + longest + 200;
    for (c, &col) in cols.iter().enumerate() {
        let color = color_of(map, col);
        let cards = &map.nodes[col].children;
        s.text(book, 2, c, &one_line(&map.nodes[col].text), &Style { bold: true, size: 12, color: Some(ink_on(color)), fill: Some(color), border: Border::Thin, ..Default::default() });
        let soft = mix(Color32::WHITE, color, 0.18);
        let count = format!("COUNTA({}:{})", Sheet::at(FIRST, c), Sheet::at(last, c));
        s.formula(book, 3, c, (&count, Some(cards.len() as f64)), &Style { size: 9, color: Some(Color32::from_rgb(0x42, 0x42, 0x42)), fill: Some(soft), border: Border::Thin, num: "[=1]0\" Karte\";0\" Karten\"", align: "left", ..Default::default() });
        for (i, &id) in cards.iter().enumerate() {
            let n = &map.nodes[id];
            let r = FIRST + i;
            s.rich(book, r, c, (n.text.trim(), &meta(n)), &Style { fill: Some(Color32::WHITE), border: Border::Card(color), wrap: true, indent: 1, ..Default::default() });
        }
    }
    Ok(s)
}

/// Alle Unterpunkte einer Karte, eingerückt.
fn below(map: &Map, id: NodeId) -> String {
    let base = map.depth(id) + 1;
    let mut stack: Vec<NodeId> = map.nodes[id].children.iter().rev().copied().collect();
    let mut out = Vec::new();
    while let Some(i) = stack.pop() {
        let pad = "   ".repeat((map.depth(i) - base).min(20));
        out.push(format!("{pad}• {}", one_line(&map.nodes[i].text)));
        stack.extend(map.nodes[i].children.iter().rev().copied());
    }
    out.join("\n")
}

/// Die Karten als Liste, nach Spalte, Termin oder Person zu filtern und zu sortieren.
pub(super) fn cards(book: &mut Book, map: &Map, plan: Option<&Plan>) -> R<Sheet> {
    let mut s = Sheet { grid: true, freeze: (0, 1), titles: Some((1, 1)), ..Default::default() };
    let head = [("Spalte", 20.0), ("Karte", 40.0), (TASK_START, 12.0), (TASK_END, 12.0), (TASK_OWNER, 20.0), (TASK_PROGRESS, 12.0), ("Priorität", 10.0), ("Tags", 20.0), ("Unterpunkte", 40.0), ("Notiz", 44.0), ("Link", 30.0), ("Weiteres", 36.0)];
    for (c, (h, w)) in head.into_iter().enumerate() {
        s.text(book, 1, c, h, &list::HEAD);
        s.width(c, c, w);
    }
    let top = Style { wrap: true, ..Default::default() };
    let date = Style { num: DATE, align: "left", ..top };
    let cards = map.nodes[map.root].children.iter().flat_map(|&c| map.nodes[c].children.iter().copied());
    let relations = Relations::new(map, cards.enumerate().map(|(i, id)| (id, i + 2)).collect());
    relations.head(&mut s, book, head.len());
    let mut r = 1;
    for &col in &map.nodes[map.root].children {
        for &id in &map.nodes[col].children {
            r += 1;
            let n = &map.nodes[id];
            s.text(book, r, 0, &one_line(&map.nodes[col].text), &top);
            let style = Letters::of(n).cell(book, Style { bold: true, ..top });
            s.text(book, r, 1, n.text.trim(), &style);
            let percent = Style { num: PERCENT, align: "left", ..top };
            put_task(&mut s, book, (r, [2, 3, 5]), n, plan.and_then(|p| p.row(map, id)), (&date, &percent));
            s.text(book, r, 4, n.attr(TASK_OWNER).unwrap_or(""), &top);
            if let Some(p) = priority(n) {
                s.number(book, r, 6, p, &Style { align: "left", ..top });
            }
            s.text(book, r, 7, &n.tags().join(", "), &top);
            s.text(book, r, 8, &below(map, id), &top);
            s.text(book, r, 9, &n.note, &top);
            list::put_link(&mut s, book, r, 10, n, &top);
            s.text(book, r, 11, &rest(n), &top);
            relations.put(&mut s, book, (r, head.len()), id, &top);
        }
    }
    s.filter = Some((r, head.len() + relations.columns() - 1));
    Ok(s)
}
