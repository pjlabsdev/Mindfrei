//! Zufälliges Speichern, Öffnen, Schreiben und Rückgängigmachen, dazwischen ändern andere die Dateien:
//! Nichts geht ohne Rückfrage verloren, und „gespeichert“ steht nur da, wenn es stimmt.

use super::*;

struct Life {
    a: Mindfrei,
    dir: PathBuf,
    eye: watch::TestEye,
    ctx: egui::Context,
    x: u64,
    said: Vec<String>,
    /// was andere in eine Datei geschrieben haben und niemand ersetzen ließ
    foreign: Vec<(PathBuf, String)>,
}

fn texts(m: &Map) -> Vec<String> {
    m.preorder().into_iter().map(|i| m.nodes[i].text.clone()).collect()
}

impl Life {
    fn next(&mut self, n: usize) -> usize {
        self.x ^= self.x << 13;
        self.x ^= self.x >> 7;
        self.x ^= self.x << 17;
        (self.x >> 11) as usize % n
    }

    fn file(&mut self) -> PathBuf {
        let n = self.next(3);
        self.dir.join(format!("plan{n}.mm"))
    }

    fn say(&mut self, what: impl Into<String>) {
        self.said.push(what.into());
    }

    /// Diese Datei durfte ersetzt werden.
    fn replaced(&mut self, f: &std::path::Path) {
        self.foreign.retain(|(g, _)| g != f);
    }

    fn fail(&self, why: &str) -> ! {
        panic!("{why} nach {:#?}", &self.said[self.said.len().saturating_sub(12)..])
    }

    /// Beantwortet offene Rückfragen zufällig. Bei „Speichern“ ohne neue Frage muss alles in der Datei stehen.
    fn answer(&mut self) {
        for _ in 0..6 {
            if self.a.disk_conflict {
                let how = [Decision::Merge, Decision::Accept, Decision::Discard, Decision::Cancel][self.next(4)];
                let to = self.file();
                self.say(format!("Konflikt: {how:?} {to:?}"));
                match (how, self.a.s.path.clone()) {
                    (Decision::Discard, Some(p)) => self.replaced(&p),
                    (Decision::Accept, _) => self.replaced(&to),
                    _ => {}
                }
                native::answer(Some(vec![to]), true);
                self.a.resolve_disk_conflict(how);
            } else if self.a.confirm {
                let how = [Decision::Accept, Decision::Discard, Decision::Cancel][self.next(3)];
                let (mine, path) = (texts(&self.a.s.map), self.a.s.path.clone());
                let to = self.file();
                self.say(format!("Rückfrage: {how:?} {to:?}"));
                if how == Decision::Accept && path.is_none() {
                    self.replaced(&to);
                }
                native::answer(Some(vec![to]), true);
                self.a.resolve_confirmation(how);
                if how == Decision::Cancel && (texts(&self.a.s.map) != mine || self.a.s.path != path || !self.a.s.dirty) {
                    self.fail("Abbrechen ändert die Mindmap");
                }
            } else {
                return;
            }
        }
        // zum Schluss abbrechen
        if self.a.disk_conflict {
            self.a.resolve_disk_conflict(Decision::Cancel);
        }
        self.a.resolve_confirmation(Decision::Cancel);
    }

