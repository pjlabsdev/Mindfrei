//! Zeichnet Flächen der App ohne Grafikkarte und Bildschirm in PNG-Dateien, um die ganze
//! Oberfläche auf einmal anzusehen (alle Fenster, Seiten und Menüs aus `surfaces.rs`):
//! `SHOTS=/tmp/bilder SHOTS_LANG=fr SHOTS_DARK=1 cargo test --release -p mindfrei-ui-egui
//! every_surface_as_picture -- --ignored`
//! `SHOTS_SIZE=1024x650` zeichnet in einem Fenster dieser Größe (schmale Bildschirme),
//! `SHOTS_SCALE=2` in doppelter Auflösung wie auf einem Retina-Bildschirm.

use super::buttons::Probe;
use super::*;
use egui::epaint::{Primitive, Vertex};
use egui::{ImageData, TextureId, TexturesDelta};
use std::collections::HashMap;

/// Einstellungen für die Tests: Sprache und Hell/Dunkel aus `SHOTS_LANG` und `SHOTS_DARK`.
pub(super) fn settings() -> Settings {
    let ui_mode = if std::env::var_os("SHOTS_DARK").is_some() { UiMode::Dark } else { Settings::default().ui_mode };
    Settings { ui_language: std::env::var("SHOTS_LANG").ok(), ui_mode, ..Settings::default() }
}

/// Bildpunkte je Punkt aus `SHOTS_SCALE`, sonst 1.
pub(super) fn scale() -> f32 {
    std::env::var("SHOTS_SCALE").ok().and_then(|s| s.parse().ok()).filter(|s| (1.0..=4.0).contains(s)).unwrap_or(1.0)
}

