//! Änderungen nachverfolgen wie in Word: Schalter, Ansichten (Markup), Weiterblättern, Annehmen
//! und Ablehnen. Aufgezeichnet wird im Kern (`mindfrei_core::track`), die Markierungen am Punkt
//! zeichnet `draw/changes.rs`.

use super::*;
use crate::i18n::{tr, trf};
use mindfrei_core::rules;
use mindfrei_core::track::{field_label, Entry, Kind, Verdict};
use std::cell::RefCell;

/// Abgeleitete Map einer Ansicht und woraus sie entstand.
pub(super) struct Shown {
    markup: Markup,
    day: i64,
    base: Map,
    out: Option<Rc<Map>>,
}

pub(super) type Memo = RefCell<Option<Shown>>;

/// Eine Änderung in einem Wort.
pub(super) fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Insert => "Eingefügt",
        Kind::Delete => "Gelöscht",
        Kind::Move => "Verschoben",
        Kind::Text => "Text geändert",
        Kind::Content => "Inhalt geändert",
        Kind::Format => "Formatiert",
    }
}

fn command(v: Verdict) -> (&'static str, &'static str) {
    match v {
        Verdict::Accept => ("track.accept", "track.acceptAll"),
        Verdict::Reject => ("track.reject", "track.rejectAll"),
    }
}

impl Mindfrei {
    /// Einmal je Bild: aufzeichnen, was die Oberfläche an den Befehlen vorbei geändert hat.
    pub(in crate::app) fn track_tick(&mut self) {
        let name = self.comment_author();
        if self.s.author != name {
            self.s.author = name;
        }
        let before = self.s.map.tracking() && self.review.markup == Markup::Original;
        self.s.track();
        // im Original wäre nicht zu sehen, was man gerade tut
        if before {
            let map = &self.s.map;
            if self.review.marks_seen.as_ref().is_some_and(|was| *was != map.nodes && map.recorded_since(was)) {
                self.review.markup = Markup::All;
            }
            self.review.marks_seen = Some(map.nodes.clone());
        } else {
            self.review.marks_seen = None;
        }
    }

    /// Die Map, wie sie die Ansicht `m` zeigt, samt Regeln, Summen und Verweisen auf Quellen;
    /// `None`, wenn das die Map selbst ist.
    pub(in crate::app) fn map_in(&self, m: Markup) -> Option<Rc<Map>> {
        let map = &self.s.map;
        let (marked, dressed) = (m != Markup::All && map.has_changes(), rules::may_dress(map));
        if !marked && !dressed {
            self.review.shown.take();
            return None;
        }
        // was überfällig ist, hängt am Tag
        let day = crate::model::today_day();
        let mut memo = self.review.shown.borrow_mut();
        let fresh = memo.as_ref().is_some_and(|s| s.markup == m && s.day == day && s.base.root == map.root && s.base.nodes == map.nodes && s.base.arrows == map.arrows && s.base.style == map.style && s.base.page_index == map.page_index && rules::same_sources(&s.base, map));
        if !fresh {
            // die Nummern der Quellen zählen über alle Seiten
            let base = if marked { map.in_markup(m).map(|b| Map { pages: map.pages.clone(), ..b }) } else { None };
            let out = rules::dressed(base.as_ref().unwrap_or(map), day).or(base).map(|out| Rc::new(Map { pages: Vec::new(), ..out }));
            *memo = Some(Shown { markup: m, day, base: map.clone(), out });
        }
        memo.as_ref().and_then(|s| s.out.clone())
    }

    /// Die Map der eingestellten Ansicht, für Mindmap und Gliederung.
    pub(in crate::app) fn seen_map(&self) -> Option<Rc<Map>> {
        self.map_in(self.review.markup)
    }

    /// Gantt, Tafeln und Folien zeigen immer das Ergebnis: ohne das als gelöscht Markierte.
    pub(in crate::app) fn result_map(&self) -> Option<Rc<Map>> {
        self.map_in(Markup::None)
    }

    /// Führt `draw` mit der Map aus, als wäre alles angenommen. Nur für Zeichnen, das nichts ändert.
    pub(in crate::app) fn with_result<T>(&mut self, draw: impl FnOnce(&mut Self) -> T) -> T {
        let Some(result) = self.result_map() else { return draw(self) };
        let pages = std::mem::take(&mut self.s.map.pages);
        let own = std::mem::replace(&mut self.s.map, Map { pages, ..(*result).clone() });
        let markup = std::mem::replace(&mut self.review.markup, Markup::None);
        let out = draw(self);
        self.review.markup = markup;
        let pages = std::mem::take(&mut self.s.map.pages);
        self.s.map = Map { pages, ..own };
        out
    }

