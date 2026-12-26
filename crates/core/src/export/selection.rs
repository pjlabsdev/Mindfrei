//! Was exportiert oder gedruckt wird: Ansicht, Seiten, Äste, Ebenen, Bestandteile und Zeitraum.
//!
//! [`Selection::apply`] macht daraus eine Map, die nur noch das Gewählte enthält. So gilt die Auswahl
//! für jedes Format gleich, ob gezeichnet oder als Text.

use super::{GanttLook, Part, Scope, SheetPick, View, PER_SHEET};
use crate::engine::{Result, Session};
use crate::model::{Map, NodeId, Page, COMMENT, P_ATTACH, P_MILESTONE, P_REMIND, TAGS, TASK_END, TASK_KEYS, TASK_START};
use crate::track::{Markup, Verdict};
use serde_json::Value as Json;

/// Zusätze der Zeitachse im Gantt-Diagramm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Timeline {
    pub today: bool,
    pub year: bool,
    pub weeks: bool,
}

impl Default for Timeline {
    fn default() -> Self {
        Timeline { today: true, year: true, weeks: true }
    }
}

/// Auswahl für Export und Druck. Der Standard ist die ganze aktuelle Seite als Mindmap.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Selection {
    pub view: View,
    /// bei [`View::All`]: nur diese Ansichten (leer = alle)
    pub views: Vec<View>,
    pub scope: Scope,
    /// nur diese Seiten (0-basiert, in Dateireihenfolge); geht vor `scope`
    pub pages: Option<Vec<usize>>,
    /// nur diese Äste der aktuellen Seite (leer = alles); ein einzelner wird zum zentralen Thema
    pub branches: Vec<NodeId>,
    /// so viele Ebenen unter dem zentralen Thema
    pub levels: Option<usize>,
    /// eingeklappte Äste aufklappen
    pub unfold: bool,
    pub omit: Vec<Part>,
    /// Zeitraum des Gantt-Diagramms (JJJJ-MM-TT)
    pub from: Option<String>,
    pub to: Option<String>,
    pub timeline: Timeline,
    /// Zeitskala, Sammelbalken und Hervorhebungen des Gantt-Diagramms
    pub gantt: GanttLook,
    /// alle Seiten der Map mit der Seiteneinrichtung der aktuellen
    pub same_setup: bool,
    /// Bilder als ganzes Blatt mit Rand, Rahmen und Schriftkopf (PDF immer)
    pub on_sheet: bool,
    /// nur diese Blätter des Ergebnisses
    pub sheets: SheetPick,
    /// so viele Seiten verkleinert auf ein Blatt (0 und 1 = eine)
    pub per_sheet: u8,
    /// Offene Änderungen der Nachverfolgung: `All` zeichnet die Mindmap mit Markierungen, `Original`
    /// nimmt den Stand davor; sonst gilt das Ergebnis, als wäre alles angenommen
    pub markup: Option<Markup>,
    /// Papier von Bildern und PDF hell oder dunkel; `None` = wie die Arbeitsfläche
    pub dark: Option<bool>,
}

impl From<Scope> for Selection {
    fn from(scope: Scope) -> Self {
        Selection { scope, ..Default::default() }
    }
}

/// Parameter von `file.export`, die eine [`Selection`] beschreiben (auch für das MCP-Werkzeug).
pub const SELECTION_KEYS: [&str; 16] = ["view", "pages", "branches", "levels", "unfold", "omit", "from", "to", "timeline", "gantt", "sameSetup", "onSheet", "sheets", "perSheet", "paper", "markup"];

