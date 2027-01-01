//! Zurück an die Stelle: Jede Datei öffnet sich wieder mit dem Zoom, dem Ausschnitt und dem Punkt vom
//! letzten Mal, und ein Kürzel springt dorthin, wo zuletzt etwas geändert wurde.

use super::*;
use std::collections::BTreeMap;

/// Dateien, deren Ansicht Mindfrei behält; die am längsten nicht geöffnete fällt weg
const KEPT: usize = 200;
/// So viele Stellen durchläuft „Zur letzten Bearbeitung“, wie Umschalt+F5 in Word
const STOPS: usize = 3;
pub(super) const LAST_EDIT: &str = "view.lastEdit";

/// Dokument, Stand und Seite, für die etwas Berechnetes gilt: Blättern allein ändert den Stand nicht.
pub(super) type Stand = (u32, (u64, u64), usize);

/// Wie eine Datei zuletzt aussah.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct FileView {
    zoom: f32,
    /// Verschiebung gegen die Mitte der Arbeitsfläche in Bildschirm-Pixeln
    pan: (f32, f32),
    /// Kennung des ausgewählten Punkts und der Stelle der letzten Bearbeitung
    sel: String,
    edit: String,
    /// Seite, zu der Zoom und Ausschnitt gehören
    page: usize,
    /// Zeitpunkt des Schließens (Sekunden)
    at: i64,
}

pub(super) type FileViews = BTreeMap<String, FileView>;

/// Ergänzt `all` um die Ansichten eines Fensters; die jüngere gewinnt.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn join(all: &mut FileViews, more: &FileViews) {
    for (p, v) in more {
        if all.get(p).is_none_or(|old| old.at < v.at) {
            all.insert(p.clone(), v.clone());
        }
    }
}

/// Zustand für beides
#[derive(Default)]
pub(super) struct Returning {
    pub(super) views: FileViews,
    /// Ansicht der offenen Datei, noch nicht in `views`: Die Einstellungen sollen nicht mit jedem Bild andere sein
    now: Option<(String, FileView)>,
    /// Ansicht der Mindmap (fehlt, wenn sie dort noch nicht zu sehen war) und Punkt jeder verlassenen
    /// Seite nach ihrem Titel: Beim Blättern steht sie wieder so da
    pub(super) pages: BTreeMap<String, (Option<FileView>, NodeId)>,
    /// beim nächsten Bild der Map herzustellen
    restore: Option<FileView>,
    /// Zoom und Ausschnitt vor dem Fokus auf einen Teilbaum
    pub(super) before_focus: Option<(f32, Vec2)>,
    /// Stand des Verlaufs, zu dem `edit` in `now` gehört
    seen: Option<(u32, (u64, u64))>,
    /// Stellen dieser Runde und die nächste davon
    round: Option<(Stand, Vec<NodeId>, usize)>,
}

impl Returning {
    pub(super) fn with(views: FileViews) -> Self {
        Returning { views, ..Default::default() }
    }
}

impl Mindfrei {
    pub(super) fn stand(&self) -> Stand {
        (self.document, self.s.revision(), self.s.map.page_index)
    }

    /// Merkt sich die Ansicht der offenen Datei; in jedem Bild der Mindmap.
    pub(super) fn note_view(&mut self) {
        if self.fit_next || !self.beh.keep_view || !self.beh.recent_on || self.shows_a_part() {
            return;
        }
        let Some(path) = self.s.path.as_ref() else { return };
        let path = std::path::absolute(path).unwrap_or_else(|_| path.clone()).to_string_lossy().into_owned();
        let uid = |i: NodeId| self.s.map.nodes.get(i).map(|n| n.uid.clone()).unwrap_or_default();
        let rev = (self.document, self.s.revision());
        let edit = match &self.returning.now {
            Some((p, v)) if self.returning.seen == Some(rev) && *p == path => v.edit.clone(),
            // vor der ersten Änderung gilt die Stelle vom letzten Mal
            _ => self.s.last_edits(1).first().map(|&i| uid(i)).unwrap_or_else(|| self.returning.views.get(&path).map(|v| v.edit.clone()).unwrap_or_default()),
        };
        self.returning.seen = Some(rev);
        let v = FileView { zoom: self.zoom, pan: (self.pan.x, self.pan.y), sel: uid(self.s.sel), edit, page: self.s.map.page_index, at: 0 };
        self.returning.now = Some((path, v));
    }

