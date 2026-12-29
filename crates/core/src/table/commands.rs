//! Befehle für Tabellen.

use super::*;
use super::structure::Shift;

pub(super) fn usize_param(p: &Json, k: &str) -> Result<Option<usize>> {
    match p.get(k) {
        None | Some(Json::Null) => Ok(None),
        Some(v) => v.as_u64().map(|x| Some(x as usize)).ok_or_else(|| format!("`{k}` muss eine Zahl ab 0 sein")),
    }
}

pub(super) fn need(p: &Json, k: &str) -> Result<usize> {
    usize_param(p, k)?.ok_or_else(|| format!("`{k}` fehlt"))
}

/// Bereich aus `row`, `col`, `rows`, `cols`; ohne `row` und `col` die ganze Tabelle (`usize::MAX`).
pub(super) fn area(p: &Json) -> Result<Merge> {
    let (row, col) = (usize_param(p, "row")?, usize_param(p, "col")?);
    let limit = |v: Option<usize>, max: usize| v.unwrap_or(1).clamp(1, max);
    Ok(match (row, col) {
        (None, None) => Merge { row: 0, col: 0, rows: MAX_ROWS, cols: MAX_COLS },
        (Some(row), Some(col)) if row < MAX_ROWS && col < MAX_COLS => Merge { row, col, rows: limit(usize_param(p, "rows")?, MAX_ROWS), cols: limit(usize_param(p, "cols")?, MAX_COLS) },
        _ => return Err("`row` und `col` zusammen angeben (oder beide weglassen für die ganze Tabelle)".into()),
    })
}

