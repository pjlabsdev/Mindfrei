//! Zusammenführen in der geöffneten Mindmap: bekannte Fassungen, Speichern, Rückgängig.

use super::*;
use crate::engine::{Result, Session};
use std::path::Path;

/// So viele Fassungen bleiben im Speicher; sie teilen sich alle unveränderten Punkte.
const KNOWN: usize = 40;
/// So weit reicht Rückgängig über übernommene fremde Fassungen zurück.
const MERGES: usize = 64;

/// Eine übernommene fremde Fassung.
#[derive(Clone, Debug)]
struct Taken {
    /// Stand, mit dem beide verglichen wurden
    base: Option<Map>,
    theirs: Map,
    /// war die eigene Fassung die neuere?
    mine_newer: bool,
}

/// Die Fassungen einer geöffneten Datei.
#[derive(Clone, Debug, Default)]
pub(crate) struct Line {
    /// Name dieser Sitzung unter den Fassungen
    own: String,
    /// Fassung, von der die Map ausgeht
    pub(super) stand: Stand,
    /// Inhalt dieser Fassung; `None`, wenn sie noch nie so gespeichert war
    settled: Option<Map>,
    /// Fassungen, deren Inhalt bekannt ist, älteste zuerst
    known: Vec<(Stand, Map)>,
    taken: std::collections::VecDeque<Taken>,
    /// so viele ältere davon sind schon vergessen
    forgotten: usize,
}

impl Line {
    pub fn opened(&mut self, stand: Stand, map: &Map) {
        *self = Line::default();
        self.saved(stand, map);
    }

    /// Dieselbe Fassung mit denselben übernommenen?
    pub fn same(&self, o: &Line) -> bool {
        self.stand == o.stand && self.own == o.own && self.taken.len() + self.forgotten == o.taken.len() + o.forgotten
    }

    /// Fassung, die beim Speichern entsteht. Ohne Änderung bleibt es dieselbe.
    pub fn next(&mut self, map: &Map, author: &str) -> Stand {
        if self.settled.as_ref() == Some(map) {
            return self.stand.clone();
        }
        if self.own.is_empty() {
            self.own = stand::session_name();
        }
        self.stand.next(&self.own, author)
    }

    /// Fassung für eine Kopie neben der Datei, etwa die Sicherung bei einem Absturz.
    pub fn copy(&self, map: &Map, author: &str) -> Stand {
        if self.settled.as_ref() == Some(map) { self.stand.clone() } else { self.stand.next(&stand::session_name(), author) }
    }

    /// Ist `map` die Fassung, die zuletzt gespeichert oder geöffnet wurde?
    pub fn is_saved(&self, map: &Map) -> bool {
        self.settled.as_ref() == Some(map)
    }

    /// Kennungen, die schon in einer Datei stehen; `None` nach dem Zusammenführen: alle zählen.
    fn in_use(&self) -> Option<HashSet<&str>> {
        let maps = self.known.iter().flat_map(|k| std::iter::once(&k.1).chain(k.1.pages.iter().map(|p| &p.map)));
        self.taken.is_empty().then(|| maps.flat_map(|m| m.nodes.iter().map(|n| n.uid.as_str())).collect())
    }

    /// Name, der in der Datei als letzter Verfasser steht.
    pub fn author(&self) -> &str {
        self.stand.name()
    }

    pub fn forget_name(&mut self) {
        self.stand.forget_name();
    }

    pub fn saved(&mut self, stand: Stand, map: &Map) {
        self.remember(stand.clone(), map.clone());
        self.settled = Some(map.clone());
        self.stand = stand;
    }

    fn remember(&mut self, stand: Stand, map: Map) {
        self.known.retain(|k| k.0 != stand);
        self.known.push((stand, map));
        if self.known.len() > KNOWN {
            // ältere ausdünnen statt alle zu vergessen: Auch ein früherer Stand taugt zum Vergleichen
            let mut i = 0;
            self.known.retain(|_| {
                i += 1;
                i > KNOWN / 2 || i % 2 == 1
            });
        }
    }
}