    fn step(&mut self, i: usize) {
        match self.next(14) {
            0..=2 => {
                self.say(format!("Punkt {i}"));
                self.a.exec("node.addMain", json!({"text": format!("t{i}")}));
            }
            3 => {
                self.say(format!("Schreiben {i}"));
                let all = self.a.s.map.preorder();
                let at = all[self.next(all.len())];
                self.a.start_edit(at, false, None);
                if let Some(e) = self.a.edit.as_mut() {
                    e.text.push_str(&format!("+{i}"));
                }
            }
            4 | 5 => {
                self.say("Rückgängig");
                self.a.run("edit.undo");
            }
            6 => {
                self.say("Wiederholen");
                self.a.run("edit.redo");
            }
            7 => {
                let to = self.file();
                self.say(format!("Speichern {to:?}"));
                if self.a.s.path.is_none() {
                    self.replaced(&to);
                }
                native::answer(Some(vec![to]), true);
                let ok = self.a.save(false);
                if ok && (self.a.s.dirty || self.a.edit.is_some()) {
                    self.fail("nach dem Speichern noch ungespeichert");
                }
            }
            8 => {
                let to = self.file();
                self.say(format!("Speichern unter {to:?}"));
                self.replaced(&to);
                native::answer(Some(vec![to.clone()]), true);
                if self.a.save(true) && self.a.s.path.as_ref() != Some(&to) {
                    self.fail("Speichern unter wechselt nicht zur neuen Datei");
                }
            }
            9 => {
                self.say("AutoSpeichern");
                if self.a.s.path.is_some() && self.a.s.dirty {
                    self.a.save_auto();
                }
            }
            10 => {
                let from = self.file();
                self.say(format!("Öffnen {from:?}"));
                native::answer(Some(vec![from]), true);
                self.a.request(Pending::Open);
            }
            11 => {
                self.say("Neu");
                self.a.request(Pending::Template(0));
            }
            12 => {
                let f = self.file();
                if let Ok(mut o) = Session::open(&f) {
                    self.say(format!("Fremd in {f:?}"));
                    o.author = "Anna".into();
                    o.execute("node.addMain", json!({"text": format!("fremd{i}.")})).unwrap();
                    o.execute("file.save", json!({})).unwrap();
                    self.foreign.push((f, format!("fremd{i}.")));
                } else {
                    self.say("Seite");
                    self.a.exec("page.add", json!({"title": format!("Seite {i}")}));
                }
            }
            _ => {
                let f = self.file();
                if self.next(3) == 0 {
                    self.say(format!("Gelöscht {f:?}"));
                    self.replaced(&f);
                    let _ = std::fs::remove_file(f);
                } else {
                    self.say("Blick auf die Datei");
                    for _ in 0..2 {
                        self.a.watch_tick(&self.ctx);
                        self.a.look_now(&mut self.eye);
                    }
                    self.a.watch_tick(&self.ctx);
                }
            }
        }
        self.answer();
    }

    /// Steht „gespeichert“ da, enthält die Datei genau diese Mindmap, es sei denn, jemand hat sie seitdem geändert.
    fn check(&self) {
        for (f, t) in &self.foreign {
            let Ok(there) = Session::open(f) else { self.fail("Datei nicht lesbar") };
            if !(0..there.map.page_count()).filter_map(|i| there.map.page(i)).any(|m| texts(m).iter().any(|s| s.contains(t.as_str()))) {
                self.fail(&format!("„{t}“ steht nicht mehr in {f:?}"));
            }
        }
        let Some(path) = &self.a.s.path else { return };
        if !self.a.title_text().starts_with("plan") {
            self.fail("falscher Titel");
        }
        if self.a.s.dirty || self.a.s.changed_on_disk(path) || self.a.s.gone_from_disk(path) {
            return;
        }
        let Ok(there) = Session::open(path) else { self.fail("Datei nicht lesbar") };
        let all = |m: &Map| (0..m.page_count()).filter_map(|i| m.page(i)).map(texts).collect::<Vec<_>>();
        if all(&there.map) != all(&self.a.s.map) {
            self.fail(&format!("als gespeichert gezeigt, in der Datei steht aber {:?} statt {:?}", all(&there.map), all(&self.a.s.map)));
        }
    }
}

/// Weitere Läufe mit LIFE_SEED und LIFE_COUNT.
#[test]
fn nothing_gets_lost_between_files() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let first = env("LIFE_SEED", 1);
    let seeds: Vec<u64> = (first..first + env("LIFE_COUNT", 12)).collect();
    crate::app::buttons::each(&seeds, |&seed| {
        let dir = std::env::temp_dir().join(format!("mindfrei-leben-{seed}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir(&dir).unwrap();
        let mut l = Life { a: crate::app::headless::app(Map::new("Plan")), dir: dir.clone(), eye: Default::default(), ctx: Default::default(), x: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, said: vec![format!("Startwert {seed}")], foreign: vec![] };
        for i in 0..150 {
            l.step(i);
            l.check();
        }
        std::fs::remove_dir_all(dir).unwrap();
        vec![]
    });
}
