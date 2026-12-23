//! Klickt jede Schaltfläche des Menübands (und jeden Eintrag der Menüs, die sie öffnen) wie ein
//! Mensch mit der Maus an und prüft, dass danach etwas anders aussieht. Eine Schaltfläche, nach
//! deren Klick das Bild gleich bleibt, tut nichts. Ändert sie die Map, muss sich das auch als
//! Makro aufzeichnen und wieder abspielen lassen.

use super::*;
use std::hash::{Hash, Hasher};

const W: f32 = 1800.0;
const H: f32 = 1000.0;

pub(super) struct Probe {
    pub(super) app: Mindfrei,
    pub(super) ctx: egui::Context,
    time: f64,
    /// Sekunden von Bild zu Bild; kurz, um Bewegungen unterwegs anzusehen
    pub(super) step: f64,
    pub(super) size: Vec2,
    /// Wirkung außerhalb des Bildes: Zwischenablage, Link öffnen, Fenster ändern
    pub(super) outside: Vec<String>,
    /// das letzte Bild, für `shots.rs`
    pub(super) shapes: Vec<egui::epaint::ClippedShape>,
    pub(super) textures: shots::Textures,
}

/// Ein klickbarer Bereich und seine Ebene (Menüband oder geöffnetes Menü).
#[derive(Clone, Debug)]
pub(super) struct Target {
    pub(super) rect: Rect,
    pub(super) layer: egui::LayerId,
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
    pub(super) fn new(tab: usize) -> Self {
        let ctx = egui::Context::default();
        // ohne Update-Suche: sonst öffnet ein neueres Release im Netz ein Fenster über dem Menüband
        let mut app = Mindfrei::with_settings(&ctx, Settings { auto_update: false, behaviour: Behaviour { tip_delay: 0.0, ..Default::default() }, ..shots::settings() });
        app.s = Session::new(sample());
        if tab == 4 {
            // Register Überprüfen: ohne Kommentare sind drei Schaltflächen grau
            for (id, text) in [(3, "eins"), (4, "zwei"), (5, "drei")] {
                app.s.execute("node.comment", json!({"id": id, "text": text})).unwrap();
            }
        }
        // Kennungen, die erst ein Klick vergibt, hingen von der Nummer des Themas ab (siehe `check_macro`)
        for id in app.s.map.preorder() {
            app.s.map.ensure_uid(id);
        }
        app.s.sel = 3;
        if tab == ribbon::IM_TAB {
            app.s.map.nodes[3].image = Some(headless::sample_picture().into());
        }
        app.sel_arrow = (tab == ribbon::LN_TAB).then_some(0);
        app.ribbon_tab = tab;
        app.page_tools = tab == ribbon::PP_TAB;
        app.grid_tools = tab == ribbon::GR_TAB;
        app.mini_toolbar = false;
        if matches!(tab, ribbon::TD_TAB | ribbon::TL_TAB) {
            app.s.execute("node.table", json!({"id": 3, "cells": [["a", "1"], ["b", "2"], ["c", "3"]]})).unwrap();
            // markiert statt mit Einfügemarke: die blinkt und änderte das Ruhebild
            app.select_cells(3, (1, 0), (1, 1));
        }
        let mut p = Probe { app, ctx, time: 0.0, step: 0.25, size: vec2(W, H), outside: Vec::new(), shapes: Vec::new(), textures: Default::default() };
        p.frames(vec![], 4);
        // weder eingepasst noch in Originalgröße: beide Schaltflächen sollen etwas ändern
        p.app.zoom = 0.9;
        p
    }