/// Die jüngste bekannte Fassung, aus der beide entstanden sind.
fn common(line: &Line, theirs: &Stand, path: Option<&Path>, password: Option<&str>) -> Option<Map> {
    let fits = |s: &Stand| s.within(&line.stand) && s.within(theirs);
    let best = line.known.iter().filter(|k| fits(&k.0)).max_by_key(|k| k.0.age());
    let kept = path.and_then(|p| kept_version(p, password, &fits, best.map_or(0, |b| b.0.age())));
    kept.or_else(|| best.map(|b| b.1.clone()))
}

/// Eine passende Fassung aus dem Versionsverlauf, jünger als `least`.
#[cfg(not(target_arch = "wasm32"))]
fn kept_version(path: &Path, password: Option<&str>, fits: &dyn Fn(&Stand) -> bool, least: u64) -> Option<Map> {
    let dir = crate::more::versions_dir(path);
    let mut best: Option<(u64, Map)> = None;
    for name in crate::more::list_versions(path).iter().rev() {
        let Ok(data) = crate::disk::read(dir.join(name)) else { continue };
        // die Herkunft steht im Klartext vorn; geschützte Fassungen liegen gar nicht erst im Verlauf
        let Ok(text) = std::str::from_utf8(&data) else { continue };
        let stand = Stand::read(text);
        let age = stand.age();
        if age > best.as_ref().map_or(least, |b| b.0) && fits(&stand) {
            if let Ok(s) = Session::from_bytes(&data, password) {
                best = Some((age, s.map));
            }
        }
    }
    best.map(|b| b.1)
}

#[cfg(target_arch = "wasm32")]
fn kept_version(_: &Path, _: Option<&str>, _: &dyn Fn(&Stand) -> bool, _: u64) -> Option<Map> {
    None
}

impl Session {
    /// Führt die offene Map mit der Fassung zusammen, die inzwischen in ihrer Datei steht. Gespeichert
    /// ist das Ergebnis damit noch nicht.
    pub fn merge_from_disk(&mut self) -> Result<Report> {
        let path = self.path.clone().ok_or("die Map ist noch nicht gespeichert")?;
        let data = crate::disk::read(&path).map_err(|e| crate::disk::failed(&path, &e))?;
        let report = self.merge_bytes(&data, true)?;
        self.disk = Some((path, crate::engine::fingerprint(&data)));
        Ok(report)
    }

    /// Übernimmt von selbst, was jemand anders gerade gespeichert hat. `data`: neuer Inhalt der eigenen
    /// Datei. Ohne gemeinsamen Stand geschieht nichts, dann soll der Mensch entscheiden.
    pub fn take_over(&mut self, data: &[u8]) -> Result<Report> {
        let path = self.path.clone().ok_or("die Map ist noch nicht gespeichert")?;
        let other = Session::from_bytes(data, self.password.as_deref())?;
        if !self.shares_past(&other) {
            return Err(UNRELATED.into());
        }
        let report = self.merge_bytes(data, true)?;
        self.disk = Some((path, crate::engine::fingerprint(data)));
        Ok(report)
    }

    /// Ginge [`Session::take_over`] mit dem, was jetzt in der Datei steht?
    pub fn can_take_over(&self) -> bool {
        let data = self.path.as_deref().and_then(|p| crate::disk::read(p).ok());
        data.is_some_and(|d| self.clone().take_over(&d).is_ok())
    }

    /// Wer die Datei zuletzt gespeichert hat; leer ohne Namen.
    pub fn last_author(&self) -> &str {
        self.line.author()
    }

    /// Prüfsumme des zuletzt bekannten Inhalts der eigenen Datei, siehe [`Session::print`].
    pub fn disk_print(&self) -> Option<u64> {
        self.disk.as_ref().map(|d| d.1)
    }

    pub fn print(data: &[u8]) -> u64 {
        crate::engine::fingerprint(data)
    }

