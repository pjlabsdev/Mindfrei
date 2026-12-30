//! Tabelle eines Punkts als echte PowerPoint-Tabelle, die sich dort weiter bearbeiten lässt.

use super::*;
use crate::table::{hex, Edge, HAlign, LineKind, Merge, Table, VAlign};

/// Platz für die Tabelle in Punkt.
const AREA: (f32, f32) = (840.0, 400.0);

/// Tabelle je Folie. Eine lange wird zwischen zwei Zeilen geteilt, nie in einer verbundenen Zelle, und die
/// Überschrift steht auf jeder Folie.
pub(super) fn frames(t: &Table) -> Vec<String> {
    let (rows, cols) = (t.rows(), t.cols());
    if rows == 0 || cols == 0 {
        return Vec::new();
    }
    let size = match cols {
        0..=6 => 14.0,
        7..=12 => 11.0,
        _ => 8.0_f32,
    };
    let widths = widths(t, cols);
    let heights: Vec<f32> = (0..rows).map(|r| height(t, r, size, &widths)).collect();
    let head = t.fmt.options.header && rows > 1 && (0..cols).all(|c| t.fmt.merge_at(0, c).is_none_or(|m| m.rows == 1));
    let splits = |r: usize| !t.fmt.merges.iter().any(|m| m.row < r && r < m.row + m.rows);
    let mut out = Vec::new();
    let mut from = 0;
    while from < rows {
        let repeat = head && from > 0;
        let mut used = if repeat { heights[0] } else { 0.0 };
        let mut to = from;
        let mut best = None;
        while to < rows && (to == from || used + heights[to] <= AREA.1) {
            used += heights[to];
            to += 1;
            // die Überschrift steht nicht allein auf einer Folie
            if to == rows || splits(to) && !(head && to == 1) {
                best = Some(to);
            }
        }
        // ein verbundener Bereich, der höher ist als die Folie, bleibt zusammen
        let to = best.unwrap_or_else(|| (to..rows).find(|&r| splits(r) && r > from + usize::from(head && from == 0)).unwrap_or(rows));
        let list: Vec<usize> = repeat.then_some(0).into_iter().chain(from..to).collect();
        out.push(frame(t, &list, &widths, &heights, size));
        from = to;
    }
    out
}

/// Spaltenbreiten in Punkt: eigene im Verhältnis, sonst nach dem längsten Wort und Text.
fn widths(t: &Table, cols: usize) -> Vec<f32> {
    let want: Vec<f32> = (0..cols)
        .map(|c| {
            let longest = t.cells.iter().enumerate().filter(|(r, _)| t.fmt.span(*r, c).is_some_and(|s| s.1 == 1)).flat_map(|(_, row)| row[c].lines()).map(|l| l.chars().count()).max().unwrap_or(0);
            t.fmt.width(c).unwrap_or(longest.clamp(5, 45) as f32 * 7.5 + 15.0)
        })
        .collect();
    let sum: f32 = want.iter().sum();
    // kleine Tabellen nicht über die ganze Folie ziehen
    let scale = (AREA.0 / sum).min(1.3);
    want.into_iter().map(|w| w * scale).collect()
}

/// Geschätzte Höhe einer Zeile in Punkt; PowerPoint macht sie bei Bedarf höher.
fn height(t: &Table, r: usize, size: f32, widths: &[f32]) -> f32 {
    let (rows, cols) = (t.rows(), t.cols());
    let text = (0..cols)
        .filter(|&c| t.fmt.span(r, c).is_some_and(|s| s.0 == 1))
        .map(|c| {
            let l = t.fmt.look(r, c, rows, cols);
            let size = l.size.unwrap_or(size);
            let w: f32 = widths[c..c + t.fmt.span(r, c).map_or(1, |s| s.1)].iter().sum();
            let fit = ((w - 14.4) / (size * 0.52)).max(1.0) as usize;
            t.cells[r][c].split('\n').map(|p| p.chars().count().div_ceil(fit).max(1)).sum::<usize>() as f32 * size * 1.2
        })
        .fold(size * 1.2, f32::max);
    (text + 7.2).max(t.fmt.height(r).unwrap_or(0.0) * 0.75)
}

fn line(tag: &str, e: Edge) -> String {
    let (w, color, dash, double) = match e {
        Edge::None => return format!("<a:{tag} w=\"0\"><a:noFill/></a:{tag}>"),
        Edge::Theme => (0.75, "BFBFBF".to_string(), "solid", false),
        Edge::Line(l) => {
            let dash = match l.kind {
                LineKind::Dashed => "dash",
                LineKind::Dotted => "sysDot",
                _ => "solid",
            };
            (l.width, l.color[1..].to_uppercase(), dash, l.kind == LineKind::Double)
        }
    };
    format!("<a:{tag} w=\"{}\"{}><a:solidFill><a:srgbClr val=\"{color}\"/></a:solidFill><a:prstDash val=\"{dash}\"/></a:{tag}>", (w * EMU as f32) as i64, if double { " cmpd=\"dbl\"" } else { "" })
}

