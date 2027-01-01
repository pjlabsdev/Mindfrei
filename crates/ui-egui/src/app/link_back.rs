//! Zurück nach einem Link: Vor jedem Sprung merkt sich Mindfrei die Stelle, „Zurück“ (Alt+Links wie in
//! Word) stellt Seite, Ausschnitt und Punkt wieder her.

use super::*;

/// Befehl und so viele Sprünge zurück
pub(super) const ID: &str = "view.back";
const KEPT: usize = 50;
pub(super) const NOWHERE: &str = "Hier ist noch kein Link gefolgt worden";

/// So steht der Link `l` da: die Adresse, oder der Name des Punkts, zu dem er führt, auf einer anderen
/// Seite mit deren Namen.
pub(super) fn shown(map: &Map, l: &str) -> String {
    let Some(uid) = l.trim().strip_prefix('#') else { return l.to_string() };
    let name = map.topic_by_uid(uid).and_then(|(page, t)| {
        let name = map.page(page)?.nodes[t].text.lines().next().unwrap_or("").to_string();
        Some(if page == map.page_index { name } else { format!("{name} ({})", map.page_titles().get(page)?) })
    });
    format!("→ {}", name.unwrap_or_else(|| crate::i18n::tr("(fehlt)").into()))
}

/// Stelle vor einem Sprung.
struct Place {
    document: u32,
    page: usize,
    sel: NodeId,
    zoom: f32,
    pan: Vec2,
    view: View,
    root: Option<NodeId>,
}

#[derive(Default)]
pub(super) struct Places(Vec<Place>);

impl Mindfrei {
    /// Merkt sich die Stelle, bevor ein Link woanders hinführt.
    pub(super) fn leave_for_link(&mut self) {
        let p = Place { document: self.document, page: self.s.map.page_index, sel: self.s.sel, zoom: self.zoom, pan: self.pan, view: self.view, root: self.view_root };
        if self.places.0.len() >= KEPT {
            self.places.0.remove(0);
        }
        self.places.0.push(p);
    }

    /// Nach dem Blättern gelten die gemerkten Stellen weiter, die Mindmap ist dieselbe.
    pub(super) fn same_document(&mut self, before: u32) {
        for p in self.places.0.iter_mut().filter(|p| p.document == before) {
            p.document = self.document;
        }
    }

    pub(super) fn can_go_back(&self) -> bool {
        self.places.0.iter().any(|p| p.document == self.document)
    }

    pub(super) fn go_back(&mut self) {
        while let Some(p) = self.places.0.pop() {
            // Stellen aus einer inzwischen geschlossenen Mindmap gelten nicht mehr
            if p.document != self.document {
                continue;
            }
            if p.page < self.s.map.page_count() && !self.turn_to(p.page) {
                self.places.0.push(p);
                return;
            }
            if p.page != self.s.map.page_index {
                continue;
            }
            self.commit_edit();
            let alive = |i: NodeId| self.s.map.nodes.get(i).is_some_and(|n| n.alive);
            if !alive(p.sel) {
                continue;
            }
            self.view = p.view;
            self.view_root = p.root.filter(|&r| alive(r));
            self.multi.clear();
            self.sel_arrow = None;
            self.deselected = None;
            self.reveal(p.sel);
            self.s.sel = p.sel;
            self.glide.want();
            (self.zoom, self.pan) = (p.zoom, p.pan);
            (self.fit_next, self.center_on) = (false, None);
            return;
        }
        self.refuse(gates::name_of(ID), NOWHERE);
    }

