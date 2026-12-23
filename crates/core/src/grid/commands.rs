//! Befehle für das Raster: `grid.set`, `grid.setDefault`, `grid.align`, `inspect.grid`.

use super::*;
use crate::engine::{always, cmd, CommandSpec, Result, Session};
use serde_json::{json, Value as Json};

/// Stand des Rasters als JSON (gleiche Namen wie bei `grid.set`).
fn describe(s: &Session) -> Json {
    let g = &s.map.style.grid_setup;
    json!({
        "show": s.map.style.grid, "kind": g.kind.id(), "step": g.step_mm, "major": g.major, "color": g.color, "strength": g.strength,
        "snap": g.snap, "anchor": g.anchor.id(), "print": g.print,
        "presets": PRESETS.iter().map(|p| json!({"id": p.0, "name": p.1})).collect::<Vec<_>>(),
    })
}

fn set(s: &mut Session, p: &Json) -> Result<Json> {
    let mut g = if p.get("reset").and_then(Json::as_bool) == Some(true) { GridSetup::default() } else { s.map.style.grid_setup.clone() };
    let mut show = s.map.style.grid;
    if let Some(id) = p.get("preset").and_then(Json::as_str) {
        let pr = PRESETS.iter().find(|x| x.0 == id).ok_or_else(|| format!("unbekanntes Raster „{id}“ ({})", PRESETS.map(|x| x.0).join(", ")))?;
        (g.kind, g.step_mm, g.major) = (pr.2, pr.3, pr.4);
        show = true;
    }
    if let Some(v) = p.get("kind").and_then(Json::as_str) {
        g.kind = GridKind::parse(v).ok_or_else(|| format!("unbekannte Rasterart „{v}“ (dots, lines, crosses)"))?;
    }
    if let Some(v) = p.get("step").and_then(Json::as_f64).filter(|v| v.is_finite()) {
        g.step_mm = (v as f32).clamp(STEP_MM.0, STEP_MM.1);
    }
    if let Some(v) = p.get("major").and_then(Json::as_u64) {
        g.major = v.min(MAJOR_MAX as u64) as u32;
    }
    if let Some(v) = p.get("color") {
        g.color = match v.as_str() {
            None | Some("") => None,
            Some(c) => Some(crate::theme::valid_color(c).filter(|c| !crate::theme::is_no_color(Some(c))).ok_or("Farbe als #rrggbb")?),
        };
    }
    if let Some(v) = p.get("strength").and_then(Json::as_u64) {
        g.strength = v.clamp(10, 100) as u32;
    }
    if let Some(v) = p.get("anchor").and_then(Json::as_str) {
        g.anchor = Anchor::parse(v).ok_or_else(|| format!("unbekannte Stelle „{v}“ (corner, center)"))?;
    }
    let flag = |k: &str| p.get(k).and_then(Json::as_bool);
    g.snap = flag("snap").unwrap_or(g.snap);
    g.print = flag("print").unwrap_or(g.print);
    s.map.style.grid = flag("show").unwrap_or(show);
    s.map.style.grid_setup = g;
    Ok(describe(s))
}

/// Raster dieser Map (oder das ab Werk) für neue Maps festlegen.
fn set_default(s: &mut Session, p: &Json) -> Result<Json> {
    let file = standard::file().ok_or("kein Ordner für das Standardraster (MINDFREI_RASTER setzen)")?;
    let reset = p.get("reset").and_then(Json::as_bool) == Some(true);
    let grid = if reset { None } else { standard::of_map(&s.map) };
    standard::store(&file, grid.as_deref())?;
    Ok(json!({"default": if grid.is_some() { "map" } else { "factory" }}))
}

/// Wie `describe`, dazu: Bekommen neue Maps schon dieses Raster?
fn inspect(s: &Session) -> Json {
    let mut v = describe(s);
    let saved = standard::file().and_then(|f| standard::load(&f));
    v["is_default"] = json!(saved == standard::of_map(&s.map));
    v
}

fn align_cmd(s: &mut Session, p: &Json) -> Result<Json> {
    let all = p.get("all").and_then(Json::as_bool).unwrap_or(false);
    let ids: Option<Vec<NodeId>> = match p.get("ids").and_then(Json::as_array) {
        _ if all => None,
        Some(l) => Some(l.iter().map(|v| s.target(&json!({"id": v}))).collect::<Result<_>>()?),
        None => Some(vec![s.target(p)?]),
    };
    if ids.as_ref().is_some_and(|l| l.iter().all(|&i| i == s.map.root)) {
        return Err("das zentrale Thema bleibt in der Mitte – `all: true` richtet die ganze Map aus".into());
    }
    let measure = crate::engine::measurer().ok_or("Lage der Punkte ist hier nicht bekannt (kein Zeichenkern angemeldet)")?;
    let spots = measure(s);
    // eingeklappte Punkte haben keine Lage: sie wandern mit ihrem sichtbaren Punkt mit
    if ids.as_ref().is_some_and(|l| !spots.iter().any(|p| l.contains(&p.id))) {
        return Err("der Punkt ist eingeklappt und hat keine Lage – erst ausklappen".into());
    }
    let setup = s.map.style.grid_setup.clone();
    let moved = align(&mut s.map, &setup, &spots, ids.as_deref());
    Ok(json!({"moved": moved}))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("grid.set", "Raster einstellen", ["Raster", "Darstellung"], None, "{show?: bool, preset?: dots|dots5|squared|millimeter|drawing, kind?: dots|lines|crosses, step?: Abstand in mm (1–100, bei Maßstab 1:1), major?: jede soundsovielte Linie kräftiger (0 = keine, höchstens 20), color?: \"#rrggbb\"|null (null = passend zum Papier), strength?: Deckkraft 10–100, snap?: bool (Punkte rasten beim Ziehen ein), anchor?: corner|center (welche Stelle eines Punkts am Raster liegt), print?: bool (auch in Druck, PDF und Bildern), reset?: bool}", always, set),
        CommandSpec {
            id: "grid.setDefault",
            label: "Raster als Standard für neue Maps",
            menu: &[],
            shortcut: None,
            params: "{reset?: bool (wieder das Raster ab Werk)} – neue Maps bekommen das Raster dieser Map, auch in der App",
            enabled: always,
            undoable: false,
            run: set_default,
        },
        cmd!("grid.align", "Am Raster ausrichten", ["Raster", "Ausrichten"], None, "{id|path|find?, ids?: [id, …], all?: bool} – legt Punkte mit ihrem Zweig (all: jeden sichtbaren Punkt der Map einzeln) auf die nächste freie Stelle des Rasters; eingeklappte Unterpunkte wandern mit", always, align_cmd),
        cmd!(query "inspect.grid", "Raster lesen", [], None, "{} – Einstellungen des Rasters; is_default: neue Maps bekommen genau dieses Raster", always, |s, _| Ok(inspect(s))),
    ]
}
