//! Mehrere Rechner und ein nachgestellter Cloud-Dienst: Jeder hat seinen Ordner, abgeglichen wird
//! irgendwann, und wer zu spät kommt, bekommt eine Konfliktkopie.

use super::tests::*;
use super::*;
use crate::engine::Session;
use serde_json::json;
use std::collections::BTreeMap;

/// Wie ein Dienst mit zwei Fassungen derselben Datei umgeht.
#[derive(Clone, Copy, Debug)]
struct Service {
    /// Name der Konfliktkopie: Name des Rechners und eine laufende Nummer
    copy: fn(&str, usize) -> String,
    /// Kommt die Kopie auch zu den anderen? Nextcloud lässt sie auf dem eigenen Rechner.
    shares_copies: bool,
    /// Der Name verrät die Konfliktkopie. „Messe 2.mm“ könnte auch eine gewollte Kopie sein.
    telling: bool,
}

const SERVICES: [Service; 5] = [
    // OneDrive
    Service { copy: |pc, _| format!("Messe-{pc}.mm"), shares_copies: true, telling: true },
    // Dropbox
    Service { copy: |pc, n| format!("Messe ({pc}'s conflicted copy 2026-12-26 {n}).mm"), shares_copies: true, telling: true },
    // Nextcloud
    Service { copy: |_, n| format!("Messe (conflicted copy 2026-12-26 1200{n:02}).mm"), shares_copies: false, telling: true },
    // iCloud Drive
    Service { copy: |_, n| format!("Messe {}.mm", n + 2), shares_copies: true, telling: false },
    // Syncthing
    Service { copy: |pc, n| format!("Messe.sync-conflict-20261226-1200{n:02}-{pc}.mm"), shares_copies: true, telling: true },
];