    /// Ein Bild; gibt einen Fingerabdruck des Gezeichneten und alle Texte zurück.
    pub(super) fn frame(&mut self, events: Vec<egui::Event>) -> (u64, Vec<(Rect, String)>, Vec<egui::Shape>) {
        self.time += self.step;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.time), events, ..Default::default() };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(raw, |ui| app.frame_ui(ui));
        self.textures.apply(&out.textures_delta);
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
        self.shapes = out.shapes;
        (h.finish(), texts, shapes)
    }

    pub(super) fn frames(&mut self, first: Vec<egui::Event>, n: usize) -> (u64, Vec<(Rect, String)>) {
        let mut r = self.frame(first);
        for _ in 1..n {
            r = self.frame(vec![]);
        }
        (r.0, r.1)
    }

    /// Ruhebild: Maus weg, Animationen ausgeklungen.
    pub(super) fn still(&mut self) -> u64 {
        self.frames(vec![egui::Event::PointerGone], 6).0
    }

    pub(super) fn targets(&self) -> Vec<Target> {
        let canvas = self.app.canvas_rect;
        let screen = Rect::from_min_size(Pos2::ZERO, self.size);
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

    pub(super) fn click(&mut self, at: Pos2) {
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: Default::default() }]);
        self.frame(vec![egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() }]);
    }

    /// Name einer Schaltfläche: Text darin, sonst ihr Hinweis beim Darüberfahren.
    pub(super) fn name_of(&mut self, t: &Target, texts: &[(Rect, String)]) -> String {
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

/// Dieselbe Map mit anderen Nummern für Themen und Beziehungen.
fn renumber(s: &mut Session) {
    let last = s.map.nodes.len() - 1;
    s.map.nodes.reverse();
    for n in &mut s.map.nodes {
        n.parent = n.parent.map(|p| last - p);
        n.children.iter_mut().for_each(|c| *c = last - *c);
    }
    s.map.root = last - s.map.root;
    s.sel = last - s.sel;
    s.map.arrows.reverse();
    for a in &mut s.map.arrows {
        (a.from, a.to) = (last - a.from, last - a.to);
    }
}

/// Spielt sich die Änderung seit `before` als Makro genauso ab, auch wenn die Themen und
/// Beziehungen andere Nummern haben?
fn check_macro(before: Session, app: &mut Mindfrei) -> Result<(), String> {
    let Some(r) = app.s.recorder.take().filter(|_| app.s.map != before.map) else { return Ok(()) };
    if r.is_empty() || r.skipped() > 0 {
        return Err("nicht aufgezeichnet".into());
    }
    let mut again = before;
    again.recorder = None;
    renumber(&mut again);
    again.execute("macro.save", json!({"name": "Probe", "steps": r.steps(), "replace": true}))?;
    again.execute("macro.run", json!({"name": "Probe"}))?;
    let plain = |mut m: Map| {
        let mut pages = std::mem::take(&mut m.pages);
        for m in pages.iter_mut().map(|p| &mut p.map).chain([&mut m]) {
            m.compact();
            m.arrows.sort_by_cached_key(|a| json!(a).to_string());
        }
        m.pages = pages;
        // wo das Blatt liegt, hält die Oberfläche erst beim Zeigen fest
        m.style.page = m.style.page.as_deref().map(|p| crate::page::PageSetup { pin: None, ..crate::page::PageSetup::decode(p) }.encode());
        m
    };
    if plain(again.map) == plain(app.s.map.clone()) { Ok(()) } else { Err(format!("ergibt etwas anderes: {}", json!(r.steps()))) }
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
        native::take_requests();
        let before = p.app.s.clone();
        // in der Statusleiste nicht mitschneiden: „Aufnahme beenden“ neben „Bereit“ verschöbe die Reiter
        let recorded = at.y < p.size.y - 30.0;
        p.app.s.recorder = recorded.then(|| mindfrei_core::macros::Recorder::new(&before));
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            p.click(at);
            p.frames(vec![], 3);
        }));
        if r.is_err() {
            return (None, format!("{name} [ABSTURZ]"), vec![]);
        }
        if let Err(e) = check_macro(before, &mut p.app) {
            return (None, format!("{name} [MAKRO {e}]"), vec![]);
        }
        // ein angefordertes Dateifenster bzw. eine Rückfrage zählt als Wirkung
        let asked = !native::take_requests().is_empty();
        let changed = asked || p.app.s.undo.len() != undo || p.app.status != status || !p.outside.is_empty() || p.still() != base;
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
    // ausgegraut: nichts rückgängig zu machen (Tastenkürzel je System verschieden, siehe `plain`)
    "Start: Rückgängig",
    "Start: Wiederholen",
    // ist schon so
    "Start: Seite 1",
    // das Suchfeld hat beim Öffnen der Liste schon den Cursor
    "Schrift suchen …",
    "Start: Mindmap",
    // Art in der Seitenleiste: der Punkt ist schon eine Aufgabe
    "Start: Aufgabe",
    "Gestalten: Mindmap",
    "Ansicht: Mindmap",
    "Start: AaBb Standard",
    "Start: Zoom: feste Stufen, ganze Map, Auswahl oder eigener Wert › 100 %",
    "Start: Alle Äste der Map ausklappen",
    "Start: Alle Formatierungen löschen",
    "Punktformat: Automatisch",
    // Format löschen in der Seitenleiste: der Punkt hat noch keins
    "Start: Größe, Farbe, kursiv und unterstrichen wieder wie im Design",
    // „A“ in der Seitenleiste: Farbe automatisch
    "Start: A",
    // Seitenleiste: der Punkt ist schon eine Aufgabe, kein Meilenstein
    "Start: Aufgabe",
    "Punktformat: A",
    "Bildformat: A",
    "Gestalten: Unterstrichen",
    "Gestalten: Ausgleichen",
    "Format: Papier hell",
    "Format: Normal",
    "Ansicht: Ebene 3",
    "Einfügen: Kopfzeile › Keine Kopfzeile",
    // in den Tabellenfenstern schon gewählt; die Karte ist die Vorlage, die gerade gilt
    "Tabellenentwurf: ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– ––– –––",
    "Tabellenlayout: Eigenschaften › Tabelle",
    "Tabellenlayout: Eigenschaften › Automatisch",
    "Tabellenlayout: Zellen … › Zellen nach unten verschieben",
    "Tabellenlayout: Ausrichtung, Abstände, Zeilenhöhe und Spaltenbreite › Tabelle",
    "Tabellenlayout: Ausrichtung, Abstände, Zeilenhöhe und Spaltenbreite › Automatisch",
    "Tabellenlayout: Zellen- abstände › Tabelle",
    "Tabellenlayout: Zellen- abstände › Automatisch",
    "Tabellenlayout: Sortieren › Aufsteigend",
    "Tabellenlayout: Sortieren › Überschrift",
    "Tabellenlayout: In Text › Tabstopps",
    "Tabellenlayout: Formel › =SUM(ABOVE)",
    // in den Fenstern der kleinen Pfeile schon ausgewählt
    "Start: Inhalte einfügen: Text einfügen und die Art wählen › Als Gliederung",
    "Start: Schriftart: Schrift, Schnitt, Größe, Farbe und Effekte mit Vorschau › Automatisch",
    "Start: Absatz: Ausrichtung, Zeilenabstand, Textbreite und Innenrand › 1",
    "Gestalten: Form und Linie der Map: Form, Linienführung, Farben und Abstand › Unterstrichen",
    "Punktformat: Thema formatieren: Form, Füllung, Rahmen, Schatten, Größe und Astlinie › Automatisch",
    "Zeilen ↔ Spalten",
    "Format: Wasserzeichen › Kein Wasserzeichen",
    "Punktformat: Größe › 1",
    "Papierformat: Kopfzeile › Keine Kopfzeile",
    // das Raster steht schon auf den Standardwerten
    "Raster: Punkte 10 mm",
    "Raster: Punktraster",
    "Raster: Hauptlinien › Keine",
    "Raster: Rasterfarbe › Passend zum Papier",
    "Raster: Linke obere Ecke › Linke obere Ecke",
    // Testbild ist unbearbeitet und hat 3:2
    "Bildformat: Ohne",
    "Bildformat: Mindmap",
    "Bildformat: Bildform › Position Rechteck",
    "Bildformat: Rahmen › Kein Rahmen",
    "Bildformat: Zuschneiden › Original",
    "Bildformat: Zuschneiden › 3:2",
    // die Beziehung sieht noch aus wie im Design
    "Linienformat: Stärke › 1,6",
    "Linienformat: Stärke › Gestrichelt",
    "Linienformat: Zurücksetzen",
    "Einfügen: Clipart › Objekte Zeichen",
    "Format: Hintergrund › Keiner",
    "Format: Hintergrund › Keines",
];

