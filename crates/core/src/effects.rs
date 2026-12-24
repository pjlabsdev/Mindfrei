//! Formeffekte eines Themas wie in Word: Schatten mit Farbe, Transparenz, Weichzeichnen, Abstand und
//! Winkel sowie Leuchten.

use crate::engine::{always, cmd, color_param, CommandSpec, Result};
use crate::model::{Node, P_GLOW, P_SHADOW, P_SHADOW_LOOK};
use crate::more::{kv, kv_get, set_kv};
use serde_json::{json, Value as Json};

/// Aussehen des Schattens; Längen in Punkt, Transparenz in Prozent, Winkel in Grad (0 = rechts, im Uhrzeigersinn).
#[derive(Clone, Debug, PartialEq)]
pub struct Shadow {
    pub color: String,
    pub transparency: f32,
    pub blur: f32,
    pub distance: f32,
    pub angle: f32,
}

impl Default for Shadow {
    fn default() -> Self {
        Shadow { color: "#000000".into(), transparency: 82.0, blur: 0.0, distance: 5.0, angle: 53.0 }
    }
}

/// Leuchten rund um das Thema.
#[derive(Clone, Debug, PartialEq)]
pub struct Glow {
    /// `None`: in der Farbe des Asts
    pub color: Option<String>,
    pub transparency: f32,
    pub size: f32,
}

/// Größte Werte der Regler
pub const BLUR_MAX: f32 = 50.0;
pub const DISTANCE_MAX: f32 = 50.0;
pub const GLOW_MAX: f32 = 40.0;
/// Transparenz des Leuchtens ohne eigene Angabe
const GLOW_FADE: f32 = 60.0;

fn number(v: &[(String, String)], key: &str, hi: f32) -> Option<f32> {
    kv_get(v, key)?.parse::<f32>().ok().filter(|x| x.is_finite()).map(|x| x.clamp(0.0, hi))
}

impl Shadow {
    /// Schatten des Punkts; `None`, wenn er keinen hat.
    pub fn of(n: &Node) -> Option<Shadow> {
        (n.prop(P_SHADOW) == Some("true")).then(|| {
            let (v, d) = (kv(n.prop(P_SHADOW_LOOK)), Shadow::default());
            Shadow {
                color: kv_get(&v, "color").map_or(d.color, String::from),
                transparency: number(&v, "transparency", 100.0).unwrap_or(d.transparency),
                blur: number(&v, "blur", BLUR_MAX).unwrap_or(d.blur),
                distance: number(&v, "distance", DISTANCE_MAX).unwrap_or(d.distance),
                angle: number(&v, "angle", 360.0).unwrap_or(d.angle),
            }
        })
    }
}

impl Glow {
    /// Leuchten des Punkts; `None`, wenn er keines hat.
    pub fn of(n: &Node) -> Option<Glow> {
        let v = kv(n.prop(P_GLOW));
        let size = number(&v, "size", GLOW_MAX).filter(|s| *s > 0.0)?;
        Some(Glow { color: kv_get(&v, "color").map(String::from), transparency: number(&v, "transparency", 100.0).unwrap_or(GLOW_FADE), size })
    }
}

/// Anteil der Deckung bei `transparency` Prozent.
pub fn opacity(transparency: f32) -> f32 {
    1.0 - transparency.clamp(0.0, 100.0) / 100.0
}

/// Transparenz (Prozent) aus einer Eigenschaft wie `MINDFREI_FILL` oder `MINDFREI_BORDER`.
pub fn transparency(v: &[(String, String)]) -> f32 {
    number(v, "transparency", 100.0).unwrap_or(0.0)
}

/// Zahl aus den Parametern: `None` fehlt, `Some(None)` zurücksetzen.
fn param(p: &Json, key: &str, hi: f32) -> Result<Option<Option<String>>> {
    match p.get(key) {
        None => Ok(None),
        Some(Json::Null) => Ok(Some(None)),
        Some(v) => match v.as_f64().filter(|x| x.is_finite()) {
            Some(x) => Ok(Some(Some(format!("{}", (x as f32).clamp(0.0, hi))))),
            None => Err(format!("`{key}`: Zahl von 0 bis {hi} oder null")),
        },
    }
}