impl Selection {
    /// Liest die Auswahl aus Befehlsparametern; `all` = Vorgabe für die Seiten.
    pub fn from_params(s: &Session, p: &Json, all: Scope) -> Result<Selection> {
        let mut sel = Selection::from(all);
        let text = |k: &str| match p.get(k) {
            None | Some(Json::Null) => Ok(None),
            Some(Json::String(t)) => Ok(Some(t.as_str())),
            Some(_) => Err(format!("`{k}`: Text erwartet")),
        };
        let list = |k: &str| match p.get(k) {
            None | Some(Json::Null) => Ok(None),
            Some(Json::Array(a)) => a.iter().map(|v| v.as_str().map(String::from).ok_or_else(|| format!("`{k}`: Liste von Texten erwartet"))).collect::<Result<Vec<_>>>().map(Some),
            Some(_) => Err(format!("`{k}` muss eine Liste sein")),
        };
        let view = |v: &str| View::parse(v).ok_or_else(|| format!("unbekannte Ansicht „{v}“ ({})", View::ALL.map(|v| v.1).join(", ")));
        if matches!(p.get("view"), Some(Json::Array(_))) {
            let names = list("view")?.unwrap_or_default();
            if names.is_empty() {
                return Err("`view` ist leer".into());
            }
            for v in names {
                sel.views.push(view(&v)?);
            }
            sel.view = View::All;
            if sel.views.contains(&View::All) {
                sel.views.clear();
            }
        } else if let Some(v) = text("view")? {
            sel.view = view(v)?;
        }
        // „Alles“ heißt auch: alle Seiten und nichts eingeklappt, solange nichts anderes verlangt ist
        if sel.view == View::All && sel.views.is_empty() {
            sel.unfold = true;
            if p.get("branches").is_none_or(Json::is_null) {
                sel.scope = Scope::All;
            }
        }
        match p.get("pages") {
            None | Some(Json::Null) => {}
            Some(Json::String(v)) => sel.scope = Scope::parse(v).ok_or_else(|| format!("unbekannte Seitenauswahl „{v}“ (current, all oder eine Liste wie [1, 3])"))?,
            Some(Json::Array(a)) => {
                let n = s.map.page_count();
                let mut v = Vec::new();
                for x in a {
                    let i = x.as_u64().filter(|&i| i >= 1 && i <= n as u64).ok_or_else(|| format!("Seite {x} gibt es nicht (1–{n})"))? as usize - 1;
                    if !v.contains(&i) {
                        v.push(i);
                    }
                }
                if v.is_empty() {
                    return Err("`pages` ist leer".into());
                }
                v.sort_unstable();
                sel.pages = Some(v);
            }
            Some(_) => return Err("`pages`: current, all oder eine Liste wie [1, 3]".into()),
        }
        match p.get("branches") {
            None | Some(Json::Null) => {}
            Some(Json::Array(a)) if !a.is_empty() => {
                for v in a {
                    sel.branches.push(s.node_ref(Some(v)).map_err(|e| format!("branches: {e}"))?);
                }
                if sel.pages.is_some() || sel.scope == Scope::All {
                    return Err("`branches` gilt nur für die aktuelle Seite, nicht zusammen mit anderen `pages`".into());
                }
            }
            Some(_) => return Err("`branches` muss eine nicht leere Liste von Punkten sein".into()),
        }
        if let Some(v) = p.get("levels").filter(|v| !v.is_null()) {
            sel.levels = Some(v.as_u64().filter(|&n| n >= 1).ok_or("`levels`: ganze Zahl ab 1")? as usize);
        }
        if let Some(v) = p.get("unfold").filter(|v| !v.is_null()) {
            sel.unfold = v.as_bool().ok_or("`unfold`: true/false erwartet")?;
        }
        sel.dark = match text("paper")? {
            None => None,
            Some("light") => Some(false),
            Some("dark") => Some(true),
            Some(v) => return Err(format!("unbekanntes Papier „{v}“ (light, dark)")),
        };
        sel.markup = text("markup")?.map(|v| Markup::parse(v).ok_or_else(|| format!("unbekanntes Markup „{v}“ (all, simple, none, original)"))).transpose()?;
        for t in list("omit")?.unwrap_or_default() {
            let part = Part::parse(&t).ok_or_else(|| format!("unbekannter Bestandteil „{t}“ ({})", Part::ALL.map(|p| p.1).join(", ")))?;
            if !sel.omit.contains(&part) {
                sel.omit.push(part);
            }
        }
        let (from, to) = (text("from")?.unwrap_or_default(), text("to")?.unwrap_or_default());
        (sel.from, sel.to) = crate::model::complete_range(from, to, crate::model::today_day()).map_err(|v| format!("`from`/`to`: „{v}“ ist kein Datum (z. B. 2026-12-30 oder 30.12)"))?;
        if let (Some(a), Some(b)) = (&sel.from, &sel.to) {
            if a > b {
                return Err("`from` liegt nach `to`".into());
            }
        }
        if let Some(v) = list("timeline")? {
            sel.timeline = Timeline { today: false, year: false, weeks: false };
            for t in v {
                match t.as_str() {
                    "today" => sel.timeline.today = true,
                    "year" => sel.timeline.year = true,
                    "weeks" => sel.timeline.weeks = true,
                    _ => return Err(format!("unbekannter Zusatz „{t}“ (today, year, weeks)")),
                }
            }
        }
        sel.gantt = GanttLook::from_json(p.get("gantt"))?;
        for (key, slot) in [("sameSetup", &mut sel.same_setup), ("onSheet", &mut sel.on_sheet)] {
            if let Some(v) = p.get(key).filter(|v| !v.is_null()) {
                *slot = v.as_bool().ok_or_else(|| format!("`{key}`: true/false erwartet"))?;
            }
        }
        if let Some(t) = text("sheets")? {
            sel.sheets = SheetPick::parse(t).ok_or_else(|| format!("`sheets`: „{t}“ nicht lesbar (all, odd, even oder z. B. 1-3, 5)"))?;
        }
        if let Some(v) = p.get("perSheet").filter(|v| !v.is_null()) {
            sel.per_sheet = v.as_u64().and_then(|n| PER_SHEET.into_iter().find(|&x| u64::from(x) == n)).ok_or("`perSheet`: 1, 2, 4, 6, 8, 9 oder 16")?;
        }
        Ok(sel)
    }

