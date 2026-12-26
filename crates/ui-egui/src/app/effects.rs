//! Schreibt für jede Schaltfläche auf, was ihr Klick in Map, Einstellungen und Oberfläche
//! geändert hat. `every_button` und `every_surface` prüfen nur, dass überhaupt etwas geschieht;
//! hier lässt sich nachlesen, ob es das Richtige ist:
//! `EFFECTS=/tmp/wirkung cargo test --release -p mindfrei-ui-egui effects_report -- --ignored`
//! schreibt je Ausgangslage (ein Punkt, mehrere, Mitte, …) eine Datei „Ort › Schaltfläche“ mit der
//! Änderung, bei Ausgegrautem mit dem Grund. `EFFECTS_ONLY=Start,Blatt - Papierformat` beschränkt
//! auf Dateien, deren Name das enthält; `EFFECTS_MENU=400` klickt auch in großen Menüs jeden Eintrag an.

use super::buttons::{Probe, Target};
use super::*;
use std::collections::BTreeMap;

pub(super) type Snapshot = BTreeMap<String, String>;
pub(super) type State = (&'static str, fn(&mut Mindfrei));

/// Ausgangslagen fürs Menüband
pub(super) const STATES: &[State] = &[
    ("ein Punkt", |_| {}),
    ("mehrere", |a| a.multi = [4, 6].into_iter().collect()),
    ("Mitte", |a| a.s.sel = 0),
    ("Aufgabe", |a| a.s.sel = 5),
    ("nichts", |a| a.deselected = Some(a.s.sel)),
    ("Blatt", |a| {
        a.run("paper.A4");
    }),
];

fn flatten(at: &str, v: &serde_json::Value, out: &mut Snapshot) {
    match v {
        serde_json::Value::Object(o) => o.iter().for_each(|(k, v)| flatten(&format!("{at}.{k}"), v, out)),
        serde_json::Value::Array(a) if a.iter().any(|x| x.is_object()) => a.iter().enumerate().for_each(|(i, v)| flatten(&format!("{at}[{i}]"), v, out)),
        serde_json::Value::Null => {}
        _ => {
            let full = v.to_string();
            let mut s: String = full.chars().take(160).collect();
            // auch eine Änderung weiter hinten soll auffallen
            if s.len() < full.len() {
                s += &format!(" … {:016x}", egui::Id::unique(&full).value());
            }
            out.insert(at.to_string(), s);
        }
    }
}

/// Alles, was ein Klick ändern kann, als Liste „Stelle → Wert“.
pub(super) fn snapshot(a: &Mindfrei) -> Snapshot {
    let mut out = Snapshot::new();
    let mut map = json!(a.s.map);
    let nodes = map.as_object_mut().and_then(|m| m.remove("nodes")).unwrap_or_default();
    flatten("map", &map, &mut out);
    for (i, n) in nodes.as_array().into_iter().flatten().enumerate() {
        if n["alive"] != json!(false) {
            flatten(&format!("#{i}"), n, &mut out);
        }
    }
    flatten("einst", &json!(a.current_settings()), &mut out);
    let mut multi: Vec<_> = a.multi.iter().collect();
    multi.sort();
    for (k, v) in [
        ("auswahl", format!("{} {multi:?}", a.s.sel)),
        ("beziehung", format!("{:?}", a.sel_arrow)),
        ("nichts gewählt", a.nothing_selected().to_string()),
        ("ansicht", ["Map", "Gliederung", "Gantt", "Brainstorming", "Kanban"][a.view as usize].into()),
        ("fokus", format!("{:?}", a.view_root)),
        ("zoom", format!("{:.2}", a.zoom)),
        ("lage", format!("{:.0} {:.0}", a.pan.x, a.pan.y)),
        ("register", format!("{} {}", ribbon::tab_label(a.ribbon_tab), a.ribbon_collapsed)),
        ("datei", a.backstage.map_or(String::new(), |b| format!("Seite {}", b as usize))),
        ("schreiben", a.edit.as_ref().map_or(String::new(), |e| format!("{} {}", e.id, e.text))),
        ("status", a.status.clone()),
        ("hinweis", a.notice.as_ref().map_or(String::new(), |n| format!("{} {}", n.head, n.why))),
        ("verlauf", a.s.undo.len().to_string()),
        ("dialog", a.details.is_some().to_string()),
        ("fenster", format!("{} {}", a.modal_open(), a.tools.open())),
        ("suchen", format!("{:?} {:?}", a.search, a.replace)),
        ("befehlssuche", a.palette.is_some().to_string()),
        ("präsentation", format!("{:?} {}", a.present, a.present_traverse)),
        ("zen", a.zen.to_string()),
        ("beziehung von", format!("{:?}", a.link_from)),
        ("link von", format!("{:?}", a.link_pick)),
        ("pinsel", format!("{:?} {}", a.painter_from, a.painter_sticky)),
        ("tabelle", format!("{} {} {:?}", a.tbl.dlg.is_some(), a.tbl.gridlines, a.tbl.cur.as_ref().map(|c| (c.anchor, c.head, c.edit.is_some())))),
        ("farbfenster", a.color_dlg.is_some().to_string()),
        ("raster", a.grid_tools.to_string()),
        ("normblatt", a.sheet_dlg.is_some().to_string()),
        ("feld", format!("{:?} {}", a.tb_sel, a.tb_edit.is_some())),
        ("folienleiste", a.slides.open.to_string()),
        ("hilfe", format!("{} {} {} {:?}", a.manual.open, a.show_help, a.show_about, a.missing)),
        ("rückfrage", format!("{} {:?}", a.confirm, a.pending)),
        ("kennwort", a.password_dlg.is_some().to_string()),
        ("zuschneiden", a.img_crop.is_some().to_string()),
        ("formel", a.formula_edit.is_some().to_string()),
        ("aufnahme", a.s.recorder.is_some().to_string()),
        ("leiste links", format!("{:?}", a.results_open())),
        ("kommentare", format!("{} {:?} {:?} {:?}", a.review.comments, a.review.filter, a.review.balloon, a.review.comment)),
        ("änderungen", format!("{} {:?} {:?} {}", a.review.changes, a.review.markup, a.review.change, a.s.map.tracking())),
        ("export", format!("{:?} {} {} {}", a.export_choice.view.map(|v| v as usize), a.export_image, a.export_doc, a.export_choice.on_sheet)),
        ("einstellungsseite", (a.opt_cat as usize).to_string()),
    ] {
        out.insert(k.into(), v);
    }
    out
}

pub(super) fn diff(a: &Snapshot, b: &Snapshot) -> String {
    let mut out = Vec::new();
    for k in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
        match (a.get(k), b.get(k)) {
            (Some(x), Some(y)) if x != y => out.push(format!("{k}: {x} → {y}")),
            (Some(x), None) => out.push(format!("{k}: {x} → –")),
            (None, Some(y)) => out.push(format!("{k}: – → {y}")),
            _ => {}
        }
    }
    let more = out.len().saturating_sub(14);
    out.truncate(14);
    if more > 0 {
        out.push(format!("… und {more} weitere"));
    }
    out.join(" ; ")
}