    /// Steht die Ansicht im Fokus auf einem Teil oder läuft die Präsentation? Dann gilt der Stand davor.
    fn shows_a_part(&self) -> bool {
        self.view_root.is_some() || self.present.is_some()
    }

    /// Zeigt nur diesen Teilbaum.
    pub(super) fn focus_on(&mut self, id: NodeId) {
        if self.view_root.is_none() {
            self.returning.before_focus = (!self.fit_next).then_some((self.zoom, self.pan));
        }
        self.view_root = Some(id);
        self.fit_next = true;
    }

    /// Wieder die ganze Map, mit Zoom und Ausschnitt von vorher; dort ist auch der ausgewählte Punkt zu sehen.
    pub(super) fn end_focus(&mut self) {
        self.view_root = None;
        match self.returning.before_focus.take() {
            Some((zoom, pan)) => {
                self.glide.want();
                (self.zoom, self.pan, self.fit_next) = (zoom, pan, false);
                self.center_on = Some(self.s.sel);
            }
            None => self.fit_next = true,
        }
    }

    /// Übernimmt die gemerkte Ansicht in die Einstellungen: vor dem Wechsel der Datei und beim Sichern.
    pub(super) fn keep_view(&mut self) {
        let Some((path, mut v)) = self.returning.now.take() else { return };
        if self.returning.views.get(&path).is_some_and(|old| FileView { at: 0, ..old.clone() } == v) {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            v.at = chrono::Utc::now().timestamp();
        }
        self.returning.views.insert(path, v);
        while self.returning.views.len() > KEPT {
            let Some(oldest) = self.returning.views.iter().min_by_key(|(_, v)| v.at).map(|(p, _)| p.clone()) else { break };
            self.returning.views.remove(&oldest);
        }
    }

    /// Nach dem Öffnen: Ansicht und Punkt vom letzten Mal bereitlegen.
    pub(super) fn prepare_view(&mut self) {
        self.keep_view();
        self.returning.round = None;
        self.returning.restore = None;
        self.returning.pages.clear();
        self.returning.before_focus = None;
        if !self.beh.keep_view {
            return;
        }
        let Some(path) = self.s.path.as_ref() else { return };
        let path = std::path::absolute(path).unwrap_or_else(|_| path.clone()).to_string_lossy().into_owned();
        self.returning.restore = self.returning.views.get(&path).filter(|v| v.page == self.s.map.page_index).cloned();
    }

    /// Vor einem Befehl für Seiten: Ansicht und Punkt der offenen Seite merken.
    pub(super) fn note_page(&mut self) {
        let titles = self.s.map.page_titles();
        self.returning.pages.retain(|t, _| titles.contains(t));
        if !self.shows_a_part() {
            // in Gantt, Tafel und Gliederung wartet das Einpassen auf die Mindmap
            let v = (!self.fit_next).then(|| FileView { zoom: self.zoom, pan: (self.pan.x, self.pan.y), ..Default::default() });
            self.returning.pages.insert(self.s.map.title_of_page(), (v, self.s.sel));
        }
    }

    /// Nach dem Blättern: Die Seite steht wieder so da wie beim Verlassen, wie ein Blatt in Excel.
    pub(super) fn restore_page(&mut self) {
        let known = self.returning.pages.get(&self.s.map.title_of_page()).cloned();
        if let Some(sel) = known.as_ref().map(|k| k.1).filter(|i| self.visible_order().contains(i)) {
            self.s.sel = sel;
            // die Mindmap stellt ihren Ausschnitt selbst her, die übrigen Ansichten rollen zum Punkt
            if self.view == View::Outline || self.view != View::Map && self.topics_shown().contains(&sel) {
                self.center_on = Some(sel);
            }
        }
        self.returning.restore = known.and_then(|k| k.0);
    }