    /// Die Ansichten dieser Auswahl als einzelne Auswahlen, in fester Reihenfolge.
    pub fn singles(&self) -> Vec<Selection> {
        if self.view != View::All {
            return vec![self.clone()];
        }
        View::SINGLE.into_iter().filter(|v| self.views.is_empty() || self.views.contains(v)).map(|view| Selection { view, views: Vec::new(), ..self.clone() }).collect()
    }

    /// Auswahl für das Bild je Seite in PowerPoint: Ansichten mit mehreren Bildern je Seite zeigen
    /// dort die Mindmap.
    pub fn one_per_page(&self) -> Selection {
        let mut s = self.clone();
        if matches!(s.view, View::All | View::Slides | View::Details) {
            (s.view, s.views) = (View::Map, Vec::new());
        }
        // dort steht das Bild auf der Folie, nicht auf einem Blatt
        (s.on_sheet, s.sheets, s.per_sheet) = (false, SheetPick::All, 0);
        s
    }

    /// Bleibt die Map, wie sie ist (nur Ansicht und `scope` gelten)?
    pub fn keeps_map(&self, map: &Map) -> bool {
        !self.settles(map) && self.keeps_all()
    }

    fn keeps_all(&self) -> bool {
        !self.same_setup && self.pages.is_none() && self.branches.is_empty() && self.levels.is_none() && !self.unfold && self.omit.is_empty()
    }

    /// Sind vorher Änderungen zu entscheiden? Markierungen zeigt nur die gezeichnete Mindmap.
    fn settles(&self, map: &Map) -> bool {
        (!matches!(self.markup, Some(Markup::All | Markup::Simple)) || self.view != View::Map) && map.any_changes()
    }

    /// Auswahl für ein nicht gezeichnetes Format: Die .mm-Datei behält offene Änderungen, alle
    /// anderen haben keinen Platz dafür und bekommen das Ergebnis.
    pub fn for_document(&self, format: &str) -> Selection {
        let mut s = self.clone();
        match (format, s.markup) {
            ("mm", None) => s.markup = Some(Markup::All),
            ("mm", _) => {}
            (_, Some(Markup::All | Markup::Simple)) => s.markup = None,
            _ => {}
        }
        s
    }

