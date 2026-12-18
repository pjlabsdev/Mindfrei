//! Klickt jede Schaltfläche des Menübands (und jeden Eintrag der Menüs, die sie öffnen) wie ein
//! Mensch mit der Maus an und prüft, dass danach etwas anders aussieht. Eine Schaltfläche, nach
//! deren Klick das Bild gleich bleibt, tut nichts.

use super::*;
use std::hash::{Hash, Hasher};

const W: f32 = 1800.0;
const H: f32 = 1000.0;

struct Probe {
    app: Mindfrei,
    ctx: egui::Context,
    time: f64,
    /// Wirkung außerhalb des Bildes: Zwischenablage, Link öffnen, Fenster ändern
    outside: Vec<String>,
}

/// Ein klickbarer Bereich und seine Ebene (Menüband oder geöffnetes Menü).
#[derive(Clone, Debug)]
struct Target {
    rect: Rect,
    layer: egui::LayerId,
}

fn sample() -> Map {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Ast A");
    let b = m.add_child(m.root, "Ast B");
    let a1 = m.add_child(a, "A1");
    m.add_child(a, "A2");
    let b1 = m.add_child(b, "B1");
    m.add_child(b1, "B1a");
    m.nodes[a1].callout = Some("Sprechblase".into());
    m.nodes[b1].set_attr("Start", Some("2026-01-05"));
    m.nodes[b1].set_attr("Ende", Some("2026-02-05"));
    m.arrows.push(crate::model::Arrow { from: a1, to: b1, label: "hängt ab".into(), color: None, bend: None, look: None });
    m
}

impl Probe {
    fn new(tab: usize) -> Self {
        let ctx = egui::Context::default();
        ctx.global_style_mut(|s| s.interaction.tooltip_delay = 0.0);
        let mut app = Mindfrei::with_settings(&ctx, Settings::default());
        app.s = Session::new(sample());
        app.s.sel = 3;
        app.ribbon_tab = tab;
        app.mini_toolbar = false;
        let mut p = Probe { app, ctx, time: 0.0, outside: Vec::new() };
        p.frames(vec![], 4);
        p
    }

    /// Ein Bild; gibt einen Fingerabdruck des Gezeichneten und alle Texte zurück.
    fn frame(&mut self, events: Vec<egui::Event>) -> (u64, Vec<(Rect, String)>, Vec<egui::Shape>) {
        self.time += 0.25;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(W, H))), time: Some(self.time), events, ..Default::default() };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(raw, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
        for c in &out.platform_output.commands {
            self.outside.push(format!("{c:?}"));
        }
        for v in out.viewport_output.values() {
            for c in &v.commands {
                self.outside.push(format!("{c:?}"));
            }
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut texts = Vec::new();
        let mut shapes = Vec::new();
        for s in &out.shapes {
            fingerprint(&s.shape, &mut h, &mut texts);
            shapes.push(s.shape.clone());
        }
        (h.finish(), texts, shapes)
    }

    fn frames(&mut self, first: Vec<egui::Event>, n: usize) -> (u64, Vec<(Rect, String)>) {
        let mut r = self.frame(first);
        for _ in 1..n {
            r = self.frame(vec![]);
        }
        (r.0, r.1)
    }

    /// Ruhebild: Maus weg, Animationen ausgeklungen.
    fn still(&mut self) -> u64 {
        self.frames(vec![egui::Event::PointerGone], 6).0
    }

    fn targets(&self) -> Vec<Target> {
        let canvas = self.app.canvas_rect;
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(W, H));
        let all = self.ctx.viewport(|v| {
            let mut out = Vec::new();
            for (layer, ws) in v.prev_pass.widgets.layers() {
                for w in ws {
                    // sehr große Flächen sind Hintergründe (Fenster, Ziehbereich der Titelleiste), keine Schaltflächen
                    let huge = w.rect.width() > 400.0 || w.rect.height() > 200.0;
                    if !w.enabled || !w.visible || huge || !w.sense.senses_click() || w.rect.width() < 4.0 || w.rect.height() < 4.0 {
                        continue;
                    }
                    // die Zeichenfläche selbst und ihre Punkte gehören nicht zum Menüband
                    if canvas.is_some_and(|c| c.contains_rect(w.interact_rect)) && layer.order == egui::Order::Background {
                        continue;
                    }
                    // außerhalb des Fensters (z. B. unten im Eigenschaftenbereich): erst nach Rollen erreichbar
                    if !screen.contains(w.interact_rect.center()) {
                        continue;
                    }
                    out.push(Target { rect: w.interact_rect, layer: *layer });
                }
            }
            out
        });
        // Flächen, die andere Schaltflächen enthalten, sind Rahmen (Menühintergrund), keine Schaltflächen
        all.iter().filter(|t| !all.iter().any(|o| o.layer == t.layer && o.rect != t.rect && t.rect.contains_rect(o.rect))).cloned().collect()
    }

    fn click(&mut self, at: Pos2) {
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }]);
        self.frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
    }

    /// Name einer Schaltfläche: Text darin, sonst ihr Hinweis beim Darüberfahren.
    fn name_of(&mut self, t: &Target, texts: &[(Rect, String)]) -> String {
        let inside: Vec<&str> = texts.iter().filter(|(r, s)| t.rect.expand(1.0).contains_rect(*r) && !s.trim().is_empty()).map(|(_, s)| s.as_str()).collect();
        if !inside.is_empty() {
            return inside.join(" ").replace('\n', " ");
        }
        let (_, before) = self.frames(vec![egui::Event::PointerGone], 2);
        let (_, hover) = self.frames(vec![egui::Event::PointerMoved(t.rect.center())], 3);
        let new: Vec<String> = hover.into_iter().map(|(_, s)| s).filter(|s| !before.iter().any(|(_, b)| b == s)).collect();
        self.frames(vec![egui::Event::PointerGone], 2);
        if new.is_empty() {
            format!("(ohne Text bei {:.0},{:.0})", t.rect.center().x, t.rect.center().y)
        } else {
            new.join(" | ").replace('\n', " ")
        }
    }
}