    /// Ansicht wechseln. Was sie nicht zeigt, bleibt auch nicht ausgewählt.
    pub(super) fn set_markup(&mut self, m: Markup) {
        self.commit_edit();
        self.review.markup = m;
        let Some(seen) = self.seen_map() else { return };
        let shown: std::collections::HashSet<NodeId> = seen.preorder().into_iter().collect();
        self.multi.retain(|i| shown.contains(i));
        while !shown.contains(&self.s.sel) {
            let Some(p) = self.s.map.nodes[self.s.sel].parent else { break };
            self.s.sel = p;
        }
        if self.view_root.is_some_and(|r| !shown.contains(&r)) {
            self.view_root = None;
        }
    }

    /// Klick auf den Änderungsstrich: vereinfacht oder alles zeigen, wie in Word.
    pub(in crate::app) fn change_mark(&mut self) {
        self.set_markup(if self.review.markup == Markup::Simple { Markup::All } else { Markup::Simple });
    }

    // ---------- Befehle ----------

    pub(super) fn run_change(&mut self, id: &str) -> bool {
        if let Some(m) = id.strip_prefix("track.markup.").and_then(Markup::parse) {
            self.set_markup(m);
            return true;
        }
        match id {
            "track.set" => {
                self.commit_edit();
                self.exec(id, json!({"on": !self.s.map.tracking()}));
            }
            "view.changes" => self.review.changes = !self.review.changes,
            "track.next" => self.step_change(true),
            "track.prev" => self.step_change(false),
            "track.accept" => self.decide_here(Verdict::Accept),
            "track.reject" => self.decide_here(Verdict::Reject),
            "track.acceptAll" => self.decide_everything(Verdict::Accept, false),
            "track.rejectAll" => self.decide_everything(Verdict::Reject, false),
            "track.acceptAllStop" => self.decide_everything(Verdict::Accept, true),
            "track.rejectAllStop" => self.decide_everything(Verdict::Reject, true),
            _ => return false,
        }
        true
    }

    /// Stelle der gewählten Änderung in `list`: die im Bereich angeklickte, sonst die erste am Punkt.
    pub(super) fn picked_change(&self, list: &[Entry]) -> Option<usize> {
        let sel = self.s.sel;
        if self.no_topic() {
            return None;
        }
        let own = self.review.change.filter(|c| c.0 == sel).and_then(|c| list.iter().position(|e| (e.id, e.index) == c));
        own.or_else(|| {
            let at = self.s.map.decided_at(sel)?;
            list.iter().position(|e| e.id == at)
        })
    }

    /// Änderung zeigen: ihr Punkt kommt in die Mitte, ist er ausgeblendet, zeigt ihn „Alle Markups“.
    pub(super) fn show_change(&mut self, id: NodeId, index: usize) {
        if self.seen_map().is_some_and(|m| !m.preorder().contains(&id)) {
            self.review.markup = Markup::All;
        }
        self.go_to(id);
        self.review.change = Some((id, index));
        self.review.scroll_change = true;
    }

    fn step_change(&mut self, forward: bool) {
        self.commit_edit();
        let list = self.s.map.changes();
        let n = list.len();
        let at = match self.picked_change(&list) {
            Some(i) if forward => Some(i + 1).filter(|&i| i < n),
            Some(i) => i.checked_sub(1),
            None => {
                // vom ausgewählten Punkt aus weiter
                let order = self.s.map.preorder();
                let place = |id: NodeId| order.iter().position(|&x| x == id);
                let here = place(self.s.sel);
                let after = list.iter().position(|e| place(e.id) > here);
                if forward { after } else { after.unwrap_or(n).checked_sub(1) }
            }
        };
        if at.is_none() && self.change_on_other_page(forward) {
            return;
        }
        if let Some(e) = list.get(at.unwrap_or(if forward { 0 } else { n.saturating_sub(1) })) {
            self.show_change(e.id, e.index);
        }
    }

    /// Wie in Word geht es im ganzen Dokument weiter: zur ersten (oder letzten) Änderung der nächsten
    /// Seite, die eine hat. `false`: Es gibt keine andere.
    fn change_on_other_page(&mut self, forward: bool) -> bool {
        let Some(page) = self.page_with(forward, |m| m.has_changes()) else { return false };
        let list = self.s.map.page(page).map(|m| m.changes()).unwrap_or_default();
        let Some(e) = (if forward { list.first() } else { list.last() }) else { return false };
        if self.go_to_page(page, e.id) {
            self.show_change(e.id, e.index);
        }
        true
    }

