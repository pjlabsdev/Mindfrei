//! Klickt mit eingeschaltetem Protokoll alles an, was die App zu bieten hat, und vergleicht das
//! Protokoll mit dem, was wirklich geschah: Steht der Klick mit Namen da? Stimmt „nichts ausgelöst“?
//! Bleibt draußen, was in der Mindmap steht?
//! `cargo test --release -p mindfrei-ui-egui the_log_tells_the_truth -- --ignored --nocapture`,
//! mit `SURFACE=Gantt,Einstellungen` nur auf diesen Flächen.

use super::super::super::buttons::{self, Probe, Target};
use super::super::*;

const SECRET: &str = "Geheimsache";

/// Schreibt überall in die Map, wohin jemand schreiben kann, denselben Text.
fn fill(p: &mut Probe) {
    let map = &mut p.app.s.map;
    for (i, n) in map.nodes.iter_mut().enumerate().filter(|(_, n)| n.alive) {
        n.text = format!("{SECRET} {i}");
        for t in [&mut n.callout, &mut n.summary].into_iter().flatten() {
            *t = SECRET.into();
        }
        if !n.note.is_empty() {
            n.note = SECRET.into();
        }
        for (_, v) in n.attributes.iter_mut().filter(|a| [crate::model::COMMENT, crate::model::TASK_OWNER].contains(&a.0.as_str())) {
            *v = v.rsplit_once(": ").map_or(SECRET.to_string(), |(who, _)| format!("{who}: {SECRET}"));
        }
        n.table.iter_mut().flatten().flatten().for_each(|c| *c = SECRET.into());
    }
    for a in &mut map.arrows {
        a.label = SECRET.into();
    }
    p.frames(vec![], 3);
}

type Start = Box<dyn Fn() -> Probe + Sync>;

fn start(from: &Start) -> Probe {
    let mut p = from();
    p.app.beh.dev = DevOptions { on: true, ..Default::default() };
    fill(&mut p);
    p.app.s.dirty = false;
    p.still();
    p
}

/// Klickt auf `path` und sagt, was am Protokoll des letzten Klicks nicht stimmt.
fn check(from: &Start, path: &[Pos2]) -> (Vec<String>, Vec<Target>) {
    let mut p = start(from);
    let mut name = String::new();
    for (step, &at) in path.iter().enumerate() {
        let base = p.still();
        let (_, texts) = p.frames(vec![], 1);
        let all = p.all_targets();
        let Some(t) = buttons::topmost(&all, at) else { return Default::default() };
        // der Name, wie ihn ein Mensch sieht, ohne die Texte der Map
        name = [name, p.name_of(&t, &texts)].iter().filter(|n| !n.is_empty()).cloned().collect::<Vec<_>>().join(" › ");
        p.still();
        // ein Hinweis verschwindet inzwischen von selbst
        if buttons::topmost(&p.all_targets(), at).is_none_or(|now| now.rect != t.rect) {
            return Default::default();
        }
        let (map, steps, status) = (p.app.s.map.clone(), p.app.s.undo.len(), p.app.status.clone());
        p.app.notice = None;
        p.outside.clear();
        native::take_requests();
        let layers: std::collections::HashSet<egui::LayerId> = all.iter().map(|t| t.layer).collect();
        let from = devlog::last_seq();
        p.click(at);
        p.frames(vec![], 8);
        if step + 1 < path.len() {
            continue;
        }
        // Klicks im Protokoll selbst und auf seinen Schalter stehen nicht darin
        if !devlog::on() || p.app.dev.win.open {
            return Default::default();
        }
        let lines = devlog::entries(from);
        let asked = !native::take_requests().is_empty();
        let changed = asked || p.app.s.undo.len() != steps || p.app.s.map != map || p.app.status != status || !p.outside.is_empty() || p.still() != base;
        let (popups, _) = (p.all_targets().into_iter().filter(|t| !layers.contains(&t.layer)).collect(), p.frames(vec![], 1));
        let mut bad = Vec::new();
        let clicks: Vec<_> = lines.iter().filter(|e| e.kind == Kind::Click).collect();
        match clicks.as_slice() {
            [c] if c.text.contains("ohne Namen") || c.text.starts_with("Leere Stelle") => bad.push(format!("OHNE NAMEN: {}", c.text)),
            [_] => {}
            _ => bad.push(format!("{} KLICKS", clicks.len())),
        }
        let nothing = lines.iter().any(|e| e.kind == Kind::Blocked && e.text.contains("nichts Messbares"));
        let told = lines.iter().filter(|e| matches!(e.kind, Kind::Command | Kind::Effect | Kind::Blocked | Kind::Message | Kind::Window | Kind::Error) && !e.text.contains("nichts Messbares") && e.level != Level::Debug);
        let (effect, idle) = (told.clone().next().is_some(), told.clone().all(|e| e.text.contains("Map unverändert")));
        if nothing && changed {
            bad.push("FALSCHER ALARM".into());
        }
        // sie zeigen ihre Wirkung selbst: Schreibmarke, Häkchen, markierter Text
        let own = |c: &str| ["Eingabefeld", "Text", "Zahlenfeld"].iter().any(|t| c.starts_with(t)) || c.contains("(an)") || c.contains("(aus)");
        if changed && !nothing && !effect && !clicks.iter().any(|c| own(&c.text)) {
            bad.push("WIRKUNG FEHLT".into());
        }
        if effect && !idle && !changed && !t.grey {
            bad.push("WIRKUNG OHNE BILD".into());
        }
        bad.extend(lines.iter().filter(|e| e.text.contains(SECRET)).map(|e| format!("VERRÄT: {}", e.line())));
        if std::env::var_os("LOG").is_some() || !bad.is_empty() {
            let log = lines.iter().map(|e| format!("\n      {} {} {}", e.level.name(), e.kind.name(), e.text.chars().take(220).collect::<String>())).collect::<String>();
            return (vec![format!("{name}\n   {}{log}", bad.join("\n   "))], popups);
        }
        return (vec![], popups);
    }
    Default::default()
}