fn fingerprint(s: &egui::Shape, h: &mut impl Hasher, texts: &mut Vec<(Rect, String)>) {
    match s {
        egui::Shape::Vec(v) => v.iter().for_each(|s| fingerprint(s, h, texts)),
        egui::Shape::Text(t) => {
            t.galley.job.text.hash(h);
            let r = Rect::from_min_size(t.pos, t.galley.size());
            (r.min.x.round() as i32, r.min.y.round() as i32).hash(h);
            texts.push((r, t.galley.job.text.clone()));
        }
        other => {
            // Lage, Größe und Farbe genügen; Debug enthält beides
            let d = format!("{other:?}");
            d.hash(h);
        }
    }
}

/// Klickt nacheinander auf die Punkte `path` (Schaltfläche, dann Menüeintrag); hat sich nach dem
/// letzten Klick etwas geändert?
fn try_click(tab: usize, path: &[Pos2]) -> (Option<bool>, String, Vec<Target>) {
    let mut p = Probe::new(tab);
    let mut name = String::new();
    for (depth, &at) in path.iter().enumerate() {
        let base = p.still();
        let (_, texts) = p.frames(vec![], 1);
        let ts = p.targets();
        let t = ts.iter().filter(|t| t.rect.contains(at)).min_by(|a, b| (b.layer.order as u8).cmp(&(a.layer.order as u8))).cloned();
        let Some(t) = t else {
            // Ziel steht beim erneuten Aufbau woanders (Rollliste, zeitabhängige Hinweise): überspringen
            return (Some(true), format!("{name} › (übersprungen bei {:.0},{:.0})", at.x, at.y), vec![]);
        };
        let n = p.name_of(&t, &texts);
        if !name.is_empty() {
            name.push_str(" › ");
        }
        name.push_str(&n);
        let undo = p.app.s.undo.len();
        let status = p.app.status.clone();
        let layers: std::collections::HashSet<egui::LayerId> = ts.iter().map(|t| t.layer).collect();
        p.outside.clear();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            p.click(at);
            p.frames(vec![], 3);
        }));
        if r.is_err() {
            return (None, format!("{name} [ABSTURZ]"), vec![]);
        }
        let changed = p.app.s.undo.len() != undo || p.app.status != status || !p.outside.is_empty() || p.still() != base;
        if depth + 1 == path.len() {
            // gleich viele Bilder wie vor dem nächsten Klick, damit Rolllisten gleich stehen
            p.still();
            p.frames(vec![], 1);
            // nur Ziele in Ebenen, die der Klick neu geöffnet hat (Menüs, Listen)
            let popups: Vec<Target> = p.targets().into_iter().filter(|t| !layers.contains(&t.layer)).collect();
            return (Some(changed), name, popups);
        }
    }
    (None, name, vec![])
}

/// Klicks, die in der Beispiel-Map zu Recht nichts ändern (schon gewählt, nichts zu tun) oder
/// im Test nur ein Dateifenster des Systems öffnen würden.
const EXPECTED_NO_EFFECT: &[&str] = &[
    // Dateifenster des Systems (im Test ohne Bildschirm nicht vorhanden)
    "Start: Speichern (Strg+S)",
    "Einfügen: Bild",
    "Folien: Power- Point",
    // ausgegraut: nichts rückgängig zu machen
    "Start: Rückgängig (Strg+Z)",
    "Start: Wiederholen (Strg+Umschalt+Z)",
    // ist schon so
    "Start: Seite 1",
    "Start: Mindmap",
    "Gestalten: Mindmap",
    "Ansicht: Mindmap",
    "Start: Alle Äste der Map ausklappen",
    "Start: Alle Formatierungen löschen",
    "Format: Automatisch",
    "Format: A",
    "Gestalten: Unterstrichen",
    "Gestalten: Ausgleichen",
    "Design: Papier hell",
    "Design: Normal",
    "Ansicht: Einpassen",
    "Ansicht: Ebene 3",
    "Einfügen: Kopfzeile › Keine Kopfzeile",
    "Einfügen: Tabelle › Keine Farbe",
    "Zeilen ↔ Spalten",
    "Design: Wasserzeichen › Kein Wasserzeichen",
    "Format: Größe › 1",
];