    /// Entscheidet die gewählte Änderung oder alle an den ausgewählten Punkten und geht zur nächsten.
    /// Steht dort keine, geht es wie in Word erst einmal zur nächsten.
    fn decide_here(&mut self, v: Verdict) {
        self.commit_edit();
        let list = self.s.map.changes();
        let ids: Vec<NodeId> = self.targets_in_order().into_iter().filter(|&i| self.s.map.decided_at(i).is_some()).collect();
        if ids.len() > 1 {
            self.exec_for(&ids, command(v).0, json!({}));
            return self.after_decision(0, false);
        }
        let Some(at) = self.picked_change(&list) else { return self.step_change(true) };
        let e = &list[at];
        // im Bereich gewählt: genau diese, sonst alle am Punkt
        let one = self.review.change == Some((e.id, e.index)) && self.review.changes;
        let p = if one { json!({"id": e.id, "index": e.index}) } else { json!({"id": e.id}) };
        if self.exec(command(v).0, p).is_some() {
            self.after_decision(at, true);
        }
    }

    /// Eine Änderung aus dem Bereich entscheiden.
    pub(super) fn decide_entry(&mut self, id: NodeId, index: usize, v: Verdict) {
        self.commit_edit();
        let at = self.s.map.changes().iter().position(|e| (e.id, e.index) == (id, index)).unwrap_or(0);
        if self.exec(command(v).0, json!({"id": id, "index": index})).is_some() {
            self.after_decision(at, true);
        }
    }

    fn after_decision(&mut self, at: usize, go_on: bool) {
        self.review.change = None;
        let list = self.s.map.changes();
        if go_on && at >= list.len() && self.change_on_other_page(true) {
            return;
        }
        match list.get(at).or(list.first()) {
            Some(e) if go_on => self.show_change(e.id, e.index),
            Some(_) => {}
            None => {
                let n = self.s.map.changes_elsewhere();
                self.status = if n > 0 { trf("Auf anderen Seiten: {}", &[&n]) } else { "Keine offenen Änderungen mehr".into() };
            }
        }
    }

    fn decide_everything(&mut self, v: Verdict, stop: bool) {
        self.commit_edit();
        self.review.change = None;
        let id = command(v).1;
        let open = self.s.map.has_changes() || self.s.map.changes_elsewhere() > 0;
        if open {
            let Some(out) = self.exec(id, json!({})) else { return };
            let count = |k: &str| out[k].as_u64().unwrap_or(0) as usize;
            let (done, locked) = (count("decided"), count("locked"));
            if locked > 0 {
                self.left_out(gates::name_of(id).unwrap_or(id), locked, done + locked, gates::LOCKED);
            } else {
                self.status = if v == Verdict::Accept { trf("Angenommen: {}", &[&done]) } else { trf("Abgelehnt: {}", &[&done]) };
            }
        }
        if stop && self.s.map.tracking() {
            self.exec("track.set", json!({"on": false}));
        }
    }

    // ---------- Texte ----------

    /// Was die Änderung `e` tut, ohne Verfasser: „Gelöscht: Preis klären“.
    pub(super) fn change_text(&self, e: &Entry) -> String {
        let c = &e.change;
        let name = tr(kind_name(c.kind));
        match c.kind {
            Kind::Insert | Kind::Delete => name.to_string(),
            Kind::Move => match c.old.get("from").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
                Some(from) => format!("{name} · {}", trf("vorher unter „{}“", &[&pane::first_line(from)])),
                None => name.to_string(),
            },
            Kind::Text => format!("{name} · {}", trf("vorher „{}“", &[&pane::first_line(c.old_text().unwrap_or_default())])),
            Kind::Content => crate::i18n::with_colon(name, &crate::i18n::tr_dyn(field_label(&c.field))),
            Kind::Format => name.to_string(),
        }
    }

    /// Infotext am Punkt: je Änderung Verfasser, Zeit und was geschah.
    pub(in crate::app) fn change_tip(&self, id: NodeId) -> String {
        if !matches!(self.review.markup, Markup::All | Markup::Simple) {
            return String::new();
        }
        let map = &self.s.map;
        let Some(at) = map.decided_at(id) else { return String::new() };
        let line = |(index, c): (usize, &mindfrei_core::track::Change)| {
            let e = Entry { id: at, index, change: c.clone(), below: 0 };
            format!("{} ({}): {}", c.author, crate::i18n::date(&c.date), self.change_text(&e))
        };
        map.nodes[at].changes.iter().enumerate().map(line).collect::<Vec<_>>().join("\n")
    }

    /// Anzeige in der Statusleiste, solange aufgezeichnet wird; ein Klick schaltet aus.
    pub(in crate::app) fn track_status(&mut self, ui: &mut egui::Ui, k: &ribbon::Tok) {
        use syslook::Tips as _;
        if !self.s.map.tracking() {
            return;
        }
        let text = egui::RichText::new(tr("Änderungen werden nachverfolgt")).size(12.5).color(k.link());
        if ui.add(egui::Label::new(text).selectable(false).sense(Sense::click())).tip(tr("Nachverfolgung ausschalten")).clicked() {
            self.run("track.set");
        }
        ui.add_space(14.0);
    }
}
