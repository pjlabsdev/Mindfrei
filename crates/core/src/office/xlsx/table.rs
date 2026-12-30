//! Tabellen der Punkte: jede auf ihrem eigenen Blatt ab A1, mit Zahlen als Zahlen.

use super::*;
use crate::table::{Edge, HAlign, LineKind, Rgb, Table, VAlign};
use std::collections::HashMap;

/// Ein Blatt je Punkt mit Tabelle; gibt die Namen der Blätter zurück.
pub(super) fn sheets(book: &mut Book, map: &Map) -> HashMap<NodeId, String> {
    let mut out = HashMap::new();
    for id in map.preorder() {
        let Some(t) = Table::of(&map.nodes[id]).filter(|t| t.rows() > 0 && t.cols() > 0) else { continue };
        let s = sheet(book, &t);
        let title = one_line(&map.nodes[id].text);
        out.insert(id, book.add(&if title.trim().is_empty() { word("Tabelle") } else { title }, s));
    }
    out
}

/// Zahl einer Zelle und ihr Zahlenformat in Excel. Was nur wie eine Zahl aussieht (Nummern mit Null
/// vorne, „24.12“, Telefonnummern), bleibt Text.
pub(super) fn number(text: &str) -> Option<(f64, String)> {
    let t = text.trim();
    let (sign, t) = t.strip_prefix('-').map_or(("", t), |t| ("-", t.trim_start()));
    let from = t.find(|c: char| c.is_ascii_digit())?;
    let to = t.rfind(|c: char| c.is_ascii_digit())? + 1;
    let (before, core, after) = (&t[..from], &t[from..to], &t[to..]);
    let unit = |s: &str| matches!(s.trim(), "" | "€" | "$" | "£");
    let percent = after.trim() == "%" && before.is_empty();
    if !(unit(before) && (percent || unit(after))) || !core.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.')) {
        return None;
    }
    // das letzte Zeichen trennt die Nachkommastellen, außer es steht nur zwischen Tausendern
    let (value, _) = crate::table::parse_number(core)?;
    let plain = core.replace(['.', ','], "");
    let decimals = match core.rfind(['.', ',']) {
        Some(i) if core[i..].starts_with(',') || value.fract() != 0.0 || !(core.len() - i == 4) => core.len() - i - 1,
        _ => 0,
    };
    let whole = &plain[..plain.len() - decimals];
    let digits = whole.len();
    let grouped = core.chars().filter(|c| !c.is_ascii_digit()).count() > usize::from(decimals > 0);
    let day = !grouped && decimals == 2 && core.contains('.') && digits <= 2 && (1.0..32.0).contains(&value) && (1..=12).contains(&plain[digits..].parse::<u32>().unwrap_or(0));
    if (digits > 1 && whole.starts_with('0')) || plain.len() > 15 || day {
        return None;
    }
    let mut f = String::from(if grouped { "#,##0" } else { "0" });
    if decimals > 0 {
        f.push_str(&format!(".{}", "0".repeat(decimals)));
    }
    let quote = |s: &str| if s.is_empty() { String::new() } else { format!("\"{s}\"") };
    let after = if percent { format!("{}%", quote(after.trim_end_matches('%'))) } else { quote(after) };
    let value = if percent { value / 100.0 } else { value };
    Some((if sign.is_empty() { value } else { -value }, format!("{}{f}{after}", quote(before))))
}

/// Formel der Zelle für Excel, wenn sie dort sicher dasselbe ergibt: Jede Zahl des Bereichs steht auch
/// im Blatt als dieselbe Zahl.
fn formula(t: &Table, r: usize, c: usize) -> Option<String> {
    let (f, a, b) = t.range_formula(r, c)?;
    let same = |x: usize, y: usize| {
        let text = t.cells[x][y].as_str();
        t.fmt.span(x, y).is_none() || crate::table::parse_number(text).map(|n| n.0) == number(text).map(|n| n.0)
    };
    (a.0..=b.0).all(|x| (a.1..=b.1).all(|y| same(x, y))).then(|| format!("{f}({}:{})", Sheet::at(a.0 + 1, a.1), Sheet::at(b.0 + 1, b.1)))
}

