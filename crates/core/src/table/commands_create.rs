//! Befehle, die eine Tabelle anlegen oder ihre Texte im Ganzen umschreiben.

use super::commands::{area, need, with_table};
use super::commands_look::clip;
use super::*;

/// Punkt für eine neue Tabelle: der angegebene, wenn er noch keine hat, sonst ein neuer Unterpunkt.
pub(super) fn host(s: &mut Session, p: &Json) -> Result<NodeId> {
    let id = s.target(p)?;
    if s.map.nodes[id].table.is_none() {
        if s.map.nodes[id].locked() {
            return Err("der Punkt ist gesperrt".into());
        }
        return Ok(id);
    }
    let new = s.map.add_child(id, "");
    s.map.nodes[id].folded = false;
    s.sel = new;
    Ok(new)
}

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "table.create",
            label: "Tabelle einfügen",
            menu: &["Einfügen", "Tabelle"],
            shortcut: None,
            params: "{id|path|find?, rows: n, cols: n, colWidth?: 20–600 px (feste Spaltenbreite), width?: px (Breite der ganzen Tabelle, gleichmäßig verteilt), rowHeight?: 12–600 px, style?: Formatvorlage} – hat der Punkt schon eine Tabelle, kommt die neue in einen neuen Unterpunkt; gibt id zurück",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let (rows, cols) = (need(p, "rows")?, need(p, "cols")?);
                if !(1..=MAX_ROWS).contains(&rows) || !(1..=MAX_COLS).contains(&cols) {
                    return Err(format!("1–{MAX_ROWS} Zeilen und 1–{MAX_COLS} Spalten"));
                }
                let mut t = Table::new(rows, cols);
                if let Some(x) = str_param(p, "style") {
                    if !style_exists(x) {
                        return Err(format!("unbekannte Formatvorlage „{x}“"));
                    }
                    t.fmt.style = x.into();
                }
                let px = |k: &str| p.get(k).and_then(Json::as_f64).map(|v| v as f32);
                if let Some(w) = px("colWidth").or(px("width").map(|w| w / cols as f32)) {
                    (0..cols).try_for_each(|c| t.set_width(c, Some(w.clamp(WIDTH_RANGE.0, WIDTH_RANGE.1))))?;
                }
                if let Some(h) = px("rowHeight") {
                    (0..rows).try_for_each(|r| t.set_height(r, Some(h.clamp(HEIGHT_RANGE.0, HEIGHT_RANGE.1))))?;
                }
                let id = host(s, p)?;
                t.store(&mut s.map.nodes[id]);
                Ok(json!({"id": id}))
            },
        },
        CommandSpec {
            id: "table.quick",
            label: "Schnelltabelle",
            menu: &["Einfügen", "Tabelle"],
            shortcut: None,
            params: "{id|path|find?, name: calendar|schedule|matrix|costs|list|compare, month?: JJJJ-MM (Kalender, Standard: dieser Monat)} – hat der Punkt schon eine Tabelle, kommt die neue in einen neuen Unterpunkt; gibt id zurück",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let month = str_param(p, "month").map_or_else(this_month, String::from);
                let t = Table::quick(str_param(p, "name").unwrap_or(""), &month)?;
                let id = host(s, p)?;
                t.store(&mut s.map.nodes[id]);
                Ok(json!({"id": id}))
            },
        },
        CommandSpec {
            id: "table.case",
            label: "Groß-/Kleinschreibung in Zellen",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n, cols?: n (ohne row/col: ganze Tabelle), mode: sentence|lower|upper|title|toggle}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let a = area(p)?;
                let mode = str_param(p, "mode").unwrap_or("").to_string();
                with_table(s, p, |t| {
                    let a = clip(t, a)?;
                    for row in t.cells.iter_mut().skip(a.row).take(a.rows) {
                        for x in &mut row[a.col..a.col + a.cols] {
                            *x = crate::engine::change_case(x, &mode).ok_or_else(|| format!("unbekannte Schreibweise „{mode}“"))?;
                        }
                    }
                    Ok(json!({}))
                })
            },
        },
        CommandSpec {
            id: "table.fontStep",
            label: "Schrift in Zellen größer oder kleiner",
            menu: &["Tabelle"],
            shortcut: None,
            params: "{id|path|find?, row, col, rows?: n, cols?: n (ohne row/col: ganze Tabelle), delta: n (Stufen), points?: bool (je 1 Punkt statt je Stufe)}",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let a = area(p)?;
                let delta = p.get("delta").and_then(Json::as_i64).unwrap_or(1);
                let points = p.get("points").and_then(Json::as_bool) == Some(true);
                with_table(s, p, |t| {
                    let a = clip(t, a)?;
                    t.format(a, |f| {
                        let mut v = f.size.unwrap_or(CELL_SIZE);
                        for _ in 0..delta.unsigned_abs().min(20) {
                            v = match (points, delta > 0) {
                                (true, up) => v + if up { 1.0 } else { -1.0 },
                                (_, true) => crate::model::FONT_SIZES.iter().copied().find(|s| *s > v + 0.05).unwrap_or(v + 8.0),
                                _ => crate::model::FONT_SIZES.iter().rev().copied().find(|s| *s < v - 0.05).unwrap_or(v - 1.0),
                            };
                        }
                        f.size = Some(v.clamp(MIN_SIZE, MAX_SIZE));
                    });
                    Ok(json!({}))
                })
            },
        },
    ]
}