    /// Map mit nur dem Gewählten und die Seiten, die davon exportiert werden.
    /// `tasks_only`: beim Gantt-Diagramm nur Aufgaben (mit den Punkten darüber) behalten.
    pub fn apply(&self, map: &Map, tasks_only: bool) -> Result<(Map, Scope)> {
        let settled = self.settles(map).then(|| map.settled(if self.markup == Some(Markup::Original) { Verdict::Reject } else { Verdict::Accept }));
        let map = settled.as_ref().unwrap_or(map);
        let (mut out, scope) = match &self.pages {
            Some(list) => (only_pages(map, list)?, Scope::All),
            None => (map.clone(), self.scope),
        };
        if self.same_setup {
            let setup = map.style.page.as_deref().map(without_pin);
            // die aktuelle Seite behält die Lage ihres fixierten Blatts
            if out.style.page != map.style.page {
                out.style.page.clone_from(&setup);
            }
            for p in out.pages.iter_mut().filter(|p| p.map.style.page != map.style.page) {
                p.map.style.page.clone_from(&setup);
            }
        }
        if let Some(b) = only_branches(&out, &self.branches) {
            out = b;
        }
        let tasks_only = tasks_only && self.view == View::Gantt;
        if !self.keeps_all() || tasks_only {
            self.trim(&mut out, tasks_only);
            for p in &mut out.pages {
                self.trim(&mut p.map, tasks_only);
            }
        }
        // Seiten ohne Aufgaben zeichnet das Gantt-Diagramm nicht; ohne sie passen Bild und Text zusammen
        if tasks_only && scope == Scope::All {
            let pages = super::pages(&out, Scope::All);
            let used: Vec<usize> = (0..pages.len()).filter(|&i| pages[i].1.preorder().into_iter().any(|id| self.in_range(pages[i].1, id))).collect();
            if !used.is_empty() && used.len() < pages.len() {
                out = only_pages(&out, &used)?;
            }
        }
        Ok((out, scope))
    }

    /// Ebenen, Bestandteile und eingeklappte Äste einer Seite.
    fn trim(&self, map: &mut Map, tasks_only: bool) {
        let before = map.count();
        if let Some(n) = self.levels {
            for id in map.preorder() {
                if map.nodes[id].alive && map.depth(id) == n + 1 {
                    map.remove(id);
                }
            }
        }
        if tasks_only {
            let mut keep = vec![false; map.nodes.len()];
            for id in map.preorder() {
                if self.in_range(map, id) {
                    let mut at = Some(id);
                    while let Some(n) = at.filter(|&n| !keep[n]) {
                        keep[n] = true;
                        at = map.nodes[n].parent;
                    }
                }
            }
            for id in map.preorder() {
                if id != map.root && !keep[id] && map.nodes[id].alive {
                    map.remove(id);
                }
            }
        }
        let has = |p: Part| self.omit.contains(&p);
        for n in map.nodes.iter_mut().filter(|n| n.alive) {
            if self.unfold {
                n.folded = false;
            }
            if has(Part::Notes) {
                n.note.clear();
            }
            if has(Part::Comments) {
                n.attributes.retain(|(k, _)| k != COMMENT);
            }
            // ein Gantt-Diagramm ohne Aufgaben wäre leer
            if has(Part::Tasks) && self.view != View::Gantt {
                for k in TASK_KEYS {
                    n.set_attr(k, None);
                }
                n.set_prop(P_MILESTONE, None);
                n.set_prop(P_REMIND, None);
            }
            if has(Part::Tags) {
                n.set_attr(TAGS, None);
            }
            if has(Part::Links) {
                n.link = None;
            }
            if has(Part::Attachments) {
                n.set_prop(P_ATTACH, None);
            }
            if has(Part::Icons) {
                n.icons.clear();
            }
            if has(Part::Images) {
                n.image = None;
            }
            if has(Part::Callouts) {
                n.callout = None;
            }
        }
        if has(Part::Relations) {
            map.arrows.clear();
        }
        if map.count() != before {
            free_sheet(map);
        }
    }

