//! Gespeicherte Ansichten: Zoom, Ausschnitt, eingeklappte Äste, Fokus und Filter unter einem Namen.

use crate::condition::Condition;
use crate::engine::{always, cmd, str_param, CommandSpec, Result, Session};
use crate::model::{Map, NodeId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

/// Ansichten der Seite als JSON (am zentralen Thema)
pub const P_VIEWS: &str = "MINDFREI_VIEWS";
const MAX_VIEWS: usize = 100;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedView {
    pub name: String,
    /// 1 = 100 %; ohne Zoom bleibt der Ausschnitt, wie er ist
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f32>,
    /// Stelle der Mindmap in der Mitte des Fensters
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center: Option<(f32, f32)>,
    /// Kennungen der eingeklappten Punkte
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub folded: Vec<String>,
    /// Kennung des Punkts, auf den die Ansicht beschränkt ist
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<Condition>,
}

pub fn of(m: &Map) -> Vec<SavedView> {
    m.nodes.get(m.root).and_then(|n| n.prop(P_VIEWS)).and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
}

fn set(m: &mut Map, views: &[SavedView]) {
    let t = (!views.is_empty()).then(|| serde_json::to_string(views).ok()).flatten();
    let root = m.root;
    m.nodes[root].set_prop(P_VIEWS, t.as_deref());
}

fn at(views: &[SavedView], name: &str) -> Option<usize> {
    views.iter().position(|v| v.name.to_lowercase() == name.trim().to_lowercase())
}

fn by_uid(m: &Map, uid: &str) -> Option<NodeId> {
    m.preorder().into_iter().find(|&i| m.nodes[i].uid == uid)
}

fn named(p: &Json) -> Result<String> {
    let n = crate::model::clean_text(str_param(p, "name").unwrap_or_default().trim());
    if n.is_empty() { Err("`name` fehlt".into()) } else { Ok(n) }
}

fn index(s: &Session, p: &Json) -> Result<usize> {
    let n = named(p)?;
    at(&of(&s.map), &n).ok_or_else(|| format!("die Ansicht „{n}“ gibt es nicht (siehe inspect.views)"))
}

fn any(s: &Session, _: NodeId) -> Result<()> {
    if of(&s.map).is_empty() { Err(NONE.into()) } else { Ok(()) }
}

pub const NONE: &str = "es ist noch keine Ansicht gespeichert";

/// Zoom, mit dem die Oberfläche etwas anfangen kann.
fn sane(z: f64) -> Option<f32> {
    z.is_finite().then(|| (z as f32).clamp(0.02, 8.0))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("view.save", "Ansicht speichern", ["Ansicht", "Ansichten"], None, "{name: string, zoom?: number (1 = 100 %), x?, y?: Stelle der Mindmap in der Fenstermitte, focus?: Punkt, auf den die Ansicht beschränkt ist, overwrite?: bool} – hält dazu eingeklappte Äste und den Filter fest", always, |s, p| {
            let name = named(p)?;
            let mut all = of(&s.map);
            let old = at(&all, &name);
            if old.is_some() && p.get("overwrite").and_then(Json::as_bool) != Some(true) {
                return Err(format!("die Ansicht „{name}“ gibt es schon – mit `overwrite: true` ersetzen"));
            }
            if old.is_none() && all.len() >= MAX_VIEWS {
                return Err(format!("höchstens {MAX_VIEWS} Ansichten"));
            }
            let num = |k: &str| p.get(k).and_then(Json::as_f64).filter(|v| v.is_finite()).map(|v| v as f32);
            let focus = p.get("focus").filter(|v| !v.is_null()).map(|v| s.node_ref(Some(v))).transpose()?;
            let closed: Vec<NodeId> = s.map.preorder().into_iter().filter(|&i| s.map.nodes[i].folded).collect();
            let v = SavedView {
                name,
                zoom: p.get("zoom").and_then(Json::as_f64).and_then(sane),
                center: num("x").zip(num("y")),
                folded: closed.into_iter().map(|i| s.map.ensure_uid(i)).collect(),
                focus: focus.map(|i| s.map.ensure_uid(i)),
                filter: crate::filter::of(&s.map),
            };
            match old {
                Some(i) => all[i] = v,
                None => all.push(v),
            }
            set(&mut s.map, &all);
            Ok(json!({"views": all.len()}))
        }),
        cmd!("view.apply", "Ansicht zeigen", [], None, "{name: string} – klappt Äste ein und aus, setzt den Filter und gibt {zoom, center, focus} für das Fenster zurück", any, |s, p| {
            let v = of(&s.map).swap_remove(index(s, p)?);
            for id in s.map.preorder() {
                let shut = !s.map.nodes[id].uid.is_empty() && v.folded.contains(&s.map.nodes[id].uid) && !s.map.nodes[id].children.is_empty();
                if s.map.nodes[id].folded != shut {
                    s.map.nodes[id].folded = shut;
                }
            }
            crate::filter::set(&mut s.map, v.filter.as_ref());
            let focus = v.focus.as_deref().and_then(|u| by_uid(&s.map, u));
            Ok(json!({"zoom": v.zoom, "center": v.center, "focus": focus}))
        }),
        cmd!("view.remove", "Ansicht löschen", [], None, "{name: string}", any, |s, p| {
            let i = index(s, p)?;
            let mut all = of(&s.map);
            all.remove(i);
            set(&mut s.map, &all);
            Ok(json!({}))
        }),
        cmd!("view.rename", "Ansicht umbenennen", [], None, "{name: string, newName: string}", any, |s, p| {
            let i = index(s, p)?;
            let to = named(&json!({"name": str_param(p, "newName").unwrap_or_default()})).map_err(|_| "`newName` fehlt")?;
            let mut all = of(&s.map);
            if at(&all, &to).is_some_and(|j| j != i) {
                return Err(format!("die Ansicht „{to}“ gibt es schon"));
            }
            all[i].name = to;
            set(&mut s.map, &all);
            Ok(json!({}))
        }),
        cmd!(query "inspect.views", "Gespeicherte Ansichten", [], None, "{} – {views: [{name, zoom, center, folded: Kennungen, focus, filter}]}, zeigen mit view.apply", always, |s, _| {
            Ok(json!({"views": of(&s.map)}))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_brings_back_folds_filter_and_place() {
        let mut s = Session::new(Map::new("Plan"));
        for (path, text) in [("", "A"), ("", "B"), ("0", "A1"), ("1", "B1")] {
            s.execute("node.addChild", json!({"path": path, "text": text})).unwrap();
        }
        assert!(!s.can("view.apply"));
        s.execute("node.set", json!({"path": "0", "folded": true})).unwrap();
        assert!(s.map.nodes[s.resolve_path("0").unwrap()].folded);
        s.execute("filter.set", json!({"text": "B"})).unwrap();
        s.execute("view.save", json!({"name": "Übersicht", "zoom": 0.5, "x": 10, "y": -20, "focus": "1"})).unwrap();
        assert!(s.execute("view.save", json!({"name": "übersicht"})).is_err(), "nicht still ersetzen");
        s.execute("view.expandAll", json!({})).unwrap();
        s.execute("filter.clear", json!({})).unwrap();
        s.map = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        let r = s.execute("view.apply", json!({"name": "Übersicht"})).unwrap();
        assert_eq!((r["zoom"].as_f64(), r["center"][1].as_f64()), (Some(0.5), Some(-20.0)));
        assert_eq!(r["focus"].as_u64(), Some(s.resolve_path("1").unwrap() as u64));
        assert!(s.map.nodes[s.resolve_path("0").unwrap()].folded && crate::filter::of(&s.map).is_some());
        s.execute("view.rename", json!({"name": "Übersicht", "newName": "Oben"})).unwrap();
        s.execute("view.remove", json!({"name": "oben"})).unwrap();
        assert!(of(&s.map).is_empty() && s.execute("view.remove", json!({"name": "oben"})).is_err());
    }
}