    /// Springt zum Punkt mit dieser Kennung, auch auf einer anderen Seite; `false`, wenn es ihn nicht gibt.
    pub(super) fn jump_to_uid(&mut self, uid: &str) -> bool {
        let find = |m: &Map| m.nodes.iter().position(|n| n.alive && n.uid == uid);
        let here = self.s.map.page_index;
        let other = |i: usize| if i < here { i } else { i + 1 };
        let page = if find(&self.s.map).is_some() { here } else if let Some(i) = self.s.map.pages.iter().position(|p| find(&p.map).is_some()) { other(i) } else { return false };
        self.commit_edit();
        self.leave_for_link();
        if !self.turn_to(page) {
            self.places.0.pop();
            return true;
        }
        let Some(t) = find(&self.s.map) else { return false };
        self.go_to(t);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wo ein Link im Wortlaut steht, steht der Name des Ziels statt seiner Kennung.
    #[test]
    fn a_link_shows_the_name_of_its_goal() {
        let mut m = Map::new("Mitte");
        let to = m.add_child(0, "Ziel\nzweite Zeile");
        let here = m.ensure_uid(to);
        let mut other = Map::new("Zwei");
        let far = other.add_child(0, "Fern");
        let far = other.ensure_uid(far);
        m.pages.push(mindfrei_core::model::Page { title: "Zweite".into(), map: other });
        assert_eq!(shown(&m, &format!("#{here}")), "→ Ziel");
        assert_eq!(shown(&m, &format!("#{far}")), "→ Fern (Zweite)");
        assert_eq!(shown(&m, "#fort"), "→ (fehlt)");
        assert_eq!(shown(&m, "https://example.org/#a"), "https://example.org/#a");
    }

    /// „Link zu Punkt“ wartet, während man die Seite wechselt, und kehrt danach zum Punkt mit dem Link zurück.
    #[test]
    fn a_link_may_lead_to_another_page() {
        let mut p = surfaces::start(|_| {});
        let from = 3;
        p.app.run_page("page.add", json!({"title": "Zweite"}));
        let to = p.app.s.map.add_child(0, "Fern");
        p.app.run_page("page.switch", json!({"index": 0}));
        p.app.go_to(from);
        p.app.run("node.linkPick");
        p.app.run_page("page.switch", json!({"index": 1}));
        p.frame(vec![]);
        assert_eq!(p.app.link_pick, Some((0, from)));
        let steps = p.app.s.undo.len();
        assert!(p.app.pick_click(to));
        assert_eq!((p.app.s.map.page_index, p.app.s.sel, p.app.link_pick), (0, from, None));
        let l = p.app.s.map.nodes[from].link.clone().unwrap();
        assert_eq!(shown(&p.app.s.map, &l), "→ Fern (Zweite)");
        assert_eq!(p.app.s.undo.len(), steps + 1);
        // andere Änderungen an den Seiten beenden die Wahl
        p.app.run("node.linkPick");
        p.app.run_page("page.add", json!({"title": "Dritte"}));
        assert_eq!(p.app.link_pick, None);
    }

    /// Wer nach einem Link blättert, kommt trotzdem zurück.
    #[test]
    fn back_survives_turning_pages() {
        let mut p = surfaces::start(|_| {});
        p.app.run_page("page.add", json!({"title": "Zweite"}));
        p.app.run_page("page.switch", json!({"index": 0}));
        p.app.go_to(3);
        p.app.leave_for_link();
        p.app.run_page("page.switch", json!({"index": 1}));
        p.app.go_back();
        assert_eq!((p.app.s.map.page_index, p.app.s.sel), (0, 3));
    }

    /// Eine begonnene Beziehung endet beim Blättern nicht stumm.
    #[test]
    fn a_relation_says_why_it_ends() {
        let mut p = surfaces::start(|_| {});
        p.app.run_page("page.add", json!({"title": "Zweite"}));
        p.app.run_page("page.switch", json!({"index": 0}));
        p.app.go_to(3);
        p.app.run("arrow.start");
        assert!(p.app.link_from.is_some());
        p.app.notice = None;
        p.app.run_page("page.switch", json!({"index": 1}));
        assert!(p.app.link_from.is_none());
        assert!(p.app.notice.as_ref().is_some_and(|n| n.why.contains("derselben Seite")));
    }

    /// Pinsel und kopiertes Format reichen wie in Word über die Seite hinaus.
    #[test]
    fn a_format_reaches_other_pages() {
        let mut p = surfaces::start(|_| {});
        let from = 3;
        p.app.exec("node.set", json!({"id": from, "background": "#ffcc00"}));
        p.app.exec("node.font", json!({"id": from, "italic": true}));
        p.app.go_to(from);
        p.app.run("format.copy");
        p.app.run("format.painterMulti");
        p.app.run_page("page.add", json!({"title": "Zweite"}));
        assert!(p.app.format_clip.is_none() && p.app.painter_from.is_none(), "eine neue Seite verschiebt die Nummern");
        let to = [p.app.s.map.add_child(0, "Eins"), p.app.s.map.add_child(0, "Zwei"), p.app.s.map.add_child(0, "Drei")];
        p.app.run_page("page.switch", json!({"index": 0}));
        p.app.go_to(from);
        p.app.run("format.copy");
        p.app.run("format.painterMulti");
        p.app.run_page("page.switch", json!({"index": 1}));
        p.frame(vec![]);
        assert!(p.app.pick_click(to[0]) && p.app.pick_click(to[1]));
        p.app.run("format.painterMulti");
        assert!(p.app.painter_from.is_none(), "ein zweiter Klick legt den Pinsel wie in Word weg");
        p.app.go_to(to[2]);
        p.app.run("format.paste");
        for id in to {
            let n = &p.app.s.map.nodes[id];
            assert_eq!((n.background.as_deref(), n.italic), (Some("#ffcc00"), true), "{}", n.text);
        }
        // zurück auf der ersten Seite gilt derselbe Punkt wieder als Quelle
        p.app.run_page("page.switch", json!({"index": 0}));
        assert_eq!(p.app.format_clip.map(|f| (f.page, f.id)), Some((0, from)));
    }

    #[test]
    fn back_leads_to_where_the_link_was() {
        let mut p = surfaces::start(|_| {});
        let (from, to) = (3, 1);
        p.app.exec("node.link", json!({"id": from, "topic": to}));
        let uid = p.app.s.map.nodes[to].uid.clone();
        p.app.s.map.nodes[from].link = Some(format!("#{uid}"));
        p.app.s.sel = from;
        assert!(!p.app.gate(ID).open());
        p.frames(vec![], 3);
        let ctx = egui::Context::default();
        p.app.follow_link(&ctx, from);
        assert_eq!(p.app.s.sel, to);
        p.app.run(ID);
        assert_eq!(p.app.s.sel, from);
        assert!(!p.app.gate(ID).open());
        // auch über Seiten hinweg
        p.app.exec("page.add", json!({"title": "Zwei"}));
        assert!(p.app.jump_to_uid(&uid) && p.app.s.map.page_index == 0 && p.app.s.sel == to);
        p.app.run(ID);
        assert_eq!(p.app.s.map.page_index, 1);
    }
}
