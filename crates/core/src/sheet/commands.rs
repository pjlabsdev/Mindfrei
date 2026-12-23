//! Befehle der Normblätter (`sheet.*`) und die Schriftkopf-/Rahmen-Teile von `style.paper`.

use super::*;
use crate::engine::{always, str_param, CommandSpec, Result, Session};
use std::path::{Path, PathBuf};

fn dir() -> Result<PathBuf> {
    library_dir().ok_or_else(|| "kein Ordner für eigene Vorlagen (MINDFREI_NORMBLATT_DIR setzen)".to_string())
}

fn setup(s: &Session) -> PageSetup {
    s.map.style.page.as_deref().map(PageSetup::decode).unwrap_or_default()
}

fn id_param(p: &Json) -> Result<&str> {
    str_param(p, "id").or_else(|| str_param(p, "name")).ok_or_else(|| "`id` fehlt (Kennung oder Name aus sheet.list)".to_string())
}

/// Wendet eine Vorlage auf die Map an; `fitOne` in `p` wie bei `style.paper`.
pub fn apply_template(s: &mut Session, t: &SheetTemplate, p: &Json) -> Json {
    let mut ps = setup(s);
    t.apply(&mut ps);
    if let Some(f) = p.get("fitOne").and_then(Json::as_bool) {
        ps.fit_one = f;
    }
    s.map.style.page = Some(ps.encode());
    json!({"applied": t.id, "name": t.name, "page": ps.encode()})
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "sheet.list",
            label: "Normblätter auflisten",
            menu: &[],
            shortcut: None,
            params: "{} – mitgelieferte und eigene Vorlagen für Schriftkopf und Rahmen: [{id, name, description, builtin, fields, frame, paper, default}]",
            enabled: always,
            undoable: false,
            run: |_, _| {
                let d = library_dir();
                let def = d.as_deref().and_then(default_template);
                Ok(json!(all_templates(d.as_deref()).iter().map(|t| t.summary(def.as_deref())).collect::<Vec<_>>()))
            },
        },
        CommandSpec {
            id: "sheet.apply",
            label: "Normblatt anwenden",
            menu: &[],
            shortcut: None,
            params: "{id: Kennung oder Name (sheet.list), fitOne?: bool (Map auf ein Blatt verkleinern)} – setzt Schriftkopf, Rahmen und ggf. Papier der Vorlage; eingetragene Inhalte gleicher Felder bleiben",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let id = id_param(p)?;
                let t = find_template(library_dir().as_deref(), id).ok_or_else(|| format!("Vorlage „{id}“ nicht gefunden"))?;
                Ok(apply_template(s, &t, p))
            },
        },
        CommandSpec {
            id: "sheet.save",
            label: "Als Normblatt speichern",
            menu: &[],
            shortcut: None,
            params: "{name: string, description?: string, paper?: bool (Papier, Rand und Kopfzeile mitspeichern), overwrite?: bool} – Schriftkopf und Rahmen der Map als eigene Vorlage",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let name = str_param(p, "name").ok_or("`name` fehlt")?;
                let ps = setup(s);
                if ps.title_block.fields.is_empty() {
                    return Err("die Map hat noch keinen Schriftkopf".into());
                }
                let with_paper = p.get("paper").and_then(Json::as_bool).unwrap_or(false);
                let t = SheetTemplate::from_setup(name, str_param(p, "description").unwrap_or_default(), &ps, with_paper);
                let id = save_template(&dir()?, &t, p.get("overwrite").and_then(Json::as_bool).unwrap_or(false))?;
                Ok(json!({"id": id, "name": t.name}))
            },
        },
        CommandSpec {
            id: "sheet.rename",
            label: "Normblatt umbenennen",
            menu: &[],
            shortcut: None,
            params: "{id: Kennung einer eigenen Vorlage, name: neuer Name}",
            enabled: always,
            undoable: false,
            run: |_, p| {
                let name = str_param(p, "newName").or_else(|| str_param(p, "to")).or_else(|| str_param(p, "name")).ok_or("`name` fehlt")?;
                let id = str_param(p, "id").ok_or("`id` fehlt")?;
                rename_template(&dir()?, id, name)?;
                Ok(json!({"id": id, "name": name.trim()}))
            },
        },
        CommandSpec {
            id: "sheet.delete",
            label: "Normblatt löschen",
            menu: &[],
            shortcut: None,
            params: "{id: Kennung einer eigenen Vorlage}",
            enabled: always,
            undoable: false,
            run: |_, p| {
                let id = str_param(p, "id").ok_or("`id` fehlt")?;
                delete_template(&dir()?, id)?;
                Ok(json!({"deleted": id}))
            },
        },
        CommandSpec {
            id: "sheet.setDefault",
            label: "Normblatt als Standard",
            menu: &[],
            shortcut: None,
            params: "{id: Kennung|null} – Vorlage, die neue Maps bekommen (null = keine)",
            enabled: always,
            undoable: false,
            run: |_, p| {
                let id = str_param(p, "id");
                set_default_template(&dir()?, id)?;
                Ok(json!({"default": id}))
            },
        },
        CommandSpec {
            id: "sheet.export",
            label: "Normblatt exportieren",
            menu: &[],
            shortcut: None,
            params: "{path: Datei (.normblatt), id?: Vorlage (sonst Schriftkopf und Rahmen der Map), name?: Name (bei der Map), paper?: bool} – Vorlage als Datei zum Weitergeben; ohne path kommt der Inhalt zurück",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let t = match str_param(p, "id") {
                    Some(id) => find_template(library_dir().as_deref(), id).ok_or_else(|| format!("Vorlage „{id}“ nicht gefunden"))?,
                    None => {
                        let ps = setup(s);
                        if ps.title_block.fields.is_empty() {
                            return Err("die Map hat noch keinen Schriftkopf".into());
                        }
                        let name = str_param(p, "name").map(str::to_string).unwrap_or_else(|| s.map.nodes[s.map.root].text.lines().next().unwrap_or("Normblatt").to_string());
                        SheetTemplate::from_setup(&name, "", &ps, p.get("paper").and_then(Json::as_bool).unwrap_or(false))
                    }
                };
                let Some(path) = str_param(p, "path") else { return Ok(t.to_json()) };
                let mut path = PathBuf::from(path);
                if path.extension().is_none() {
                    path.set_extension(EXT);
                }
                write_file(&t, &path)?;
                Ok(json!({"path": path.display().to_string(), "name": t.name}))
            },
        },
        CommandSpec {
            id: "sheet.import",
            label: "Normblatt importieren",
            menu: &[],
            shortcut: None,
            params: "{path: Datei (.normblatt), apply?: bool (gleich auf die Map anwenden), fitOne?: bool (dabei auf ein Blatt verkleinern)} – nimmt die Vorlage in die eigenen Vorlagen auf",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let path = str_param(p, "path").ok_or("`path` fehlt")?;
                let t = import_template(&dir()?, Path::new(path))?;
                let mut out = json!({"id": t.id, "name": t.name});
                if p.get("apply").and_then(Json::as_bool).unwrap_or(false) {
                    out["page"] = apply_template(s, &t, p)["page"].clone();
                }
                Ok(out)
            },
        },
    ]
}