/// Regler für Helligkeit, Kontrast und Sättigung stehen schon auf 0: der Klick trifft genau die Mitte.
const CENTERED_SLIDERS: &str = "Bildformat: Korrek- turen › (ohne Text";

/// Name ohne angehängtes Tastenkürzel: „Start: Rückgängig (Strg+Z)“ bzw. „(⌘Z)“ → „Start: Rückgängig“.
fn plain(name: &str) -> &str {
    match name.rfind(" (") {
        Some(i) if name.ends_with(')') && ["Strg", "Ctrl", "⌘", "⌥", "⇧"].iter().any(|k| name[i..].contains(k)) => &name[..i],
        _ => name,
    }
}

#[test]
fn shortcut_suffix_is_ignored_for_expected_names() {
    assert_eq!(plain("Start: Rückgängig (Strg+Z)"), "Start: Rückgängig");
    assert_eq!(plain("Start: Wiederholen (⇧⌘Z)"), "Start: Wiederholen");
    assert_eq!(plain("Datei: Mindmap (.mm)"), "Datei: Mindmap (.mm)");
}

/// Mit Verlauf sind Rückgängig und Wiederholen aktiv und wirken.
#[test]
fn undo_and_redo_buttons_work_with_history() {
    let mut p = Probe::new(0);
    p.app.s.execute("node.addChild", json!({"text": "neu"})).unwrap();
    let click = |p: &mut Probe, label: &str| {
        p.still();
        let (_, texts) = p.frames(vec![], 1);
        let ts = p.targets();
        // große Schaltflächen trennen ihr Wort („Rück-␤gängig“)
        let t = ts.iter().find(|t| p.name_of(t, &texts).replace("- ", "").starts_with(crate::i18n::tr(label))).cloned().unwrap_or_else(|| panic!("keine Schaltfläche {label}"));
        p.click(t.rect.center());
        p.frames(vec![], 3);
    };
    click(&mut p, "Rückgängig");
    assert_eq!((p.app.s.undo.len(), p.app.s.redo.len()), (0, 1));
    click(&mut p, "Wiederholen");
    assert_eq!((p.app.s.undo.len(), p.app.s.redo.len()), (1, 0));
}