    /// Stellt die Ansicht vom letzten Mal her. `false`: es gibt keine, oder dort wäre nichts zu sehen.
    pub(super) fn restore_view(&mut self, content: Rect, area: Rect) -> bool {
        let Some(v) = self.returning.restore.take() else { return false };
        if !(v.zoom.is_finite() && (0.001..=4.0).contains(&v.zoom) && v.pan.0.is_finite() && v.pan.1.is_finite()) {
            return false;
        }
        let pan = vec2(v.pan.0, v.pan.1);
        let shown = Rect::from_min_max(area.center() + pan + content.min.to_vec2() * v.zoom, area.center() + pan + content.max.to_vec2() * v.zoom);
        let seen = shown.intersect(area);
        if seen.width() < 40.0 || seen.height() < 20.0 {
            return false;
        }
        (self.zoom, self.pan) = (v.zoom, pan);
        if let Some(i) = self.shown_uid(&v.sel) {
            self.s.sel = i;
        }
        true
    }

    /// Punkt mit dieser Kennung, wenn er zu sehen ist (nicht in einem eingeklappten Ast).
    fn shown_uid(&self, uid: &str) -> Option<NodeId> {
        let i = self.by_uid(uid)?;
        self.visible_order().contains(&i).then_some(i)
    }

    fn by_uid(&self, uid: &str) -> Option<NodeId> {
        if uid.is_empty() { None } else { self.s.map.nodes.iter().position(|n| n.alive && n.uid == uid) }
    }

    /// Springt zur Stelle der letzten Bearbeitung, noch einmal gedrückt zu den Stellen davor und dann
    /// zurück an den Anfang der Runde. Direkt nach dem Öffnen gilt die Stelle vom letzten Mal.
    pub(super) fn go_to_last_edit(&mut self) {
        self.commit_edit();
        let rev = self.stand();
        let (page, places) = self.s.last_places(STOPS);
        if page != self.s.map.page_index {
            // zuletzt auf einer anderen Seite: erst dorthin, wie in Word im ganzen Dokument
            if let Some(&to) = places.first() {
                if self.go_to_page(page, to) {
                    self.say_last_edit(to);
                }
                return;
            }
        }
        let (list, at) = match self.returning.round.take() {
            Some((r, list, at)) if r == rev && list.get(at.wrapping_sub(1) % list.len().max(1)) == Some(&self.s.sel) => (list, at),
            _ => {
                let mut list = places;
                if list.is_empty() {
                    let edit = self.returning.now.as_ref().map(|n| n.1.edit.clone()).unwrap_or_default();
                    list.extend(self.by_uid(&edit));
                }
                // steht die Auswahl schon dort, gleich zur Stelle davor
                let at = usize::from(list.len() > 1 && list.first() == Some(&self.s.sel));
                (list, at)
            }
        };
        let Some(&to) = list.get(at % list.len().max(1)) else {
            return self.refuse(gates::name_of(LAST_EDIT), "In dieser Map wurde noch nichts geändert");
        };
        self.go_to(to);
        self.say_last_edit(to);
        let next = (at + 1) % list.len();
        self.returning.round = Some((rev, list, next));
    }