/// Fenster sammeln Angaben und wenden sie erst mit ihrer Hauptschaltfläche an: Was bewirkt sie jetzt?
fn confirm(p: &mut Probe, before: &Snapshot) -> String {
    let (_, texts) = p.frames(vec![], 1);
    let mut ok = texts.iter().filter(|(_, s)| ["OK", "Übernehmen", "Speichern", "Einfügen", "Sortieren", "Ersetzen"].contains(&s.as_str())).map(|(r, _)| r.center());
    let ts = p.targets();
    let Some(at) = ok.rfind(|at| buttons::topmost(&ts, *at).is_some_and(|t| t.layer.order != egui::Order::Background)) else { return String::new() };
    p.click(at);
    p.frames(vec![], 3);
    let asked = native::take_requests();
    let d = diff(before, &snapshot(&p.app));
    format!(", dann bestätigt: {}{}", if d.is_empty() { "nichts" } else { &d }, if asked.is_empty() { String::new() } else { format!(" ; Dateifenster {asked:?}") })
}

/// Klickt den Weg `path`; Name, Wirkung des letzten Klicks und was sich dabei geöffnet hat.
fn click_path(start: &dyn Fn() -> Probe, path: &[Pos2]) -> (String, String, Vec<Target>) {
    let mut p = start();
    let mut name = String::new();
    let mut last = (String::new(), Vec::new());
    for (step, &at) in path.iter().enumerate() {
        let base = p.still();
        let (_, texts) = p.frames(vec![], 1);
        let ts = p.all_targets();
        let Some(t) = buttons::topmost(&ts, at) else {
            return (format!("{name} › (steht woanders)"), String::new(), vec![]);
        };
        let n = p.name_of(&t, &texts);
        name = if name.is_empty() { n } else { format!("{name} › {n}") };
        let layers: std::collections::HashSet<egui::LayerId> = ts.iter().map(|t| t.layer).collect();
        if step == 0 {
            p.app.notice = None;
        }
        let before = snapshot(&p.app);
        p.outside.clear();
        native::take_requests();
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            p.click(at);
            p.frames(vec![], 3);
        }));
        if run.is_err() {
            return (name, "ABSTURZ".into(), vec![]);
        }
        let mut d = diff(&before, &snapshot(&p.app));
        if t.grey {
            d = format!("grau: {}", p.app.notice.as_ref().map_or(d, |n| n.why.clone()));
        }
        let asked = native::take_requests();
        if !asked.is_empty() {
            d.push_str(&format!(" ; Dateifenster {asked:?}"));
        }
        if !p.outside.is_empty() {
            d.push_str(&format!(" ; außerhalb {}", p.outside.join(", ").chars().take(160).collect::<String>()));
        }
        let looks = p.still() != base;
        p.frames(vec![], 1);
        let popups: Vec<Target> = p.all_targets().into_iter().filter(|t| !layers.contains(&t.layer)).collect();
        if d.is_empty() {
            d = if !popups.is_empty() { "öffnet Menü".into() } else if looks { format!("nur Bild{}", confirm(&mut p, &before)) } else { "NICHTS".into() };
        }
        last = (d, popups);
    }
    (name, last.0, last.1)
}