fn frame(t: &Table, list: &[usize], widths: &[f32], heights: &[f32], size: f32) -> String {
    let (rows, cols) = (t.rows(), t.cols());
    let emu = |pt: f32| (pt * EMU as f32) as i64;
    let mut s = format!("<a:tbl><a:tblPr{}/><a:tblGrid>", if t.fmt.options.header { " firstRow=\"1\"" } else { "" });
    widths.iter().for_each(|w| s.push_str(&format!("<a:gridCol w=\"{}\"/>", emu(*w))));
    s.push_str("</a:tblGrid>");
    let lang = language();
    for &r in list {
        s.push_str(&format!("<a:tr h=\"{}\">", emu(heights[r])));
        for c in 0..cols {
            let m = t.fmt.merge_at(r, c).unwrap_or(Merge { row: r, col: c, rows: 1, cols: 1 });
            let mut a = String::new();
            for (on, k, v) in [(c == m.col && m.cols > 1, "gridSpan", m.cols), (r == m.row && m.rows > 1, "rowSpan", m.rows), (c > m.col, "hMerge", 1), (r > m.row, "vMerge", 1)] {
                if on {
                    a.push_str(&format!(" {k}=\"{v}\""));
                }
            }
            let l = t.fmt.look(m.row, m.col, rows, cols);
            let mut run = format!(" sz=\"{}\" b=\"{}\"", (l.size.unwrap_or(size) * 100.0) as u32, u8::from(l.bold));
            for (on, k) in [(l.italic, " i=\"1\""), (l.underline, " u=\"sng\""), (l.strike, " strike=\"sngStrike\"")] {
                run.push_str(if on { k } else { "" });
            }
            let color = l.color.map_or(String::new(), |c| format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex(c)[1..].to_uppercase()));
            let algn = match l.h {
                HAlign::Left => "l",
                HAlign::Center => "ctr",
                HAlign::Right => "r",
            };
            let text = if (r, c) == (m.row, m.col) { t.cells[r][c].as_str() } else { "" };
            s.push_str(&format!("<a:tc{a}><a:txBody><a:bodyPr/><a:lstStyle/>"));
            for p in text.split('\n') {
                s.push_str(&format!("<a:p><a:pPr algn=\"{algn}\"/>"));
                if p.is_empty() {
                    s.push_str(&format!("<a:endParaRPr lang=\"{lang}\"{run}/></a:p>"));
                } else {
                    s.push_str(&format!("<a:r><a:rPr lang=\"{lang}\"{run} dirty=\"0\">{color}</a:rPr><a:t>{}</a:t></a:r></a:p>", x(p)));
                }
            }
            let anchor = match l.v {
                VAlign::Top => "t",
                VAlign::Middle => "ctr",
                VAlign::Bottom => "b",
            };
            let vert = match l.turn {
                90 => " vert=\"vert\"",
                270 => " vert=\"vert270\"",
                _ => "",
            };
            s.push_str(&format!("</a:txBody><a:tcPr{vert} anchor=\"{anchor}\">"));
            s.push_str(&line("lnL", if c == m.col { t.fmt.edge_v(r, c, rows, cols) } else { Edge::None }));
            s.push_str(&line("lnR", if c + 1 == m.col + m.cols { t.fmt.edge_v(r, c + 1, rows, cols) } else { Edge::None }));
            s.push_str(&line("lnT", if r == m.row { t.fmt.edge_h(r, c, rows, cols) } else { Edge::None }));
            s.push_str(&line("lnB", if r + 1 == m.row + m.rows { t.fmt.edge_h(r + 1, c, rows, cols) } else { Edge::None }));
            s.push_str(&l.fill.map_or("<a:noFill/>".into(), |f| format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hex(f)[1..].to_uppercase())));
            s.push_str("</a:tcPr></a:tc>");
        }
        s.push_str("</a:tr>");
    }
    s.push_str("</a:tbl>");
    let (w, h): (f32, f32) = (widths.iter().sum(), list.iter().map(|&r| heights[r]).sum());
    format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="3" name="Tabelle"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr>{CONTENT}</p:nvPr></p:nvGraphicFramePr><p:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">{s}</a:graphicData></a:graphic></p:graphicFrame>"#,
        60 * EMU,
        110 * EMU,
        emu(w),
        emu(h)
    )
}