/// Speichern unter fordert ein Speicherfenster für .mm an (im Test ohne Fenster, Abbruch).
#[test]
fn save_as_requests_the_matching_dialog() {
    let mut p = Probe::new(0);
    native::answer(None, false);
    native::take_requests();
    p.app.save(true);
    let r = native::take_requests();
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(r[0].kind, Some(native::Kind::SaveFile));
    assert!(r[0].file_name.ends_with(".mm") && r[0].filters.iter().any(|f| f.ends_with(": mm")), "{r:?}");
    assert!(p.app.s.path.is_none());
}

/// Export mit nummerierten Dateien fragt nach genau den vorhandenen Dateien.
#[test]
fn numbered_export_asks_about_the_actual_files() {
    register_renderer();
    let d = std::env::temp_dir().join(format!("mf-abnahme-ui-nummer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("Plan-2.svg"), "vorher").unwrap();
    let mut p = Probe::new(0);
    p.app.s.execute("page.add", json!({"title": "Zwei"})).unwrap();
    p.app.backstage = Some(backstage::Page::Export);
    p.app.export_choice.pages = output::PagePick::All;
    // Nein: nichts wird geschrieben
    native::answer(Some(vec![d.join("Plan.svg")]), false);
    native::take_requests();
    p.app.export("svg");
    let r = native::take_requests();
    let kept = std::fs::read(d.join("Plan-2.svg")).unwrap() == b"vorher" && !d.join("Plan-1.svg").exists();
    // Ja: beide Seiten
    native::answer(Some(vec![d.join("Plan.svg")]), true);
    p.app.export("svg");
    let replaced = std::fs::read(d.join("Plan-2.svg")).unwrap() != b"vorher" && d.join("Plan-1.svg").exists();
    native::answer(None, false);
    let _ = std::fs::remove_dir_all(&d);
    assert!(r.iter().any(|q| q.kind == Some(native::Kind::Confirm) && q.file_name.contains("Plan-2.svg") && !q.file_name.contains("Plan-1.svg")), "{r:?}");
    assert!(kept && replaced);
}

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
            eprintln!("{:?} {}: {name}", res, tab_name(tab));
        }
        match res {
            Some(true) => {}
            Some(false) => dead.push(format!("{}: {name}", tab_name(tab))),
            None => crashed.push(format!("{}: {name}", tab_name(tab))),
        }
    };
    let key = |t: &Target| (t.rect.min.x as i32, t.rect.min.y as i32, t.rect.max.x as i32);
    let shared: std::collections::HashSet<(i32, i32, i32)> = {
        let mut p = Probe::new(0);
        p.still();
        p.frames(vec![], 1);
        p.targets().iter().map(key).collect()
    };
    for tab in (0..ribbon::TABS.len()).chain([ribbon::PT_TAB, ribbon::IM_TAB, ribbon::PP_TAB, ribbon::TD_TAB, ribbon::TL_TAB, ribbon::LN_TAB, ribbon::GR_TAB]) {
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
        eprintln!("Register {} fertig", tab_name(tab));
    }
    eprintln!("{total} Klicks, {} ohne Wirkung, {} Fehler", dead.len(), crashed.len());
    eprintln!("(übersprungene Ziele stehen mit „übersprungen“ in der ausführlichen Ausgabe, MINDFREI_VERBOSE=1)");
    for d in &dead {
        eprintln!("OHNE WIRKUNG {d}");
    }
    for c in &crashed {
        eprintln!("FEHLER {c}");
    }
    let dead: Vec<&String> = dead.iter().filter(|d| !d.starts_with(CENTERED_SLIDERS) && !EXPECTED_NO_EFFECT.iter().any(|e| plain(d) == *e || plain(d).ends_with(&format!(" {e}")))).collect();
    assert!(dead.is_empty() && crashed.is_empty(), "ohne Wirkung: {dead:?}\nFehler: {crashed:?}");
}

