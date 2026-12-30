//! Befehle für das Aussehen: Formatvorlage, Zellformat, Farbe, Rahmen, Größen.

use super::commands::{area, need, usize_param, with_table};
use super::*;

/// Bereich auf die Tabelle beschränken; liegt er ganz außerhalb, ist das ein Fehler.
pub(super) fn clip(t: &Table, a: Merge) -> Result<Merge> {
    t.check_cell(a.row, a.col)?;
    Ok(Merge { rows: a.rows.min(t.rows() - a.row), cols: a.cols.min(t.cols() - a.col), ..a })
}

/// Parameter lesen, der fehlen, `null` (zurücksetzen) oder einen Wert haben kann.
fn change<T>(p: &Json, key: &str, read: impl Fn(&Json) -> Option<T>, what: &str) -> Result<Option<Option<T>>> {
    match p.get(key) {
        None => Ok(None),
        Some(Json::Null) => Ok(Some(None)),
        Some(v) => read(v).map(|x| Some(Some(x))).ok_or_else(|| format!("`{key}`: {what}")),
    }
}

fn color(v: &Json) -> Option<String> {
    v.as_str().filter(|c| is_hex(c)).map(str::to_lowercase)
}

impl Table {
    /// Format aller Zellen eines Bereichs ändern.
    pub fn format(&mut self, a: Merge, f: impl Fn(&mut CellFmt)) {
        for r in a.row..a.row + a.rows {
            for c in a.col..a.col + a.cols {
                if self.fmt.span(r, c).is_some() {
                    f(self.fmt.cells.entry((r, c)).or_default());
                }
            }
        }
    }

    /// Rahmenlinien eines Bereichs setzen (`Some`) oder auf die Vorlage zurücksetzen (`None`).
    pub fn border(&mut self, a: Merge, which: &str, line: Option<Line>) -> Result<()> {
        let line = if which == "none" { Some(Line::none()) } else { line };
        for (h, at) in places(a, which)? {
            let m = if h { &mut self.fmt.lines_h } else { &mut self.fmt.lines_v };
            match &line {
                Some(l) => m.insert(at, l.clone()),
                None => m.remove(&at),
            };
        }
        Ok(())
    }

    /// Wie die Linien aussehen, die [`Table::border`] mit `which` setzt, samt denen der Vorlage.
    pub fn edges(&self, a: Merge, which: &str) -> Vec<Edge> {
        let (rows, cols) = (self.rows(), self.cols());
        let edge = |(h, (x, y)): (bool, (usize, usize))| if h { self.fmt.edge_h(x, y, rows, cols) } else { self.fmt.edge_v(x, y, rows, cols) };
        places(a, which).unwrap_or_default().into_iter().map(edge).collect()
    }
}