#[test]
#[ignore = "lang: klickt alles an und vergleicht das Protokoll mit der Wirkung"]
fn the_log_tells_the_truth() {
    let only = std::env::var("SURFACE").unwrap_or_default();
    let mut jobs: Vec<(String, Start)> = Vec::new();
    jobs.extend(surfaces::SURFACES.iter().map(|&(n, f)| (n.to_string(), Box::new(move || surfaces::start(f)) as Start)));
    jobs.extend(buttons::all_tabs().map(|t| (format!("Register {}", ribbon::tab_label(t)), Box::new(move || Probe::new(t)) as Start)));
    jobs.retain(|(n, _)| only.is_empty() || only.split(',').any(|o| n.contains(o)));
    let key = |t: &Target| (t.rect.min.x as i32, t.rect.min.y as i32, t.rect.max.x as i32);
    let shared: std::collections::HashSet<_> = start(&(Box::new(|| Probe::new(0)) as Start)).all_targets().iter().map(key).collect();
    let bad = buttons::each(&jobs, |(place, from)| {
        let t0 = std::time::Instant::now();
        let p = start(from);
        let once = place == "Register Start" || p.app.backstage.is_some();
        let targets: Vec<Target> = p.all_targets().into_iter().filter(|t| once || !shared.contains(&key(t))).collect();
        let (mut out, mut clicks) = (Vec::new(), 0);
        let mut note = |path: &[Pos2]| {
            clicks += 1;
            let (found, popups) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(from, path))).unwrap_or_else(|_| (vec![format!("ABSTURZ bei {path:?}")], vec![]));
            for f in found {
                eprintln!("{place}: {f}");
                out.push(format!("{place}: {f}"));
            }
            popups
        };
        for t in &targets {
            let at = t.rect.center();
            for q in note(&[at]).iter().take(40) {
                note(&[at, q.rect.center()]);
            }
        }
        eprintln!("{place}: {} Ziele, {clicks} Klicks, {:.0} s", targets.len(), t0.elapsed().as_secs_f32());
        out
    });
    assert!(bad.is_empty(), "{} Klicks stehen falsch im Protokoll", bad.len());
}