    /// Sind beide aus einer Fassung entstanden, deren Inhalt hier bekannt ist?
    pub(super) fn shares_past(&self, other: &Session) -> bool {
        other.line.stand.within(&self.line.stand) || common(&self.line, &other.line.stand, self.path.as_deref(), self.password.as_deref()).is_some()
    }

    /// Führt die offene Map mit einer anderen Fassung derselben Mindmap zusammen, etwa mit einer
    /// Konfliktkopie aus einem Cloud-Ordner.
    pub fn merge_file(&mut self, path: &Path) -> Result<Report> {
        if self.path.as_deref().is_some_and(|own| crate::engine::same_file(own, path)) {
            return self.merge_from_disk();
        }
        let data = crate::disk::read(path).map_err(|e| crate::disk::failed(path, &e))?;
        self.merge_bytes(&data, false)
    }

    /// Lässt sich die Fassung in der Datei mit der offenen Map zusammenführen? Wenn nicht: warum.
    pub fn mergeable(&self) -> Result<()> {
        self.clone().merge_from_disk().map(|_| ())
    }

    /// `on_disk`: Der Inhalt steht in der eigenen Datei.
    fn merge_bytes(&mut self, data: &[u8], on_disk: bool) -> Result<Report> {
        let other = Session::from_bytes(data, self.password.as_deref())?;
        // eigene Änderungen noch als eigene aufzeichnen
        self.track();
        self.map.name_nodes();
        let (stand, theirs) = (other.line.stand, other.map);
        let unsaved = self.line.settled.as_ref() != Some(&self.map);
        if stand.within(&self.line.stand) {
            // darin steht nichts, was hier nicht schon berücksichtigt ist
            let older = on_disk && !self.line.stand.within(&stand);
            self.dirty |= older;
            if older {
                self.on_disk = None;
            }
            return Ok(Report::default());
        }
        let forward = !unsaved && self.line.stand.within(&stand);
        let base = common(&self.line, &stand, self.path.as_deref(), self.password.as_deref());
        let mine_newer = unsaved || self.line.stand.newer_than(&stand);
        let how = How {
            mine_newer,
            mine_first: !mine_newer,
            mine: if unsaved { By { author: self.track_name(), date: crate::comments::now() } } else { By { author: self.line.stand.name().into(), date: self.line.stand.date() } },
            theirs: By { author: stand.name().into(), date: stand.date() },
            mark: true,
        };
        let (map, mut report) = merge(&self.map, base.as_ref(), &theirs, &how, None)?;
        report.author = stand.name().into();
        self.map = map;
        self.line.stand = self.line.stand.joined(&stand);
        self.line.settled = (!unsaved).then(|| self.map.clone());
        self.line.remember(stand, theirs.clone());
        self.line.taken.push_back(Taken { base, theirs, mine_newer: how.mine_newer });
        if self.line.taken.len() > MERGES {
            self.line.taken.pop_front();
            self.line.forgotten += 1;
        }
        let merges = self.line.forgotten + self.line.taken.len();
        for h in [&mut self.undo, &mut self.redo] {
            h.merges = merges;
            h.forget_before(self.line.forgotten);
        }
        self.dirty = !(forward && on_disk);
        if self.dirty {
            self.on_disk = None;
        }
        self.dirty_before = true;
        self.track_from_here();
        self.fix_selection();
        Ok(report)
    }

    /// Ein Stand aus dem Verlauf, ergänzt um alles, was seitdem von anderen kam: Rückgängig nimmt nur
    /// eigene Schritte zurück. `merges`: so viele fremde Fassungen enthält er schon.
    pub(crate) fn caught_up(&self, mut map: Map, merges: usize) -> Map {
        if self.shed_guard.is_some() && crate::props::get(&map, crate::props::P_MODIFY) == self.shed_guard.as_deref() {
            crate::props::put(&mut map, crate::props::P_MODIFY, None);
        }
        map.adopt_uids(&self.map, &self.line);
        // was sich im eigenen Schritt und in der fremden Fassung geändert hat, gilt wie dort
        let mut how = How { mine_newer: false, mine_first: false, mine: By::default(), theirs: By::default(), mark: false };
        for t in self.line.taken.iter().skip(merges.saturating_sub(self.line.forgotten)) {
            map.name_nodes();
            how.mine_first = !t.mine_newer;
            if let Ok((m, _)) = merge(&map, t.base.as_ref(), &t.theirs, &how, Some(&self.map)) {
                map = m;
            }
        }
        for old in &self.homes {
            crate::links::rehome(&mut map, old, self.folder().as_deref());
        }
        map
    }
}