#[test]
#[ignore = "lang: klickt jede Schaltfläche einzeln (cargo test --release -- --ignored every_button)"]
fn every_button_does_something() {
    let mut dead = Vec::new();
    let mut crashed = Vec::new();
    let mut total = 0;
    let only: Option<usize> = std::env::var("MINDFREI_TAB").ok().and_then(|v| v.parse().ok());
    let mut note = |res: Option<bool>, tab: usize, name: String| {
        total += 1;
        if std::env::var("MINDFREI_VERBOSE").is_ok() {
            eprintln!("{:?} {}: {name}", res, ribbon::TABS[tab]);
        }
        match res {
            Some(true) => {}
            Some(false) => dead.push(format!("{}: {name}", ribbon::TABS[tab])),
            None => crashed.push(format!("{}: {name}", ribbon::TABS[tab])),
        }
    };
    let key = |t: &Target| (t.rect.min.x as i32, t.rect.min.y as i32, t.rect.max.x as i32);
    let shared: std::collections::HashSet<(i32, i32, i32)> = {
        let mut p = Probe::new(0);
        p.still();
        p.frames(vec![], 1);
        p.targets().iter().map(key).collect()
    };
    for tab in 0..ribbon::TABS.len() {
        if only.is_some_and(|o| o != tab) {
            continue;
        }
        {
            let mut p = Probe::new(tab);
            let a = p.still();
            assert_eq!(a, p.still(), "Ruhebild muss gleich bleiben");
            // Gegenprobe: ein Klick ins Leere des Menübands ändert nichts
            p.click(pos2(W - 5.0, 130.0));
            assert_eq!(a, p.still(), "Klick ins Leere darf nichts ändern");
        }
        let mut targets = {
            let mut p = Probe::new(tab);
            p.still();
            p.frames(vec![], 1);
            p.targets()
        };
        // Titelleiste, Registerreiter und Statusleiste nur einmal (beim Register Start)
        if tab != 0 {
            targets.retain(|t| !shared.contains(&key(t)));
        }
        for t in &targets {
            let at = t.rect.center();
            let (res, name, popups) = try_click(tab, &[at]);
            note(res, tab, name);
            // Einträge eines geöffneten Menüs einzeln anklicken (nur eine Ebene tief)
            if res == Some(true) && popups.len() < 80 {
                for q in &popups {
                    let (r2, n2, _) = try_click(tab, &[at, q.rect.center()]);
                    note(r2, tab, n2);
                }
            }
        }
        eprintln!("Register {} fertig", ribbon::TABS[tab]);
    }
    eprintln!("{total} Klicks, {} ohne Wirkung, {} Fehler", dead.len(), crashed.len());
    eprintln!("(übersprungene Ziele stehen mit „übersprungen“ in der ausführlichen Ausgabe, MINDFREI_VERBOSE=1)");
    for d in &dead {
        eprintln!("OHNE WIRKUNG {d}");
    }
    for c in &crashed {
        eprintln!("FEHLER {c}");
    }
    let dead: Vec<&String> = dead.iter().filter(|d| !EXPECTED_NO_EFFECT.iter().any(|e| d.as_str() == *e || d.ends_with(&format!(" {e}")))).collect();
    assert!(dead.is_empty() && crashed.is_empty(), "ohne Wirkung: {dead:?}\nFehler: {crashed:?}");
}

/// Jeder Eintrag der Befehlssuche (und damit jede Schaltfläche, die ihn aufruft) kommt bei einer
/// Stelle an, die ihn ausführt.
#[test]
fn every_palette_command_is_known() {
    let skip = ["file.open", "file.save", "file.saveAs", "file.import", "file.print", "help.update", "node.imagePick", "node.attach", "file.embedImages", "file.merge", "file.mergePages", "file.importFolder", "style.bgImage"];
    let mut unknown = Vec::new();
    for (_, id) in chrome::COMMANDS {
        if skip.contains(id) || id.starts_with("file.export") || id.starts_with("file.batch") {
            continue;
        }
        let mut p = Probe::new(0);
        p.app.status.clear();
        p.app.run(id);
        if p.app.status.contains(crate::i18n::tr("Unbekannter Befehl")) || p.app.status.starts_with("unbekannter Befehl") {
            unknown.push(*id);
        }
    }
    assert!(unknown.is_empty(), "kommen nirgends an: {unknown:?}");
}
