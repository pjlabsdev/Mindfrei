//! Zurück nach einem Link: Vor jedem Sprung merkt sich Mindfrei die Stelle, „Zurück“ (Alt+Links wie in
//! Word) stellt Seite, Ausschnitt und Punkt wieder her.

use super::*;

/// Befehl und so viele Sprünge zurück
pub(super) const ID: &str = "view.back";
const KEPT: usize = 50;
pub(super) const NOWHERE: &str = "Hier ist noch kein Link gefolgt worden";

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

    pub(super) fn can_go_back(&self) -> bool {
        self.places.0.iter().any(|p| p.document == self.document)
    }

    pub(super) fn go_back(&mut self) {
        while let Some(p) = self.places.0.pop() {
            // Stellen aus einer inzwischen geschlossenen Mindmap gelten nicht mehr
            if p.document != self.document {
                continue;
            }
            self.commit_edit();
            if p.page != self.s.map.page_index && self.exec("page.switch", json!({"index": p.page})).is_none() {
                continue;
            }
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
        if page != here {
            self.exec("page.switch", json!({"index": page}));
        }
        let Some(t) = find(&self.s.map) else { return false };
        // liegt das Ziel außerhalb des Fokus, den Fokus beenden – sonst bliebe es unsichtbar
        if self.view_root.is_some_and(|r| r != t && !self.s.map.is_ancestor(r, t)) {
            self.view_root = None;
        }
        self.multi.clear();
        self.sel_arrow = None;
        self.deselected = None;
        self.reveal(t);
        self.s.sel = t;
        self.center_on = Some(t);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
