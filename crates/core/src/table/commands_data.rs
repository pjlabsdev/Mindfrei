//! Befehle für Inhalte: Zellen füllen, leeren, sortieren, Formeln, Umwandeln, Teilen der Tabelle.

use super::commands::{area, need, usize_param, with_table};
use super::commands_look::clip;
use super::*;

fn rows_param(p: &Json) -> Result<Vec<Vec<String>>> {
    let text = |x: &Json| x.as_str().map(String::from).unwrap_or_else(|| if x.is_null() { String::new() } else { x.to_string() });
    if let Some(c) = p.get("cells").and_then(Json::as_array) {
        return Ok(c.iter().map(|r| r.as_array().map(|r| r.iter().map(text).collect()).unwrap_or_else(|| vec![text(r)])).collect());
    }
    str_param(p, "text").map(|t| t.trim_end_matches(['\r', '\n']).lines().map(|l| l.split('\t').map(String::from).collect()).collect()).ok_or_else(|| "`cells` oder `text` fehlt".into())
}

/// Zellen zum Einfügen und, wenn es mitkommen soll, ihr Aussehen.
fn pasted(p: &Json) -> Result<(Vec<Vec<String>>, Option<TableFmt>)> {
    if let Some(t) = str_param(p, "html").and_then(crate::engine::html_table) {
        return Ok((t.cells, (p["format"] != json!(false)).then_some(t.fmt)));
    }
    Ok((rows_param(p)?, str_param(p, "format").map(TableFmt::decode)))
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "table.cell",
            label: "Zelle bearbeiten",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, text: Text (Zeilenumbrüche erlaubt)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (need(p, "row")?, need(p, "col")?);
                let text = str_param(p, "text").unwrap_or("").to_string();
                with_table(s, p, |t| {
                    t.set_text(row, col, &text)?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.paste",
            label: "Zellen einfügen und füllen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, cells: [[Text]] | text: Zellen durch Tab, Zeilen durch Zeilenumbruch | html: Tabelle, format?: Aussehen der Zellen als Kurzform wie `tableFormat`, bei html: false = ohne} – füllt ab dieser Zelle, die Tabelle wächst bei Bedarf",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (need(p, "row")?, need(p, "col")?);
                let from = pasted(p)?;
                with_table(s, p, |t| {
                    t.check_cell(row, col)?;
                    match &from {
                        (cells, Some(fmt)) => t.paste_part(row, col, &Table { cells: cells.clone(), fmt: fmt.clone() })?,
                        (cells, None) => t.paste(row, col, cells)?,
                    }
                    Ok(json!({"rows": t.rows(), "cols": t.cols()}))
                })
            },
        },
        CommandSpec {
            id: "table.clear",
            label: "Zellinhalte löschen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n, cols?: n (ohne row/col: ganze Tabelle)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let a = area(p)?;
                with_table(s, p, |t| {
                    let a = clip(t, a)?;
                    t.clear(a);
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.sort",
            label: "Tabelle sortieren",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, keys: [{col: n, type?: text|number|date, desc?: bool}], header?: bool (erste Zeile stehen lassen, Standard: true)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let mut keys = Vec::new();
                for k in p.get("keys").and_then(Json::as_array).into_iter().flatten() {
                    keys.push(SortKey {
                        col: need(k, "col")?,
                        kind: str_param(k, "type").map_or(Ok(SortKind::Text), |t| SortKind::from_id(t).ok_or("type: text, number oder date"))?,
                        desc: k.get("desc").and_then(Json::as_bool) == Some(true),
                    });
                }
                let header = p.get("header").and_then(Json::as_bool) != Some(false);
                with_table(s, p, |t| {
                    t.sort(&keys, header)?;
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.formula",
            label: "Formel in Zelle",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, formula: Text (=SUM(ABOVE), =A2*B2, =AVERAGE(B2:B5), =IF(B2>100;5;0) …)|null (entfernen), number?: Zahlenformat (0; 0,00; #.##0,00; 0 %)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (row, col) = (need(p, "row")?, need(p, "col")?);
                let (f, n) = (str_param(p, "formula").map(String::from), str_param(p, "number").map(String::from));
                with_table(s, p, |t| {
                    let text = t.set_formula(row, col, f.as_deref(), n.as_deref())?;
                    Ok(json!({"text": text}))
                })
            },
        },
        CommandSpec {
            id: "table.recalc",
            label: "Formeln neu berechnen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?}",
            enabled: always,
            undoable: true,
            run: |s, p| with_table(s, p, |t| Ok(json!({"failed": t.recalc()}))),
        },
        CommandSpec {
            id: "table.toText",
            label: "Tabelle in Text umwandeln",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, separator?: tab|paragraph|semicolon|comma|ein Zeichen (Standard: tab)} – der Text kommt unter den Text des Punkts, die Tabelle fällt weg",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let sep = separator(str_param(p, "separator").unwrap_or("tab")).ok_or("separator: tab, paragraph, semicolon, comma oder ein Zeichen")?;
                let id = s.target(p)?;
                let n = &mut s.map.nodes[id];
                if n.locked() {
                    return Err(crate::engine::LOCKED.into());
                }
                let text = Table::of(n).ok_or("der Punkt hat keine Tabelle")?.to_text(&sep);
                n.text = if n.text.trim().is_empty() { text } else { format!("{}\n{text}", n.text) };
                n.table = None;
                set_fmt(n, Default::default());
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "table.fromText",
            label: "Text in Tabelle umwandeln",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, separator?: tab|paragraph|semicolon|comma|ein Zeichen (Standard: semicolon), cols?: n} – macht aus dem Text des Punkts eine Tabelle",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let sep = separator(str_param(p, "separator").unwrap_or("semicolon")).ok_or("separator: tab, paragraph, semicolon, comma oder ein Zeichen")?;
                let cols = usize_param(p, "cols")?.filter(|c| *c > 0);
                let id = s.target(p)?;
                let n = &mut s.map.nodes[id];
                if n.locked() {
                    return Err(crate::engine::LOCKED.into());
                }
                if n.table.is_some() {
                    return Err("der Punkt hat schon eine Tabelle".into());
                }
                let t = Table::from_text(&n.text, &sep, cols)?;
                n.text.clear();
                let size = json!({"rows": t.rows(), "cols": t.cols()});
                t.store(n);
                Ok(size)
            },
        },
        CommandSpec {
            id: "table.splitTable",
            label: "Tabelle teilen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row: n (erste Zeile der zweiten Tabelle)} – die Zeilen ab hier kommen in einen neuen Punkt dahinter",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let row = need(p, "row")?;
                let id = s.target(p)?;
                if s.map.nodes[id].locked() {
                    return Err(crate::engine::LOCKED.into());
                }
                let whole = Table::of(&s.map.nodes[id]).ok_or("der Punkt hat keine Tabelle")?;
                if row == 0 || row >= whole.rows() {
                    return Err("die Tabelle lässt sich nur zwischen zwei Zeilen teilen".into());
                }
                if whole.fmt.merges.iter().any(|m| m.row < row && row < m.row + m.rows) {
                    return Err("hier geht eine verbundene Zelle durch – zuerst teilen".into());
                }
                let (mut top, mut below) = (whole.clone(), whole);
                while top.rows() > row {
                    top.delete_row(top.rows() - 1)?;
                }
                (0..row).try_for_each(|_| below.delete_row(0))?;
                let new = match s.map.nodes[id].parent {
                    Some(parent) => {
                        let new = s.map.add_child(parent, "");
                        let side = s.map.nodes[id].side;
                        s.map.nodes[new].side = side;
                        let kids = &mut s.map.nodes[parent].children;
                        kids.retain(|c| *c != new);
                        let at = kids.iter().position(|c| *c == id).map_or(kids.len(), |i| i + 1);
                        kids.insert(at, new);
                        new
                    }
                    None => s.map.add_child(id, ""),
                };
                top.store(&mut s.map.nodes[id]);
                below.store(&mut s.map.nodes[new]);
                Ok(json!({"id": new}))
            },
        },
    ]
}