/// Teile von `style.paper`: `frame` und `titleBlock`.
pub fn paper_params(ps: &mut PageSetup, p: &Json) -> Result<()> {
    if let Some(f) = p.get("frame") {
        if let Some(k) = f.as_str() {
            ps.frame.kind = FrameKind::parse(k).ok_or_else(|| format!("unbekannter Rahmen „{k}“ (none, simple, norm)"))?;
        } else if f.is_object() {
            if let Some(k) = f.get("kind").and_then(Json::as_str) {
                ps.frame.kind = FrameKind::parse(k).ok_or_else(|| format!("unbekannter Rahmen „{k}“ (none, simple, norm)"))?;
            }
            if let Some(b) = f.get("filing").and_then(Json::as_bool) {
                ps.frame.filing = b;
            }
            if let Some(b) = f.get("zones").and_then(Json::as_bool) {
                ps.frame.zones = b;
            }
        }
        ps.canvas |= ps.frame.on();
    }
    let Some(tb) = p.get("titleBlock") else { return Ok(()) };
    let t = &mut ps.title_block;
    let clean_v = |v: Option<&Json>| v.and_then(Json::as_str).map(clean_field).unwrap_or_default();
    if let Some(f) = tb.get("fields").and_then(Json::as_array) {
        let n_before = t.fields.len();
        t.fields = f.iter().take(TITLE_BLOCK_MAX).map(|row| (clean_v(row.get(0)), clean_v(row.get(1)))).collect();
        // Breite, groß und Zeilen: als drittes bis fünftes Element je Feld, sonst bleibt die Aufteilung bei gleicher Anzahl
        let spans: Vec<TbSpan> = f.iter().take(TITLE_BLOCK_MAX).filter_map(|row| row.get(2).and_then(Json::as_u64).map(|s| TbSpan::new(s.min(255) as u8, row.get(3).and_then(Json::as_bool).unwrap_or(false)).tall(row.get(4).and_then(Json::as_u64).unwrap_or(1).min(255) as u8).clamp())).collect();
        if spans.len() == t.fields.len() {
            t.layout = spans;
        } else if t.fields.len() != n_before {
            t.layout.clear();
        }
    }
    if tb.get("reset").and_then(Json::as_bool) == Some(true) {
        t.default_fields();
    }
    if let Some(id) = tb.get("preset").and_then(Json::as_str) {
        let pr = TbPreset::find(id).ok_or_else(|| format!("unbekannte Vorlage „{id}“ ({})", TITLE_BLOCK_PRESETS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")))?;
        SheetTemplate::from_preset(pr).apply(ps);
    }
    let t = &mut ps.title_block;
    let index = |v: &Json, n: usize| -> Result<usize> {
        let i = v.as_u64().ok_or("Feldnummer fehlt")? as usize;
        if i < n {
            Ok(i)
        } else {
            Err(format!("Feld {i} gibt es nicht (0–{})", n.saturating_sub(1)))
        }
    };
    if let Some(set) = tb.get("set") {
        let i = index(set.get("index").unwrap_or(&Json::Null), t.fields.len())?;
        if set.get("label").is_some() {
            t.fields[i].0 = clean_v(set.get("label"));
        }
        if set.get("value").is_some() {
            t.fields[i].1 = clean_v(set.get("value"));
        }
        let span = set.get("span").and_then(Json::as_u64);
        let big = set.get("big").and_then(Json::as_bool);
        let rows = set.get("rows").and_then(Json::as_u64);
        if span.is_some() || big.is_some() || rows.is_some() {
            let w = t.box_mm() * crate::page::MM_TO_PT;
            t.make_layout_explicit(w);
            let cur = t.layout[i];
            t.layout[i] = TbSpan::new(span.map_or(cur.span, |s| s.min(255) as u8), big.unwrap_or(cur.big)).tall(rows.map_or(cur.rows, |r| r.min(255) as u8)).clamp();
        }
    }
    if tb.get("autoLayout").and_then(Json::as_bool) == Some(true) {
        t.layout.clear();
    }
    if let Some(z) = tb.get("size").and_then(Json::as_f64) {
        t.resize(z as f32);
    }
    if let Some(w) = tb.get("width").and_then(Json::as_f64).filter(|w| w.is_finite()) {
        t.set_box_mm(w as f32);
    }
    if let Some(i) = tb.get("remove") {
        let i = index(i, t.fields.len())?;
        t.remove_field(i);
    }
    if let Some(m) = tb.get("move") {
        let n = t.fields.len();
        let from = index(m.get("from").unwrap_or(&Json::Null), n)?;
        let to = index(m.get("to").unwrap_or(&Json::Null), n)?;
        t.move_field(from, to);
    }
    if let Some(a) = tb.get("add") {
        if t.fields.len() >= TITLE_BLOCK_MAX {
            return Err(format!("höchstens {TITLE_BLOCK_MAX} Felder"));
        }
        let (l, v) = if a.is_array() { (clean_v(a.get(0)), clean_v(a.get(1))) } else { ("Feld".to_string(), String::new()) };
        let at = tb.get("at").and_then(Json::as_u64).map_or(t.fields.len(), |i| (i as usize).min(t.fields.len()));
        let span = TbSpan::new(a.get(2).and_then(Json::as_u64).unwrap_or(4).min(255) as u8, false).clamp();
        t.insert_field(at, (l, v), span);
        t.on = true;
        ps.canvas = true;
    }
    let t = &mut ps.title_block;
    if let Some(on) = tb.get("on").and_then(Json::as_bool) {
        t.on = on;
        // ein Schriftkopf braucht ein Blatt
        ps.canvas |= on;
        if on && t.fields.is_empty() {
            t.default_fields();
        }
    }
    let t = &mut ps.title_block;
    if let Some(c) = tb.get("corner").and_then(Json::as_str) {
        t.corner = Corner::parse(c).ok_or_else(|| format!("unbekannte Ecke „{c}“ (br, bl, tr, tl)"))?;
    }
    if let Some(c) = tb.get("pages").and_then(Json::as_str) {
        t.pages = TbPages::parse(c).ok_or_else(|| format!("unbekannte Auswahl „{c}“ (all, first, last)"))?;
    }
    Ok(())
}