/// Fenstergröße aus `SHOTS_SIZE`, sonst bleibt die der Fläche.
fn resize(p: &mut Probe) {
    let size = std::env::var("SHOTS_SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some(vec2(w.parse().ok()?, h.parse().ok()?))));
    if let Some(size) = size {
        p.size = size;
        p.frames(vec![], 4);
    }
}

/// Die Texturen eines Kontexts (Schrift, Bilder), aus den Änderungen je Bild zusammengesetzt.
#[derive(Default)]
pub(super) struct Textures(HashMap<TextureId, ([usize; 2], Vec<Color32>)>);

impl Textures {
    pub(super) fn apply(&mut self, delta: &TexturesDelta) {
        for (id, all) in &delta.set {
            for d in all {
                let ImageData::Color(img) = &d.image;
                let Some([x0, y0]) = d.pos else {
                    self.0.insert(*id, (img.resolution(), img.pixels().to_vec()));
                    continue;
                };
                if let Some((size, pixels)) = self.0.get_mut(id) {
                    for (y, row) in img.pixels().chunks(img.resolution()[0]).enumerate() {
                        let at = (y0 + y) * size[0] + x0;
                        pixels[at..at + row.len()].copy_from_slice(row);
                    }
                }
            }
        }
    }

    /// Farbe an `uv`, zwischen den vier Nachbarn gemittelt (Werte 0 bis 1).
    fn at(&self, id: TextureId, uv: Pos2) -> [f32; 4] {
        let Some((size, px)) = self.0.get(&id) else { return [1.0; 4] };
        let (x, y) = (uv.x * size[0] as f32 - 0.5, uv.y * size[1] as f32 - 0.5);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let get = |dx: f32, dy: f32| {
            let cx = (x.floor() + dx).clamp(0.0, size[0] as f32 - 1.0) as usize;
            let cy = (y.floor() + dy).clamp(0.0, size[1] as f32 - 1.0) as usize;
            px[cy * size[0] + cx].to_array().map(f32::from)
        };
        let (a, b, c, d) = (get(0.0, 0.0), get(1.0, 0.0), get(0.0, 1.0), get(1.0, 1.0));
        std::array::from_fn(|i| ((a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy) / 255.0)
    }
}

/// Malt die Formen eines Bildes auf eine weiße Fläche der Größe `size`.
pub(super) fn paint(ctx: &egui::Context, shapes: Vec<egui::epaint::ClippedShape>, tex: &Textures, size: Vec2) -> image::RgbImage {
    let ppp = ctx.pixels_per_point();
    let (w, h) = ((size.x * ppp) as usize, (size.y * ppp) as usize);
    let mut buf = vec![[1.0f32; 3]; w * h];
    for p in ctx.tessellate(shapes, ppp) {
        let Primitive::Mesh(mut m) = p.primitive else { continue };
        for v in &mut m.vertices {
            v.pos = (v.pos.to_vec2() * ppp).to_pos2();
        }
        let rect = p.clip_rect * ppp;
        let clip = [rect.min.x.round().max(0.0), rect.min.y.round().max(0.0), rect.max.x.round().min(w as f32), rect.max.y.round().min(h as f32)];
        for t in m.indices.as_chunks::<3>().0 {
            triangle(&mut buf, w, clip, [&m.vertices[t[0] as usize], &m.vertices[t[1] as usize], &m.vertices[t[2] as usize]], |uv| tex.at(m.texture_id, uv));
        }
    }
    image::RgbImage::from_fn(w as u32, h as u32, |x, y| image::Rgb(buf[y as usize * w + x as usize].map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)))
}

fn triangle(buf: &mut [[f32; 3]], w: usize, clip: [f32; 4], v: [&Vertex; 3], tex: impl Fn(Pos2) -> [f32; 4]) {
    let cross = |a: Pos2, b: Pos2, p: Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let area = cross(v[0].pos, v[1].pos, v[2].pos);
    if area.abs() < 1e-6 {
        return;
    }
    let v = if area > 0.0 { v } else { [v[0], v[2], v[1]] };
    let area = area.abs();
    let low = |f: fn(Pos2) -> f32| v.iter().map(|q| f(q.pos)).fold(f32::INFINITY, f32::min);
    let high = |f: fn(Pos2) -> f32| v.iter().map(|q| f(q.pos)).fold(f32::NEG_INFINITY, f32::max);
    let (x0, x1) = (low(|p| p.x).floor().max(clip[0]) as usize, high(|p| p.x).ceil().min(clip[2]).max(0.0) as usize);
    let (y0, y1) = (low(|p| p.y).floor().max(clip[1]) as usize, high(|p| p.y).ceil().min(clip[3]).max(0.0) as usize);
    // Punkte genau auf einer Kante gehören nur zu einem der beiden Dreiecke
    let owns = |a: Pos2, b: Pos2| (a.y == b.y && b.x > a.x) || b.y < a.y;
    let own = [owns(v[1].pos, v[2].pos), owns(v[2].pos, v[0].pos), owns(v[0].pos, v[1].pos)];
    let col = v.map(|q| q.color.to_array().map(|c| f32::from(c) / 255.0));
    for y in y0..y1 {
        for x in x0..x1 {
            let p = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
            let e = [cross(v[1].pos, v[2].pos, p), cross(v[2].pos, v[0].pos, p), cross(v[0].pos, v[1].pos, p)];
            if (0..3).any(|i| e[i] < 0.0 || (e[i] == 0.0 && !own[i])) {
                continue;
            }
            let b = e.map(|e| e / area);
            let t = tex(Pos2::new((0..3).map(|i| b[i] * v[i].uv.x).sum(), (0..3).map(|i| b[i] * v[i].uv.y).sum()));
            let c: [f32; 4] = std::array::from_fn(|k| t[k] * (0..3).map(|i| b[i] * col[i][k]).sum::<f32>());
            let d = &mut buf[y * w + x];
            for k in 0..3 {
                d[k] = c[k] + d[k] * (1.0 - c[3]);
            }
        }
    }
}

fn save(p: &mut Probe, name: &str) {
    let dir = std::path::PathBuf::from(std::env::var("SHOTS").unwrap_or_else(|_| "bilder".into()));
    std::fs::create_dir_all(&dir).unwrap();
    p.frames(vec![], 2);
    let file: String = name.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).take(80).collect();
    paint(&p.ctx, std::mem::take(&mut p.shapes), &p.textures, p.size).save(dir.join(format!("{file}.png"))).unwrap();
}

/// Alle Einträge von `list` auf vier Fäden verteilt; ein Absturz überspringt nur seinen Eintrag.
pub(super) fn each<T: Sync>(list: &[T], f: impl Fn(&T) + Sync) {
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()).min(4) {
            s.spawn(|| {
                while let Some(t) = list.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(t)));
                }
            });
        }
    });
}

#[test]
#[ignore = "schreibt Bilder nach SHOTS"]
fn every_surface_as_picture() {
    let only = std::env::var("SURFACE").unwrap_or_default();
    let list: Vec<_> = surfaces::SURFACES.iter().filter(|(n, _)| only.is_empty() || only.split(',').any(|o| n.contains(o))).collect();
    each(&list, |(name, setup)| {
        let mut p = surfaces::start(*setup);
        resize(&mut p);
        save(&mut p, name);
    });
}