    /// Aufgabe mit Datum, die (teilweise) im Zeitraum liegt?
    pub fn in_range(&self, map: &Map, id: NodeId) -> bool {
        let date = |k: &str| map.nodes[id].attr(k).and_then(crate::model::normalize_date);
        let (s, e) = (date(TASK_START), date(TASK_END));
        let (Some(s), Some(e)) = (s.clone().or(e.clone()), e.or(s)) else { return false };
        self.from.as_ref().is_none_or(|f| *f <= e) && self.to.as_ref().is_none_or(|t| s <= *t)
    }
}

/// Ein fixiertes Blatt gilt für die ganze Map; nach dem Kürzen wird es neu mittig gelegt.
fn free_sheet(map: &mut Map) {
    if let Some(p) = &mut map.style.page {
        *p = without_pin(p);
    }
}

/// Seiteneinrichtung ohne die festgehaltene Lage der Blätter.
fn without_pin(page: &str) -> String {
    let mut ps = crate::page::PageSetup::decode(page);
    if ps.pin.take().is_some() { ps.encode() } else { page.to_string() }
}

/// Datei nur mit den Seiten `list` (0-basiert); die erste davon ist die aktuelle.
fn only_pages(map: &Map, list: &[usize]) -> Result<Map> {
    let all = super::pages(map, Scope::All);
    let mut picked = Vec::new();
    for &i in list {
        let (title, m) = all.get(i).ok_or_else(|| format!("Seite {} gibt es nicht", i + 1))?;
        let mut m = (*m).clone();
        m.pages.clear();
        m.page_index = 0;
        m.page_title.clear();
        picked.push(Page { title: title.clone(), map: m });
    }
    if picked.is_empty() {
        return Err("keine Seite gewählt".into());
    }
    let first = picked.remove(0);
    let mut out = first.map;
    out.page_title = first.title;
    out.pages = picked;
    Ok(out)
}

/// Nur die gewählten Äste: ein einzelner als eigene Map, mehrere unter ihren Oberpunkten.
/// `None`, wenn alles bleibt.
fn only_branches(map: &Map, ids: &[NodeId]) -> Option<Map> {
    let ids: Vec<NodeId> = ids.iter().copied().filter(|&i| i < map.nodes.len() && map.nodes[i].alive).collect();
    if ids.is_empty() || ids.contains(&map.root) {
        return None;
    }
    let mut out;
    if let [one] = ids[..] {
        out = crate::engine::subtree(map, one);
        crate::props::carry(map, &mut out);
        out.style = map.style.clone();
        out.page_title = map.page_title.clone();
        let root = &mut out.nodes[0];
        // Lage und Einklappen des Asts gelten für das zentrale Thema nicht
        root.folded = false;
        root.free = None;
        root.offset = None;
        root.bend = None;
    } else {
        out = map.clone();
        out.pages.clear();
        out.page_title = map.title_of_page();
        out.page_index = 0;
        let mut keep = vec![false; map.nodes.len()];
        for &id in &ids {
            let mut stack = vec![id];
            while let Some(n) = stack.pop() {
                if !std::mem::replace(&mut keep[n], true) {
                    stack.extend(map.nodes[n].children.iter().copied());
                }
            }
            let mut at = map.nodes[id].parent;
            while let Some(n) = at {
                keep[n] = true;
                // Gewähltes unter einem eingeklappten Punkt soll zu sehen sein
                out.nodes[n].folded = false;
                at = map.nodes[n].parent;
            }
        }
        for id in map.preorder() {
            if !keep[id] && out.nodes[id].alive {
                out.remove(id);
            }
        }
    }
    free_sheet(&mut out);
    Some(out)
}

#[cfg(test)]
mod tests;