    fn say_last_edit(&mut self, id: NodeId) {
        let text = self.s.map.nodes[id].text.lines().next().unwrap_or_default().to_string();
        self.status = crate::i18n::trf("Zuletzt bearbeitet: {}", &[&text]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mindfrei-ansicht-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        let mut s = Session::new(Map::new("Mitte"));
        for t in ["eins", "zwei", "drei"] {
            s.execute("node.addChild", json!({"id": 0, "text": t})).unwrap();
        }
        s.execute("file.saveAs", json!({"path": p.to_string_lossy()})).unwrap();
        p
    }

    #[test]
    fn a_file_opens_where_it_was_left() {
        let (one, two) = (saved("eins.mm"), saved("zwei.mm"));
        let mut p = surfaces::start(|_| {});
        p.app.load(one.clone());
        p.frames(vec![], 6);
        let uid = p.app.s.map.nodes[2].uid.clone();
        (p.app.zoom, p.app.pan, p.app.s.sel) = (1.7, vec2(30.0, -20.0), 2);
        p.frames(vec![], 3);
        p.app.load(two);
        p.frames(vec![], 6);
        assert!((p.app.zoom - 1.0).abs() < 0.3, "andere Datei, eigene Ansicht: {}", p.app.zoom);
        p.app.load(one.clone());
        p.frames(vec![], 6);
        assert!((p.app.zoom - 1.7).abs() < 0.001 && p.app.pan == vec2(30.0, -20.0), "{} {:?}", p.app.zoom, p.app.pan);
        assert_eq!(p.app.s.map.nodes[p.app.s.sel].uid, uid);
        // läge dort nichts mehr, passt sich die Ansicht ein
        p.app.pan = vec2(90_000.0, 0.0);
        p.frames(vec![], 3);
        p.app.load(one.clone());
        p.frames(vec![], 6);
        assert!(p.app.pan.x.abs() < 5000.0);
        // ausgeschaltet
        p.app.beh.keep_view = false;
        p.app.zoom = 2.2;
        p.frames(vec![], 3);
        p.app.load(one);
        p.frames(vec![], 6);
        assert!(p.app.zoom <= 1.0);
    }

    #[test]
    fn every_page_keeps_its_place() {
        let path = saved("seiten.mm");
        let mut p = surfaces::start(|_| {});
        p.app.load(path);
        p.frames(vec![], 6);
        let turn = |p: &mut buttons::Probe, cmd: &str, v: serde_json::Value| {
            p.app.run_page(cmd, v);
            p.frames(vec![], 6);
        };
        (p.app.zoom, p.app.pan, p.app.s.sel) = (1.7, vec2(30.0, -20.0), 2);
        turn(&mut p, "page.add", json!({"title": "Neu"}));
        assert!(p.app.zoom <= 1.0 && p.app.s.sel == p.app.s.map.root, "eine neue Seite beginnt eingepasst: {}", p.app.zoom);
        (p.app.zoom, p.app.pan) = (0.6, vec2(5.0, 6.0));
        turn(&mut p, "page.switch", json!({"index": 0}));
        assert!((p.app.zoom - 1.7).abs() < 0.001 && p.app.pan == vec2(30.0, -20.0) && p.app.s.sel == 2, "{} {:?}", p.app.zoom, p.app.pan);
        turn(&mut p, "page.switch", json!({"index": 1}));
        assert!((p.app.zoom - 0.6).abs() < 0.001 && p.app.pan == vec2(5.0, 6.0));
        // eine gelöschte Seite gibt ihre Ansicht nicht an die nächste gleichen Namens weiter
        turn(&mut p, "page.delete", json!({"index": 1}));
        assert!((p.app.zoom - 1.7).abs() < 0.001);
        turn(&mut p, "page.add", json!({"title": "Neu"}));
        assert!(p.app.pan != vec2(5.0, 6.0));
    }

    #[test]
    fn the_key_walks_through_the_last_edits() {
        let mut a = headless::app(Map::new("Mitte"));
        a.run(LAST_EDIT);
        assert!(a.status.contains("noch nichts geändert") || a.notice.is_some());
        let add = |a: &mut Mindfrei, t: &str| a.s.execute("node.addChild", json!({"id": 0, "text": t})).unwrap()["id"].as_u64().unwrap() as usize;
        let (x, y, z) = (add(&mut a, "x"), add(&mut a, "y"), add(&mut a, "z"));
        a.s.sel = 0;
        let mut walk = Vec::new();
        for _ in 0..4 {
            a.run(LAST_EDIT);
            walk.push(a.s.sel);
        }
        assert_eq!(walk, [z, y, x, z]);
        // wer schon dort steht, kommt gleich zur Stelle davor
        a.returning.round = None;
        a.run(LAST_EDIT);
        assert_eq!(a.s.sel, y);
    }
}
