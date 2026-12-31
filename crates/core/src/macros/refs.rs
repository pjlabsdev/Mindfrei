//! Verweise in den Parametern: Beim Aufzeichnen steht statt einer Nummer der Weg dorthin, beim
//! Abspielen wieder die Nummer an der neuen Stelle.

use super::*;

pub(super) type Params = serde_json::Map<String, Json>;

/// Parameter, die andere Themen nennen (außer `id` und `ids`).
fn topic_params(cmd: &str) -> &'static [&'static str] {
    match cmd {
        "arrow.add" | "arrow.set" | "task.link" | "task.unlink" => &["from", "to"],
        "format.copyFrom" => &["from"],
        "node.reparent" => &["parent"],
        "node.linkTo" | "node.linkBoth" => &["target"],
        "node.copyInto" => &["to"],
        "slide.set" => &["node"],
        _ => &[],
    }
}

/// Parameter, der eine Spalte nennt: Ihr Name gilt in jeder Map, ihre Stelle nicht.
fn column_param(cmd: &str) -> Option<&'static str> {
    match cmd {
        "kanban.move" | "kanban.sort" => Some("column"),
        "brainstorm.idea" => Some("group"),
        _ => None,
    }
}

/// Befehle, deren anderes Thema auf der Seite `page` liegen darf.
pub(super) fn reaches_pages(cmd: &str) -> bool {
    matches!(cmd, "format.copyFrom" | "node.linkTo")
}

/// Nennt der Schritt außer seinem Ziel noch ein Thema oder eine Beziehung?
pub(super) fn names_topic(step: &Step) -> bool {
    let Some(o) = step.params.as_object() else { return false };
    let names = topic_params(&step.cmd).iter().copied().chain(column_param(&step.cmd)).any(|k| o.get(k).is_some_and(|v| !v.is_null()));
    names || names_arrows(&step.cmd, o)
}

/// Der Schritt von Seite `page` für eine andere Seite: Was dort ein Thema nennt, meint weiter das alte.
/// `None`, wenn der Befehl keine andere Seite kennt.
pub(super) fn for_other_page(step: &Step, page: usize) -> Option<Step> {
    let names = names_topic(step);
    let mut step = step.clone();
    if let Some(o) = step.params.as_object_mut() {
        if names {
            if !reaches_pages(&step.cmd) {
                return None;
            }
            if o.get("page").is_none_or(Json::is_null) {
                o.insert("page".into(), json!(page));
            }
        }
    }
    Some(step)
}

/// Nennen `index` und `indices` Beziehungen der Map?
fn names_arrows(cmd: &str, o: &Params) -> bool {
    cmd.starts_with("arrow.") || cmd == "text.format" && o.get("part").and_then(Json::as_str) == Some("arrow")
}

/// Eine Beziehung, genannt nach ihren beiden Themen: Ihre Nummer ändert sich mit jeder anderen.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArrowWay {
    from: Way,
    to: Way,
    /// von mehreren zwischen denselben Themen die wievielte vor der neuesten
    #[serde(default, skip_serializing_if = "way::is_zero")]
    back: usize,
}

impl ArrowWay {
    fn to(map: &Map, focus: NodeId, index: usize) -> Option<ArrowWay> {
        let a = map.arrows.get(index)?;
        let back = map.arrows[index + 1..].iter().filter(|b| (b.from, b.to) == (a.from, a.to)).count();
        Some(ArrowWay { from: Way::between(map, focus, a.from), to: Way::between(map, focus, a.to), back })
    }

    fn follow(&self, map: &Map, focus: NodeId) -> Option<usize> {
        let ends = (self.from.follow(map, focus)?, self.to.follow(map, focus)?);
        map.arrows.iter().enumerate().rev().filter(|(_, a)| (a.from, a.to) == ends).nth(self.back).map(|(i, _)| i)
    }
}