/// Tabelle des Punkts aus den Parametern holen, ändern und zurückschreiben.
pub(super) fn with_table(s: &mut Session, p: &Json, f: impl FnOnce(&mut Table) -> Result<Json>) -> Result<Json> {
    let id: NodeId = s.target(p)?;
    if s.map.nodes[id].locked() {
        return Err(crate::engine::LOCKED.into());
    }
    let mut t = Table::of(&s.map.nodes[id]).ok_or("der Punkt hat keine Tabelle")?;
    let out = f(&mut t)?;
    t.store(&mut s.map.nodes[id]);
    Ok(out)
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "table.insert",
            label: "Zeile oder Spalte einfügen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row?: n (neue Zeile an dieser Stelle) | col?: n (neue Spalte), after?: bool (dahinter statt davor), count?: n (Anzahl)} – neue Zellen übernehmen das Format der Nachbarzelle",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let after = usize::from(p.get("after").and_then(Json::as_bool) == Some(true));
                let (row, col) = (usize_param(p, "row")?, usize_param(p, "col")?);
                // riesige Zahlen: eins über der Grenze reicht für die Meldung und läuft nicht über
                let count = usize_param(p, "count")?.unwrap_or(1).clamp(1, MAX_ROWS.max(MAX_COLS) + 1);
                let (row, col) = (row.map(|r| r.min(MAX_ROWS)), col.map(|c| c.min(MAX_COLS)));
                with_table(s, p, |t| {
                    match (row, col) {
                        (Some(r), None) if t.rows() + count <= MAX_ROWS => (0..count).try_for_each(|_| t.insert_row_like(r + after, Some(r)))?,
                        (None, Some(c)) if t.cols() + count <= MAX_COLS => (0..count).try_for_each(|_| t.insert_col_like(c + after, Some(c)))?,
                        (Some(_), None) => return Err(format!("höchstens {MAX_ROWS} Zeilen")),
                        (None, Some(_)) => return Err(format!("höchstens {MAX_COLS} Spalten")),
                        _ => return Err("genau eines von `row` oder `col` angeben".into()),
                    }
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
                })
            },
        },
        CommandSpec {
            id: "table.insertCells",
            label: "Zellen einfügen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n, cols?: n, shift: right|down} – leere Zellen einfügen und die vorhandenen nach rechts oder unten verschieben",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let a = area(p)?;
                let shift = match str_param(p, "shift") {
                    Some("right") => Shift::Right,
                    Some("down") => Shift::Down,
                    _ => return Err("shift: right oder down".into()),
                };
                with_table(s, p, |t| {
                    t.shift_cells(a, shift)?;
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
                })
            },
        },
        CommandSpec {
            id: "table.delete",
            label: "Zeile oder Spalte löschen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row?: n | col?: n, count?: n (Anzahl)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (usize_param(p, "row")?, usize_param(p, "col")?);
                let count = usize_param(p, "count")?.unwrap_or(1).max(1);
                with_table(s, p, |t| {
                    match (row, col) {
                        (Some(r), None) => (0..count.min(MAX_ROWS)).try_for_each(|_| t.delete_row(r))?,
                        (None, Some(c)) => (0..count.min(MAX_COLS)).try_for_each(|_| t.delete_col(c))?,
                        _ => return Err("genau eines von `row` oder `col` angeben".into()),
                    }
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
                })
            },
        },
        CommandSpec {
            id: "table.deleteCells",
            label: "Zellen löschen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n, cols?: n, shift: left|up} – Zellen löschen und die übrigen nach links oder oben rücken",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let a = area(p)?;
                let shift = match str_param(p, "shift") {
                    Some("left") => Shift::Left,
                    Some("up") => Shift::Up,
                    _ => return Err("shift: left oder up".into()),
                };
                with_table(s, p, |t| {
                    t.shift_cells(a, shift)?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.merge",
            label: "Zellen verbinden",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col (linke obere Zelle), rows?: n, cols?: n (Ausdehnung, Standard 1)} – Texte kommen in die erste Zelle",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (need(p, "row")?, need(p, "col")?);
                let (rows, cols) = (usize_param(p, "rows")?.unwrap_or(1), usize_param(p, "cols")?.unwrap_or(1));
                with_table(s, p, |t| {
                    t.merge(row, col, rows, cols)?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.split",
            label: "Zellen teilen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col} – hebt die Verbindung auf, in der die Zelle liegt",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (need(p, "row")?, need(p, "col")?);
                with_table(s, p, |t| {
                    t.split(row, col)?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.splitCells",
            label: "Zellen in mehrere teilen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n (Zeilen, in die geteilt wird, Standard 1), cols?: n (Spalten, Standard 1), mergeRows?: n, mergeCols?: n (vorher so viele Zellen verbinden), each?: bool (nicht verbinden, sondern jede Zelle dieses Bereichs für sich teilen)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (need(p, "row")?, need(p, "col")?);
                let (rows, cols) = (usize_param(p, "rows")?.unwrap_or(1), usize_param(p, "cols")?.unwrap_or(1));
                let (mr, mc) = (usize_param(p, "mergeRows")?.unwrap_or(1).min(MAX_ROWS), usize_param(p, "mergeCols")?.unwrap_or(1).min(MAX_COLS));
                let each = p.get("each").and_then(Json::as_bool) == Some(true);
                with_table(s, p, |t| {
                    if each {
                        t.split_each(super::commands_look::clip(t, Merge { row, col, rows: mr.max(1), cols: mc.max(1) })?, rows, cols)?;
                        return Ok(json!({"rows": t.rows(), "cols": t.cols()}));
                    }
                    if mr * mc > 1 {
                        t.merge(row, col, mr, mc)?;
                    }
                    t.split_into(row, col, rows, cols)?;
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
                })
            },
        },
        CommandSpec {
            id: "table.moveRows",
            label: "Zeilen verschieben",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, rows?: n (Standard 1), up?: bool (sonst nach unten)} – tauscht mit der Nachbarzeile; liefert {row}: die neue erste Zeile, am Rand der Tabelle die alte",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, rows) = (need(p, "row")?, usize_param(p, "rows")?.unwrap_or(1));
                let up = p.get("up").and_then(Json::as_bool) == Some(true);
                with_table(s, p, |t| Ok(json!({"row": t.move_rows(row, rows, up)?})))
            },
        },
        CommandSpec {
            id: "table.transpose",
            label: "Zeilen und Spalten tauschen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                with_table(s, p, |t| {
                    t.transpose()?;
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
                })
            },
        },
        CommandSpec {
            id: "table.calc",
            label: "Rechnen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, fn: sum|avg|count|max|min, col?: n (Spalte ohne Kopfzeile) | row?: n, at?: {row, col} (Ergebniszelle; sonst neue Zeile unten bzw. Spalte rechts), label?: Text der neuen Zeile/Spalte, write?: bool (false: nur rechnen)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let f = str_param(p, "fn").ok_or("`fn` fehlt (sum, avg, count, max, min)")?.to_string();
                if !CALCS.contains(&f.as_str()) {
                    return Err(format!("fn: sum, avg, count, max oder min, nicht „{f}“"));
                }
                let (col, row) = (usize_param(p, "col")?, usize_param(p, "row")?);
                let at = match p.get("at") {
                    Some(a) if !a.is_null() => Some((need(a, "row")?, need(a, "col")?)),
                    _ => None,
                };
                let label = str_param(p, "label").map(String::from).unwrap_or_else(|| calc_label(&f).to_string());
                if p.get("write").and_then(Json::as_bool) == Some(false) {
                    let id = s.target(p)?;
                    let t = Table::of(&s.map.nodes[id]).ok_or("der Punkt hat keine Tabelle")?;
                    let (v, de) = t.calc(&f, col, row, None, &label)?;
                    return Ok(json!({"value": v, "text": format_number(v, de)}));
                }
                with_table(s, p, |t| {
                    let (r, c, text) = t.calc_into(&f, col, row, at, &label)?;
                    Ok(json!({"row": r, "col": c, "text": text}))
                })
            },
        },
    ]
}