/// Die Linien `which` eines Bereichs: waagrecht (Linie, Spalte) oder senkrecht (Zeile, Linie).
fn places(a: Merge, which: &str) -> Result<Vec<(bool, (usize, usize))>> {
    let (top, bottom, left, right, ih, iv) = match which {
        "all" | "none" => (true, true, true, true, true, true),
        "outside" => (true, true, true, true, false, false),
        "inside" => (false, false, false, false, true, true),
        "top" => (true, false, false, false, false, false),
        "bottom" => (false, true, false, false, false, false),
        "left" => (false, false, true, false, false, false),
        "right" => (false, false, false, true, false, false),
        "insideH" => (false, false, false, false, true, false),
        "insideV" => (false, false, false, false, false, true),
        _ => return Err("which: all, none, outside, inside, top, bottom, left, right, insideH oder insideV".into()),
    };
    let mut out = Vec::new();
    for i in 0..=a.rows {
        if if i == 0 { top } else if i == a.rows { bottom } else { ih } {
            out.extend((a.col..a.col + a.cols).map(|c| (true, (a.row + i, c))));
        }
    }
    for i in 0..=a.cols {
        if if i == 0 { left } else if i == a.cols { right } else { iv } {
            out.extend((a.row..a.row + a.rows).map(|r| (false, (r, a.col + i))));
        }
    }
    Ok(out)
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "table.style",
            label: "Tabellenformatvorlage",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, style?: Bauart-Farbe (grid|plain|light|head|dark|list|listhead|solid|rule mit 0–6, z. B. head-1)|null (wie das Thema), header?: bool, total?: bool, bandRows?: bool, firstCol?: bool, lastCol?: bool, bandCols?: bool, reset?: bool (eigene Farben, Rahmen und Schrift entfernen)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let style = change(p, "style", |v| v.as_str().filter(|x| style_exists(x)).map(String::from), "unbekannte Formatvorlage")?;
                let on = |k: &str| p.get(k).and_then(Json::as_bool);
                with_table(s, p, |t| {
                    if let Some(x) = style {
                        t.fmt.style = x.unwrap_or_default();
                    }
                    let o = &mut t.fmt.options;
                    for (k, v) in [("header", &mut o.header), ("total", &mut o.total), ("bandRows", &mut o.band_rows), ("firstCol", &mut o.first_col), ("lastCol", &mut o.last_col), ("bandCols", &mut o.band_cols)] {
                        *v = on(k).unwrap_or(*v);
                    }
                    if on("reset") == Some(true) {
                        t.fmt.fills.clear();
                        t.fmt.lines_h.clear();
                        t.fmt.lines_v.clear();
                        t.fmt.cells = std::mem::take(&mut t.fmt.cells).into_iter().map(|(k, f)| (k, CellFmt { h: f.h, v: f.v, turn: f.turn, formula: f.formula, number: f.number, ..Default::default() })).collect();
                    }
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.format",
            label: "Zellen formatieren",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n, cols?: n (ohne row/col: ganze Tabelle), bold?|italic?|underline?|strike?: bool|null, color?: #rrggbb|null, size?: 1–400|null, align?: left|center|right|null, valign?: top|middle|bottom|null, turn?: 0|90|270 (Textrichtung), clear?: bool}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let a = area(p)?;
                let b = |k: &str| change(p, k, Json::as_bool, "true, false oder null");
                let (bold, italic, underline, strike) = (b("bold")?, b("italic")?, b("underline")?, b("strike")?);
                let col = change(p, "color", color, "Farbe als #rrggbb")?;
                let size = change(p, "size", |v| v.as_f64().map(|x| (x as f32).clamp(MIN_SIZE, MAX_SIZE)), "Zahl von 1 bis 400")?;
                let h = change(p, "align", |v| v.as_str().and_then(HAlign::from_id), "left, center oder right")?;
                let v = change(p, "valign", |v| v.as_str().and_then(VAlign::from_id), "top, middle oder bottom")?;
                let turn = change(p, "turn", |v| v.as_u64().filter(|d| matches!(d, 0 | 90 | 270)).map(|d| d as u16), "0, 90 oder 270")?;
                let clear = p.get("clear").and_then(Json::as_bool) == Some(true);
                with_table(s, p, |t| {
                    let a = clip(t, a)?;
                    t.format(a, |f| {
                        if clear {
                            *f = CellFmt { formula: f.formula.take(), number: f.number.take(), ..Default::default() };
                        }
                        f.bold = bold.unwrap_or(f.bold);
                        f.italic = italic.unwrap_or(f.italic);
                        f.underline = underline.unwrap_or(f.underline);
                        f.strike = strike.unwrap_or(f.strike);
                        f.color = col.clone().unwrap_or(f.color.take());
                        f.size = size.unwrap_or(f.size);
                        f.h = h.unwrap_or(f.h);
                        f.v = v.unwrap_or(f.v);
                        f.turn = turn.unwrap_or(f.turn).filter(|d| *d != 0);
                    });
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.fill",
            label: "Zellfarbe",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n, cols?: n (ohne row/col: ganze Tabelle), color: #rrggbb|none (keine Farbe)|null (wie die Formatvorlage)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let a = area(p)?;
                let color = str_param(p, "color").map(String::from);
                with_table(s, p, |t| {
                    let whole = a.rows == MAX_ROWS;
                    let a = if whole { clip(t, a)? } else { a };
                    t.set_fill(a.row, a.col, a.rows, a.cols, color.as_deref())?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.border",
            label: "Rahmen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n, cols?: n (ohne row/col: ganze Tabelle), which: all|none|outside|inside|top|bottom|left|right|insideH|insideV, line?: solid|dashed|dotted|double|none|null (wie die Formatvorlage), width?: 0.25–6 pt, color?: #rrggbb}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let a = area(p)?;
                let which = str_param(p, "which").unwrap_or("all").to_string();
                let kind = change(p, "line", |v| v.as_str().and_then(LineKind::from_id), "solid, dashed, dotted, double oder none")?.unwrap_or(Some(LineKind::Solid));
                let col = change(p, "color", color, "Farbe als #rrggbb")?.flatten().unwrap_or_else(|| "#000000".into());
                let width = p.get("width").and_then(Json::as_f64).unwrap_or(0.75) as f32;
                with_table(s, p, |t| {
                    let a = clip(t, a)?;
                    t.border(a, &which, kind.map(|k| Line::new(k, width, &col)))?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.width",
            label: "Spaltenbreite",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, col, cols?: n, width: 20–600 px|null (automatisch)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (col, cols) = (need(p, "col")?, usize_param(p, "cols")?.unwrap_or(1).clamp(1, MAX_COLS));
                let w = p.get("width").and_then(Json::as_f64).map(|x| x as f32);
                with_table(s, p, |t| {
                    (col..col.saturating_add(cols)).try_for_each(|c| t.set_width(c, w))?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.height",
            label: "Zeilenhöhe",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, rows?: n, height: 12–600 px (Mindesthöhe)|null (automatisch)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, rows) = (need(p, "row")?, usize_param(p, "rows")?.unwrap_or(1).clamp(1, MAX_ROWS));
                let h = p.get("height").and_then(Json::as_f64).map(|x| x as f32);
                with_table(s, p, |t| {
                    (row..row.saturating_add(rows)).try_for_each(|r| t.set_height(r, h))?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.sizes",
            label: "Zeilen und Spalten verteilen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, widths?: [px|null je Spalte], heights?: [px|null je Zeile]} – alle Breiten bzw. Höhen auf einmal; null = automatisch, leere Liste = alle automatisch",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let list = |k: &str| p.get(k).and_then(Json::as_array).map(|a| a.iter().map(|v| v.as_f64().map(|x| x as f32)).collect::<Vec<_>>());
                let (w, h) = (list("widths"), list("heights"));
                if w.is_none() && h.is_none() {
                    return Err("`widths` oder `heights` angeben".into());
                }
                with_table(s, p, |t| {
                    if let Some(w) = w {
                        (0..t.cols()).try_for_each(|c| t.set_width(c, w.get(c).copied().flatten()))?;
                    }
                    if let Some(h) = h {
                        (0..t.rows()).try_for_each(|r| t.set_height(r, h.get(r).copied().flatten()))?;
                    }
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.layout",
            label: "Tabelleneigenschaften",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, align?: left|center|right|null (Lage im Thema), marginX?: 0–60 px, marginY?: 0–60 px (Zellenbegrenzungen), margins?: null (Standard)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let align = change(p, "align", |v| v.as_str().and_then(HAlign::from_id), "left, center oder right")?;
                let px = |k: &str| p.get(k).and_then(Json::as_f64).map(|x| (x as f32).clamp(0.0, 60.0));
                let (x, y) = (px("marginX"), px("marginY"));
                let reset = p.get("margins").is_some_and(Json::is_null);
                with_table(s, p, |t| {
                    if let Some(a) = align {
                        t.fmt.align = a;
                    }
                    if reset {
                        t.fmt.margins = None;
                    }
                    if x.is_some() || y.is_some() {
                        let old = t.fmt.padding();
                        t.fmt.margins = Some((x.unwrap_or(old.0), y.unwrap_or(old.1)));
                    }
                    Ok(json!({}))
                })
            },
        },
    ]
}