fn number(v: &Json) -> Option<usize> {
    v.as_u64().and_then(|n| usize::try_from(n).ok())
}

fn list<'a>(o: &'a mut Params, key: &str) -> impl Iterator<Item = &'a mut Json> {
    o.get_mut(key).and_then(Json::as_array_mut).into_iter().flatten()
}

/// Nummern durch Wege ersetzen, von `focus` aus.
pub(super) fn to_ways(map: &Map, cmd: &str, focus: NodeId, o: &mut Params) {
    let topic = |v: &Json| number(v).filter(|&n| map.nodes.get(n).is_some_and(|n| n.alive));
    // Kommandozeile und MCP nennen Themen auch als Pfad („2/0“)
    let named = |v: &Json| topic(v).or_else(|| v.as_str().and_then(|p| crate::engine::node_at(map, p).ok()));
    let way = |v: &mut Json| {
        if let Some(n) = named(v) {
            *v = json!({"at": Way::between(map, focus, n)});
        }
    };
    // auf einer anderen Seite führt kein Weg dorthin: der Pfad ab ihrem zentralen Thema
    let other = reaches_pages(cmd).then(|| o.get("page").and_then(number)).flatten();
    if other == Some(map.page_index) {
        o.remove("page");
    }
    if let Some(m) = other.filter(|&j| j != map.page_index).and_then(|j| map.page(j)) {
        for v in topic_params(cmd).iter().filter_map(|key| o.get_mut(*key).cloned().map(|v| (*key, v))).collect::<Vec<_>>() {
            if let Some(n) = number(&v.1).filter(|&n| m.nodes.get(n).is_some_and(|n| n.alive)) {
                o.insert(v.0.into(), json!(m.path_of(n)));
            }
        }
    } else {
        for key in topic_params(cmd) {
            o.get_mut(*key).into_iter().for_each(way);
        }
    }
    list(o, "ids").for_each(way);
    if let Some(v) = column_param(cmd).and_then(|key| o.get_mut(key)) {
        let name = topic(v).map(|n| map.nodes[n].text.trim()).filter(|t| !t.is_empty());
        if let Some(t) = name {
            *v = json!(t);
        }
    }
    if names_arrows(cmd, o) {
        let way = |v: &mut Json| {
            if let Some(w) = number(v).and_then(|i| ArrowWay::to(map, focus, i)) {
                *v = json!(w);
            }
        };
        o.get_mut("index").into_iter().for_each(way);
        list(o, "indices").for_each(way);
    }
    // die gezeigte Seite meint beim Abspielen die dann gezeigte
    if matches!(cmd, "page.rename" | "page.delete") && o.get("index").and_then(number) == Some(map.page_index) {
        o.remove("index");
    }
}

/// Wege wieder durch Nummern ersetzen; alles andere bleibt, wie es ist.
pub(super) fn to_numbers(map: &Map, cmd: &str, focus: NodeId, o: &mut Params) -> Result<()> {
    let topic = |v: &mut Json| -> Result<()> {
        if let Some(w) = v.get("at") {
            let w: Way = serde_json::from_value(w.clone()).map_err(|e| e.to_string())?;
            *v = json!(w.follow(map, focus).ok_or("ein anderes Thema dafür fehlt")?);
        }
        Ok(())
    };
    for key in topic_params(cmd).iter().chain(&["id"]) {
        o.get_mut(*key).into_iter().try_for_each(topic)?;
    }
    list(o, "ids").try_for_each(topic)?;
    if names_arrows(cmd, o) {
        let arrow = |v: &mut Json| -> Result<()> {
            if v.is_object() {
                let w: ArrowWay = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
                *v = json!(w.follow(map, focus).ok_or("die Beziehung dafür fehlt")?);
            }
            Ok(())
        };
        o.get_mut("index").into_iter().try_for_each(arrow)?;
        list(o, "indices").try_for_each(arrow)?;
    }
    Ok(())
}