/// Wie gut zwei Stände einer Seite zusammenpassen, das Wichtigste zuerst.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Alike {
    /// dieselbe Kennung des zentralen Themas
    sure: bool,
    topic: bool,
    title: bool,
    /// Punkte mit derselben Kennung oder, solange einer noch keine hat, mit demselben Text
    shared: usize,
    place: bool,
}

impl Alike {
    fn of(a: &Map, b: &Map, title: bool, place: bool) -> Option<Self> {
        let (ka, kb) = (super::key(a), super::key(b));
        if a.root != b.root || !ka.is_empty() && !kb.is_empty() && ka != kb {
            return None;
        }
        let same = |x: &crate::model::Node, y: &crate::model::Node| if x.uid.is_empty() || y.uid.is_empty() { x.text == y.text } else { x.uid == y.uid };
        let shared = a.nodes.iter().zip(b.nodes.iter()).enumerate().filter(|(i, (x, y))| *i != a.root && x.alive && y.alive && same(x, y)).count();
        let how = Alike { sure: !ka.is_empty() && ka == kb, topic: a.nodes[a.root].text == b.nodes[b.root].text, title, shared, place };
        (how.sure || how.topic || title || shared > 0 || place).then_some(how)
    }
}

impl Map {
    /// Übernimmt Kennungen, die Punkte erst nach diesem Stand bekommen haben: Es sind dieselben Punkte.
    /// Was noch in keiner Datei steht, bleibt weg, damit Rückgängig genau zurückführt.
    fn adopt_uids(&mut self, later: &Map, line: &Line) {
        // der Schritt kann Seiten angelegt, gelöscht, verschoben oder benannt haben, und andere können ihnen
        // seitdem Namen und Thema gegeben oder auf einer zurückgenommenen gearbeitet haben: Zusammen gehören
        // die Seiten, die am meisten gemeinsam haben
        let all = super::sheets(later);
        let titles = (self.page_titles(), later.page_titles());
        let mine = super::sheets(self);
        let mut alike: Vec<(Alike, usize, usize)> = Vec::new();
        for (i, (_, a)) in mine.iter().enumerate() {
            for (j, (_, b)) in all.iter().enumerate() {
                let place = i == j && mine.len() == all.len();
                alike.extend(Alike::of(a, b, titles.0[i] == titles.1[j], place).map(|how| (how, i, j)));
            }
        }
        alike.sort_by(|a, b| b.0.cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        let mut pairs: Vec<Option<usize>> = vec![None; mine.len()];
        for (_, i, j) in alike {
            if pairs[i].is_none() && !pairs.contains(&Some(j)) {
                pairs[i] = Some(j);
            }
        }
        for (i, pair) in pairs.into_iter().enumerate() {
            if let (Some(j), Some(page)) = (pair, self.page_mut(i)) {
                page.adopt_page(all[j].1, line);
            }
        }
    }

    fn adopt_page(&mut self, later: &Map, line: &Line) {
        let new: Vec<NodeId> = (0..self.nodes.len().min(later.nodes.len())).filter(|&i| self.nodes[i].uid.is_empty() && !later.nodes[i].uid.is_empty()).collect();
        if new.is_empty() {
            return;
        }
        let used = line.in_use();
        let own: HashSet<String> = self.nodes.iter().filter(|n| !n.uid.is_empty()).map(|n| n.uid.clone()).collect();
        for id in new {
            let uid = &later.nodes[id].uid;
            if !own.contains(uid) && used.as_ref().is_none_or(|u| u.contains(uid.as_str())) {
                self.nodes[id].uid.clone_from(uid);
            }
        }
    }
}