/// Jeder Eintrag der Befehlssuche (und damit jede Schaltfläche, die ihn aufruft) kommt bei einer
/// Stelle an, die ihn ausführt.
#[test]
fn every_palette_command_is_known() {
    let skip = ["file.open", "file.save", "file.saveAs", "file.import", "file.print", "help.update", "node.imagePick", "image.saveAs", "node.attach", "file.embedImages", "file.merge", "file.mergePages", "file.importFolder", "style.bgImage"];
    let mut unknown = Vec::new();
    for (_, id) in chrome::COMMANDS.iter() {
        if skip.contains(id) || id.starts_with("file.export") || id.starts_with("file.batch") {
            continue;
        }
        // ohne gezeichnetes Bild: es zählt nur die Meldung
        let mut app = headless::app(sample());
        app.s.sel = 3;
        app.status.clear();
        app.run(id);
        if app.status.contains(crate::i18n::tr("Unbekannter Befehl")) || app.status.starts_with("unbekannter Befehl") {
            unknown.push(*id);
        }
    }
    assert!(unknown.is_empty(), "kommen nirgends an: {unknown:?}");
}

/// Esc schließt ein offenes Menü und lässt die Auswahl dahinter stehen.
/// In schmalen und breiten Fenstern steht in der Statusleiste nichts übereinander, auch bei
/// vielen Seiten und in jeder Ansicht.
#[test]
fn status_bar_never_overlaps() {
    for (width, pages) in [(760.0, 1), (760.0, 9), (1000.0, 9), (1360.0, 1), (1800.0, 9)] {
        for view in [View::Map, View::Gantt, View::Outline] {
            let mut p = Probe::new(0);
            for i in 1..pages {
                p.app.exec("page.add", json!({"title": format!("Bereich {i}")}));
            }
            p.app.view = view;
            p.size.x = width;
            p.app.status = "Geöffnet: /ein/langer/Pfad/zu/einer/Datei/im/Ordner/Projekt.mm (120 Punkte)".into();
            p.frames(vec![], 5);
            let bar = p.size.y - 28.0;
            let mut row: Vec<(Rect, String)> = Vec::new();
            for s in &p.shapes {
                if let egui::Shape::Text(t) = &s.shape {
                    let r = t.galley.rect.translate(t.pos.to_vec2()).intersect(s.clip_rect);
                    if r.is_positive() && r.top() > bar {
                        row.push((r, t.galley.job.text.clone()));
                    }
                }
            }
            row.sort_by(|a, b| a.0.left().total_cmp(&b.0.left()));
            assert!(row.len() > 3, "Statusleiste nicht gefunden: {row:?}");
            for w in row.windows(2) {
                assert!(w[0].0.right() <= w[1].0.left() + 1.0, "{width} breit, {pages} Seiten: {w:?}");
            }
        }
    }
}

#[test]
fn escape_closes_a_ribbon_menu_first() {
    let mut p = Probe::new(0);
    p.app.multi.insert(1);
    let (_, texts) = p.frames(vec![], 2);
    let at = texts.iter().find(|(_, s)| s == "Auswählen").expect("Schaltfläche „Auswählen“").0.center();
    p.click(at);
    p.frames(vec![], 2);
    assert!(egui::Popup::is_any_open(&p.ctx));
    let esc = || vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
    p.frames(esc(), 3);
    assert!(!egui::Popup::is_any_open(&p.ctx), "Menü noch offen");
    assert_eq!(p.app.multi.len(), 1, "erst das Menü, dann die Auswahl");
    p.frames(esc(), 3);
    assert!(p.app.multi.is_empty());
}

fn tab_name(tab: usize) -> &'static str {
    ribbon::tab_label(tab)
}