/// Jedes Register des Menübands (oder nur `MINDFREI_TAB`) und jedes Menü, das eine seiner
/// Schaltflächen öffnet.
#[test]
#[ignore = "schreibt Bilder nach SHOTS"]
fn every_ribbon_menu_as_picture() {
    let layers = |p: &Probe| p.targets().iter().map(|t| t.layer).collect::<std::collections::HashSet<_>>();
    let mut list = Vec::new();
    let only = std::env::var("MINDFREI_TAB").ok().and_then(|t| t.parse::<usize>().ok());
    for tab in buttons::all_tabs().filter(|t| only.is_none_or(|o| o == *t)) {
        let mut p = Probe::new(tab);
        p.still();
        resize(&mut p);
        save(&mut p, &format!("Register {tab:02}"));
        p.frames(vec![], 1);
        list.extend(p.targets().into_iter().filter(|t| t.rect.top() < 200.0 && (tab == 0 || t.rect.top() > 80.0)).map(|t| (tab, t)));
    }
    each(&list, |(tab, t)| {
        let mut p = Probe::new(*tab);
        p.still();
        resize(&mut p);
        let (_, texts) = p.frames(vec![], 1);
        let before = layers(&p);
        let name = p.name_of(t, &texts);
        p.still();
        p.click(t.rect.center());
        p.frames(vec![], 4);
        if layers(&p).iter().any(|l| !before.contains(l)) {
            save(&mut p, &format!("Menü {tab:02} {name}"));
        }
    });
}

/// Bewegungen als Bilderfolge: je Vorgang mehrere Bilder kurz nacheinander (`Name-0.png` …).
#[test]
#[ignore = "schreibt Bilder nach SHOTS"]
fn motion_as_pictures() {
    type Act = fn(&mut Probe);
    let list: [(&str, Act, Act); 15] = [
        ("Zuklappen", |_| {}, |p| p.app.toggle_fold(1)),
        ("Neues Thema", |_| {}, |p| { p.app.exec("node.addChild", json!({"parent": 1, "text": "Neu"})); }),
        ("Anordnung", |_| {}, |p| p.app.run("layout.org")),
        ("Auswahl", |_| {}, |p| p.app.s.sel = 2),
        ("Zoom", |_| {}, |p| p.app.run("view.zoom100")),
        ("Eigenschaften", |p| p.app.show_panel = false, |p| p.app.show_panel = true),
        ("Register", |_| {}, |p| p.app.ribbon_tab = 1),
        ("Menüband zu", |_| {}, |p| p.app.ribbon_collapsed = true),
        ("Datei", |_| {}, |p| p.app.backstage = Some(backstage::Page::Home)),
        ("Fenster", |_| {}, |p| p.app.run("dialog.zoom")),
        ("Fenster zu", |p| p.app.run("dialog.zoom"), |p| p.app.details = None),
        ("Gantt", |p| p.app.run("view.gantt"), |p| p.app.gantt_toggle(2)),
        ("Gliederung", |p| p.app.run("view.outline"), |p| p.app.toggle_fold(1)),
        ("Zeile ziehen", |p| p.app.run("view.outline"), |p| {
            let (_, t) = p.frames(vec![], 1);
            let at = |x: &str| t.iter().rfind(|r| r.1 == x).unwrap().0;
            let (a, b) = (at("A1").center(), at("B1").center_top() - vec2(0.0, 2.0));
            p.frame(vec![egui::Event::PointerMoved(a)]);
            p.frame(vec![egui::Event::PointerButton { pos: a, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }]);
            p.frame(vec![egui::Event::PointerMoved(a + vec2(0.0, 20.0))]);
            p.frame(vec![egui::Event::PointerMoved(b)]);
        }),
        ("Kanban", |p| p.app.run("view.kanban"), |p| { p.app.exec("kanban.move", json!({"id": 3, "column": 2, "index": 0})); }),
    ];
    let only = std::env::var("SURFACE").unwrap_or_default();
    let list: Vec<_> = list.into_iter().filter(|l| only.is_empty() || l.0 == only).collect();
    each(&list, |(name, before, act)| {
        let mut p = Probe::new(0);
        resize(&mut p);
        before(&mut p);
        p.still();
        p.step = 0.02;
        act(&mut p);
        for i in 0..4 {
            save(&mut p, &format!("{name}-{i}"));
        }
    });
}

/// Jedes Register in mehreren Fensterbreiten, im schmalsten auch jede aufgeklappte Gruppe.
#[test]
#[ignore = "schreibt Bilder nach SHOTS"]
fn ribbon_widths_as_pictures() {
    let tabs: Vec<usize> = buttons::all_tabs().collect();
    each(&tabs, |tab| {
        for width in [1360.0, 1200.0, 1000.0, 860.0, 760.0] {
            let mut p = Probe::new(*tab);
            p.size = vec2(width, 330.0);
            p.still();
            save(&mut p, &format!("Breite {tab:02} {width:04}"));
            // dazu jede Gruppe, die nur noch eine Schaltfläche ist, aufgeklappt
            for at in ribbon::folded_buttons(&p.ctx, *tab).into_iter().filter(|_| width == 760.0) {
                p.click(at.center());
                p.frames(vec![], 3);
                save(&mut p, &format!("Gruppe {tab:02} {:04.0}", at.left()));
                p.still();
                p.click(at.center());
                p.still();
            }
        }
    });
}
