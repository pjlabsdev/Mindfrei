//! Befehle für Tabellen.

use super::*;

pub(super) fn usize_param(p: &Json, k: &str) -> Result<Option<usize>> {
    match p.get(k) {
        None | Some(Json::Null) => Ok(None),
        Some(v) => v.as_u64().map(|x| Some(x as usize)).ok_or_else(|| format!("`{k}` muss eine Zahl ab 0 sein")),
    }
}

pub(super) fn need(p: &Json, k: &str) -> Result<usize> {
    usize_param(p, k)?.ok_or_else(|| format!("`{k}` fehlt"))
}

/// Tabelle des Punkts aus den Parametern holen, ändern und zurückschreiben.
pub(super) fn with_table(s: &mut Session, p: &Json, f: impl FnOnce(&mut Table) -> Result<Json>) -> Result<Json> {
    let id: NodeId = s.target(p)?;
    if s.map.nodes[id].locked() {
        return Err("der Punkt ist gesperrt".into());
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
            params: "{id|path|find?, row?: n (neue Zeile an dieser Stelle) | col?: n (neue Spalte), after?: bool (dahinter statt davor)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let after = usize::from(p.get("after").and_then(Json::as_bool) == Some(true));
                let (row, col) = (usize_param(p, "row")?, usize_param(p, "col")?);
                with_table(s, p, |t| {
                    match (row, col) {
                        (Some(r), None) => t.insert_row(r + after)?,
                        (None, Some(c)) => t.insert_col(c + after)?,
                        _ => return Err("genau eines von `row` oder `col` angeben".into()),
                    }
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
                })
            },
        },
        CommandSpec {
            id: "table.delete",
            label: "Zeile oder Spalte löschen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row?: n | col?: n}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (usize_param(p, "row")?, usize_param(p, "col")?);
                with_table(s, p, |t| {
                    match (row, col) {
                        (Some(r), None) => t.delete_row(r)?,
                        (None, Some(c)) => t.delete_col(c)?,
                        _ => return Err("genau eines von `row` oder `col` angeben".into()),
                    }
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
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
        CommandSpec {
            id: "table.fill",
            label: "Zellfarbe",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n, cols?: n, color: #rrggbb|null}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (need(p, "row")?, need(p, "col")?);
                let (rows, cols) = (usize_param(p, "rows")?.unwrap_or(1), usize_param(p, "cols")?.unwrap_or(1));
                let color = str_param(p, "color").map(String::from);
                with_table(s, p, |t| {
                    t.set_fill(row, col, rows, cols, color.as_deref())?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.width",
            label: "Spaltenbreite",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, col, width: 20–600 px|null (automatisch)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let col = need(p, "col")?;
                let w = p.get("width").and_then(Json::as_f64).map(|x| x as f32);
                with_table(s, p, |t| {
                    t.set_width(col, w)?;
                    Ok(json!({}))
                })
            },
        },
    ]
}