/// `CLOUD_COUNT=500` für einen langen Lauf.
fn setting(or: u64) -> u64 {
    std::env::var("CLOUD_COUNT").ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

type Files = BTreeMap<String, Vec<u8>>;

struct Pc {
    name: &'static str,
    dir: Dir,
    /// Stand beim letzten Abgleich
    base: Files,
    s: Session,
    /// bleiben auf diesem Rechner
    private: HashSet<String>,
}

impl Pc {
    fn files(&self) -> Files {
        let all = std::fs::read_dir(&self.dir.0).unwrap().flatten().filter(|e| e.path().is_file());
        all.map(|e| (e.file_name().to_string_lossy().to_string(), std::fs::read(e.path()).unwrap())).collect()
    }

    /// Gleicht den Ordner mit der Cloud ab.
    fn sync(&mut self, cloud: &mut Files, how: Service, copies: &mut usize) {
        let here = self.files();
        let names: Vec<String> = here.keys().chain(cloud.keys()).chain(self.base.keys()).cloned().collect::<HashSet<_>>().into_iter().collect();
        for n in names {
            let (h, c, b) = (here.get(&n).cloned(), cloud.get(&n).cloned(), self.base.get(&n).cloned());
            if self.private.contains(&n) || h == c && h == b {
                continue;
            }
            let path = self.dir.0.join(&n);
            let agreed = match (&h, &c) {
                (h, c) if h == c => c.clone(),
                // nur hier geändert: hochladen
                (h, c) if *c == b => {
                    match h {
                        Some(h) => _ = cloud.insert(n.clone(), h.clone()),
                        None => _ = cloud.remove(&n),
                    }
                    h.clone()
                }
                // nur dort geändert, oder hier gelöscht und dort geändert: herunterladen
                (h, Some(c)) if *h == b || h.is_none() => {
                    std::fs::write(&path, c).unwrap();
                    Some(c.clone())
                }
                // dort gelöscht
                (h, None) if *h == b => {
                    std::fs::remove_file(&path).unwrap();
                    None
                }
                (Some(h), None) => {
                    cloud.insert(n.clone(), h.clone());
                    Some(h.clone())
                }
                // beide geändert: die Fassung der Cloud gilt, die eigene wird zur Kopie
                (Some(h), Some(c)) => {
                    let mut copy = (how.copy)(self.name, *copies);
                    while here.contains_key(&copy) || cloud.contains_key(&copy) {
                        *copies += 1;
                        copy = (how.copy)(self.name, *copies).replace(".mm", &format!("-{copies}.mm"));
                    }
                    *copies += 1;
                    std::fs::write(self.dir.0.join(&copy), h).unwrap();
                    if how.shares_copies {
                        cloud.insert(copy.clone(), h.clone());
                        self.base.insert(copy, h.clone());
                    } else {
                        self.private.insert(copy);
                    }
                    std::fs::write(&path, c).unwrap();
                    Some(c.clone())
                }
                (None, _) => unreachable!(),
            };
            match agreed {
                Some(d) => _ = self.base.insert(n, d),
                None => _ = self.base.remove(&n),
            }
        }
    }

    fn save(&mut self) {
        crate::more::backup(self.s.path.as_deref().unwrap(), 50).unwrap();
        save(&mut self.s);
    }

    fn reopen(&mut self) {
        self.work();
        self.s = Session::open(self.dir.file("Messe.mm")).unwrap();
        self.s.author = self.name.into();
    }

    /// Was die App bei offener Mindmap tut: Fremdes übernehmen, selbst speichern, Kopien einarbeiten.
    fn work(&mut self) -> bool {
        let path = self.s.path.clone().unwrap();
        let mut busy = false;
        let data = std::fs::read(&path).unwrap();
        if self.s.disk_print() != Some(Session::print(&data)) {
            self.s.take_over(&data).unwrap();
            sound(&self.s.map);
            busy = true;
        }
        if self.s.dirty {
            self.save();
            busy = true;
        }
        for c in siblings(&path) {
            if self.s.has_news(&c) {
                self.s.merge_file(&c).unwrap();
                sound(&self.s.map);
                self.save();
                self.s.put_away(&c).unwrap();
                busy = true;
            } else if says_conflict(&path, &c, Some(self.name)) && self.s.is_spent(&c) {
                self.s.put_away(&c).unwrap();
                busy = true;
            }
        }
        busy
    }
}

fn office(name: &str) -> (Vec<Pc>, Files) {
    let first = Dir::new(&format!("{name}-0"));
    let (a, _) = pair(&first);
    drop(a);
    let data = std::fs::read(first.file("Messe.mm")).unwrap();
    let pcs = ["ANNA", "BEN", "CARLA"].iter().map(|pc| {
        let dir = Dir::new(&format!("{name}-{pc}"));
        std::fs::write(dir.file("Messe.mm"), &data).unwrap();
        let mut s = Session::open(dir.file("Messe.mm")).unwrap();
        s.author = (*pc).into();
        Pc { name: pc, dir, base: Files::from([("Messe.mm".into(), data.clone())]), s, private: HashSet::new() }
    });
    (pcs.collect(), Files::from([("Messe.mm".into(), data.clone())]))
}

/// Drei arbeiten gleichzeitig, der Dienst gleicht ab, wann er will. Am Ende haben alle dieselbe
/// Mindmap, nichts ist verloren, und es kehrt Ruhe ein.
#[test]
fn everyone_ends_up_with_the_same_map() {
    for (kind, how) in SERVICES.into_iter().enumerate() {
        for seed in 0..setting(20) {
            let (mut pcs, mut cloud) = office(&format!("cloud{kind}-{seed}"));
            let mut n = seed * 7919 + kind as u64 + 1;
            let mut pick = |max: usize| {
                n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                (n >> 33) as usize % max
            };
            let (mut copies, mut written) = (0, Vec::new());
            for step in 0..60 {
                let i = pick(3);
                match pick(9) {
                    // App zu und wieder auf: Was sie im Speicher hatte, ist weg
                    0 => pcs[i].reopen(),
                    1 if seed % 2 == 1 => {
                        let all = pcs[i].s.map.preorder();
                        let (at, to) = (all[pick(all.len())], all[pick(all.len())]);
                        // manches davon geht nicht, etwa das zentrale Thema zu verschieben
                        let _ = match pick(4) {
                            0 => pcs[i].s.execute("node.delete", json!({"id": at})),
                            1 => pcs[i].s.execute("edit.undo", json!({})),
                            2 => pcs[i].s.execute("node.edit", json!({"id": at, "newText": format!("Text {step}")})),
                            _ => pcs[i].s.execute("node.reparent", json!({"id": at, "parent": to})),
                        };
                    }
                    1..=4 => {
                        let all = pcs[i].s.map.preorder();
                        let at = all[pick(all.len())];
                        let t = format!("{} {step}", pcs[i].name);
                        if pick(3) == 0 {
                            run(&mut pcs[i].s, "node.set", json!({"id": at, "note": t}));
                        } else {
                            run(&mut pcs[i].s, "node.addChild", json!({"id": at, "text": t}));
                            written.push(t);
                        }
                    }
                    5 | 6 => _ = pcs[i].work(),
                    _ => pcs[i].sync(&mut cloud, how, &mut copies),
                }
            }
            let mut rounds = 0;
            loop {
                let mut busy = false;
                for p in &mut pcs {
                    p.sync(&mut cloud, how, &mut copies);
                    busy |= p.work();
                    p.sync(&mut cloud, how, &mut copies);
                }
                if !busy {
                    break;
                }
                rounds += 1;
                assert!(rounds < 15, "{how:?}, Startwert {seed}: keine Ruhe, {copies} Kopien");
            }
            // auch Notizen und alles andere, nicht nur der Baum
            let all = |s: &Session| format!("{} {:?}", outline(&s.map), s.map.preorder().iter().map(|&i| &s.map.nodes[i]).map(|n| (&n.uid, &n.note, &n.changes, &n.extra_attrs)).collect::<Vec<_>>());
            let end = all(&pcs[0].s);
            for p in &pcs {
                assert_eq!(all(&p.s), end, "Dienst {kind}, Startwert {seed}, {}", p.name);
                let texts: Vec<&str> = p.s.map.preorder().into_iter().map(|i| p.s.map.nodes[i].text.as_str()).collect();
                for t in &written {
                    let n = texts.iter().filter(|x| *x == t).count();
                    assert!(n == 1 || n == 0 && seed % 2 == 1, "Dienst {kind}, Startwert {seed}, {}: {t} {n}-mal", p.name);
                }
                let left: Vec<String> = p.files().into_keys().filter(|f| f != "Messe.mm").collect();
                assert!(left.is_empty() || !how.telling, "Dienst {kind}, Startwert {seed}, {}: {left:?}", p.name);
            }
        }
    }
}