#[test]
#[ignore = "lang: schreibt die Wirkung jeder Schaltfläche in Dateien (EFFECTS=Ordner)"]
fn effects_report() {
    let Some(dir) = std::env::var_os("EFFECTS").map(PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("EFFECTS_ONLY").unwrap_or_default();
    let limit = std::env::var("EFFECTS_MENU").ok().and_then(|v| v.parse().ok()).unwrap_or(80);
    let wanted = |n: &str| only.is_empty() || only.split(',').any(|o| n.contains(o));
    type Start = Box<dyn Fn() -> Probe + Sync>;
    let mut jobs: Vec<(String, String, Start)> = Vec::new();
    for tab in buttons::all_tabs() {
        for &(state, setup) in STATES {
            jobs.push((state.into(), ribbon::tab_label(tab).into(), Box::new(move || {
                let mut p = Probe::new(tab);
                setup(&mut p.app);
                p.frames(vec![], 3);
                p
            })));
        }
    }
    for &(name, setup) in surfaces::SURFACES {
        jobs.push(("Flächen".into(), name.into(), Box::new(move || surfaces::start(setup))));
    }
    jobs.retain(|(s, n, _)| wanted(&format!("{s} - {n}")));
    let key = |t: &Target| (t.rect.min.x as i32, t.rect.min.y as i32, t.rect.max.x as i32);
    let shared: std::collections::HashSet<_> = {
        let mut p = Probe::new(0);
        p.still();
        p.frames(vec![], 1);
        p.targets().iter().map(key).collect()
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()).min(4) {
            s.spawn(|| while let Some((state, place, start)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let mut text = String::new();
                let mut p = start();
                p.still();
                p.frames(vec![], 1);
                // was auf jedem Register steht, nur einmal; im Bereich „Datei“ wirkt die Titelleiste anders
                let once = place == "Start" || p.app.backstage.is_some();
                for t in p.all_targets().iter().filter(|t| once || !shared.contains(&key(t))) {
                    let at = t.rect.center();
                    let (name, effect, popups) = click_path(start.as_ref(), &[at]);
                    text.push_str(&format!("{name}\n    {effect}\n"));
                    if popups.len() < limit {
                        for q in &popups {
                            let (name, effect, _) = click_path(start.as_ref(), &[at, q.rect.center()]);
                            text.push_str(&format!("{name}\n    {effect}\n"));
                        }
                    }
                }
                let file = format!("{state} - {place}.txt").replace(['/', '\\'], "_");
                std::fs::write(dir.join(file), text).unwrap();
            });
        }
    });
}