/// Farbe und Zahlen aus den Parametern in die Eigenschaft `prop` übernehmen; ob etwas angegeben war.
fn take(n: &mut Node, prop: &str, p: &Json, keys: &[(&str, f32)]) -> Result<bool> {
    let mut v = kv(n.prop(prop));
    let mut any = false;
    if p.get("color").is_some() {
        set_kv(&mut v, "color", color_param(p, "color")?.filter(|c| !crate::theme::is_no_color(Some(c))));
        any = true;
    }
    for &(key, hi) in keys {
        if let Some(x) = param(p, key, hi)? {
            set_kv(&mut v, key, x);
            any = true;
        }
    }
    n.set_prop(prop, crate::more::kv_text(&v).as_deref());
    Ok(any)
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("node.shadow", "Schatten", ["Format", "Thema"], None, "{id|path|find?, shadow?: bool (ohne jede Angabe umschalten), color?: #rrggbb|null, transparency?: 0–100|null, blur?: 0–50|null (weicher Rand), distance?: 0–50|null, angle?: 0–360|null (0 = rechts, 90 = unten)} – null: Standardwert", always, |s, p| {
            let id = s.target(p)?;
            let n = &mut s.map.nodes[id];
            let had = n.prop(P_SHADOW) == Some("true");
            let look = take(n, P_SHADOW_LOOK, p, &[("transparency", 100.0), ("blur", BLUR_MAX), ("distance", DISTANCE_MAX), ("angle", 360.0)])?;
            let on = p.get("shadow").and_then(Json::as_bool).unwrap_or(look || !had);
            n.set_prop(P_SHADOW, on.then_some("true"));
            Ok(json!({"shadow": on}))
        }),
        cmd!("node.glow", "Leuchten", ["Format", "Thema"], None, "{id|path|find?, size?: 0–40|null (0 oder null: kein Leuchten; fehlt: 8, wenn noch keins da ist), color?: #rrggbb|null (null: Astfarbe), transparency?: 0–100|null}", always, |s, p| {
            let id = s.target(p)?;
            let n = &mut s.map.nodes[id];
            take(n, P_GLOW, p, &[("transparency", 100.0), ("size", GLOW_MAX)])?;
            if p.get("size").is_none() && Glow::of(n).is_none() {
                let mut v = kv(n.prop(P_GLOW));
                set_kv(&mut v, "size", Some("8".into()));
                n.set_prop(P_GLOW, crate::more::kv_text(&v).as_deref());
            }
            let g = Glow::of(n);
            if g.is_none() {
                n.set_prop(P_GLOW, None);
            }
            Ok(json!({"glow": g.map(|g| g.size)}))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Session;
    use crate::model::Map;

    #[test]
    fn shadow_and_glow_are_set_saved_and_reset() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "A");
        let mut s = Session::new(m);
        assert_eq!(Shadow::of(&s.map.nodes[a]), None);
        s.execute("node.shadow", json!({"id": a})).unwrap();
        assert_eq!(Shadow::of(&s.map.nodes[a]), Some(Shadow::default()));
        // eine Angabe zum Aussehen schaltet nicht um
        s.execute("node.shadow", json!({"id": a, "color": "#112233", "blur": 400, "angle": 90})).unwrap();
        s.execute("node.glow", json!({"id": a, "color": "#ff0000"})).unwrap();
        let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        let n = &back.nodes[back.nodes[back.root].children[0]];
        assert_eq!(Shadow::of(n), Some(Shadow { color: "#112233".into(), blur: BLUR_MAX, angle: 90.0, ..Shadow::default() }));
        assert_eq!(Glow::of(n), Some(Glow { color: Some("#ff0000".into()), transparency: GLOW_FADE, size: 8.0 }));
        // ausgeschaltet merkt sich der Schatten sein Aussehen
        s.execute("node.shadow", json!({"id": a})).unwrap();
        assert_eq!(Shadow::of(&s.map.nodes[a]), None);
        s.execute("node.shadow", json!({"id": a, "shadow": true})).unwrap();
        assert_eq!(Shadow::of(&s.map.nodes[a]).map(|x| x.angle), Some(90.0));
        s.execute("node.glow", json!({"id": a, "size": 0})).unwrap();
        assert!(s.map.nodes[a].prop(P_GLOW).is_none());
        for (cmd, bad) in [("node.shadow", json!({"id": a, "blur": "viel"})), ("node.glow", json!({"id": a, "color": "rot"}))] {
            assert!(s.execute(cmd, bad).is_err(), "{cmd}");
        }
    }

    #[test]
    fn fill_and_border_know_transparency_and_none() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "A");
        let mut s = Session::new(m);
        s.execute("node.fill", json!({"id": a, "color": "#336699", "transparency": 40, "pattern": "dots"})).unwrap();
        s.execute("node.border", json!({"id": a, "none": true, "transparency": 25})).unwrap();
        let n = &s.map.nodes[a];
        assert_eq!(n.background.as_deref(), Some("#336699"));
        assert_eq!(transparency(&kv(n.prop(crate::model::P_FILL))), 40.0);
        assert_eq!(kv_get(&kv(n.prop(crate::model::P_BORDER)), "none"), Some("true"));
        // eine Füllung in einem Schritt gegen eine andere tauschen
        let steps = s.undo.len();
        s.execute("node.fill", json!({"id": a, "color": null, "transparency": null, "pattern": null, "gradient": "radial"})).unwrap();
        assert_eq!((s.undo.len(), s.map.nodes[a].background.as_deref()), (steps + 1, None));
        assert_eq!(s.map.nodes[a].prop(crate::model::P_FILL), Some("gradient=radial"));
        assert!(s.execute("node.fill", json!({"id": a, "color": "blau"})).is_err());
        assert!(s.execute("node.border", json!({"id": a, "transparency": "halb"})).is_err());
    }
}