fn side(e: Edge) -> Option<(&'static str, Color32)> {
    match e {
        Edge::None => None,
        Edge::Theme => Some(("thin", Color32::from_rgb(0xBF, 0xBF, 0xBF))),
        Edge::Line(l) => {
            let kind = match l.kind {
                LineKind::None => return None,
                LineKind::Dashed => ["dashed", "mediumDashed"][usize::from(l.width >= 1.5)],
                LineKind::Dotted => "dotted",
                LineKind::Double => "double",
                LineKind::Solid if l.width >= 2.25 => "thick",
                LineKind::Solid if l.width >= 1.5 => "medium",
                LineKind::Solid => "thin",
            };
            Some((kind, crate::theme::parse_hex(&l.color)?))
        }
    }
}

fn sheet(book: &mut Book, t: &Table) -> Sheet {
    let (rows, cols) = (t.rows(), t.cols());
    let head = t.fmt.options.header && rows > 1 && t.fmt.merges.iter().all(|m| m.row > 0 || m.rows == 1);
    let mut s = Sheet { grid: true, freeze: (0, usize::from(head)), titles: head.then_some((1, 1)), ..Default::default() };
    let rgb = |c: Rgb| Color32::from_rgb(c[0], c[1], c[2]);
    for r in 0..rows {
        for c in 0..cols {
            let m = t.fmt.merge_at(r, c).unwrap_or(crate::table::Merge { row: r, col: c, rows: 1, cols: 1 });
            let l = t.fmt.look(m.row, m.col, rows, cols);
            // Linien nur am Rand eines verbundenen Bereichs
            let edge = |on: bool, e: Edge| if on { side(e) } else { None };
            let border = Border::Cell([
                edge(c == m.col, t.fmt.edge_v(r, c, rows, cols)),
                edge(c + 1 == m.col + m.cols, t.fmt.edge_v(r, c + 1, rows, cols)),
                edge(r == m.row, t.fmt.edge_h(r, c, rows, cols)),
                edge(r + 1 == m.row + m.rows, t.fmt.edge_h(r + 1, c, rows, cols)),
            ]);
            let text = t.cells[r][c].as_str();
            let value = number(text);
            let own = t.fmt.cells.get(&(m.row, m.col)).is_some_and(|f| f.h.is_some());
            let style = Style {
                bold: l.bold,
                italic: l.italic,
                underline: l.underline,
                strike: l.strike,
                size: l.size.map_or(0, |z| z.round().clamp(1.0, 250.0) as u8),
                color: l.color.map(rgb),
                fill: l.fill.map(rgb),
                border,
                // ohne eigene Ausrichtung stehen Zahlen rechts wie überall in Excel
                align: if l.h == HAlign::Left && !own { "" } else { l.h.id() },
                valign: if l.v == VAlign::Middle { "center" } else { l.v.id() },
                turn: match l.turn {
                    90 => 180,
                    270 => 90,
                    _ => 0,
                },
                wrap: true,
                format: value.as_ref().map_or(0, |v| book.format(&v.1)),
                ..Default::default()
            };
            if (r, c) != (m.row, m.col) {
                s.blank(book, r + 1, c, &style);
                continue;
            }
            match (value, formula(t, r, c)) {
                (Some((v, _)), Some(f)) => s.formula(book, r + 1, c, (&f, Some(v)), &style),
                (Some((v, _)), None) => s.number(book, r + 1, c, v, &style),
                _ => s.text(book, r + 1, c, text, &style),
            }
            if (m.rows, m.cols) != (1, 1) {
                s.merge_block((r + 1, c), (r + m.rows, c + m.cols - 1));
            }
        }
        if let Some(h) = t.fmt.height(r) {
            s.height(r + 1, h * 0.75);
        }
    }
    for c in 0..cols {
        let longest = (0..rows).filter(|&r| t.fmt.span(r, c).is_some_and(|s| s.1 == 1)).flat_map(|r| t.cells[r][c].lines()).map(|l| l.chars().count()).max().unwrap_or(0);
        s.width(c, c, t.fmt.width(c).map_or(longest.clamp(8, 50) as f32 + 3.0, |w| w / 7.0));
    }
    s
}
