//! Schmale Fenster: Nichts Anklickbares darf rechts aus dem Bild ragen, im kleinsten erlaubten
//! Fenster und auf einem kleinen Bildschirm. Nach unten lässt sich rollen, zur Seite nur in den
//! Ansichten aus `SIDEWAYS`.

use super::buttons::Probe;
use super::*;

/// kleinstes Fenster (siehe apps/mindfrei) und ein Laptop mit großer Darstellung
const SIZES: [Vec2; 2] = [vec2(760.0, 500.0), vec2(1024.0, 650.0)];

/// Flächen, die breiter sind und seitwärts rollen
const SIDEWAYS: [&str; 5] = ["Kanban", "Brainstorming", "Gantt", "Felder des Schriftkopfs", "Normblätter"];

/// Anklickbares, auch gerade gesperrtes, mit seiner Fläche und dem Teil davon, der zu sehen ist.
fn clickable(p: &Probe) -> Vec<(Rect, Rect)> {
    // im Datei-Bereich liegt die Arbeitsfläche nicht darunter
    let canvas = p.app.canvas_rect.filter(|_| p.app.backstage.is_none()).unwrap_or(Rect::NOTHING);
    p.ctx.viewport(|v| {
        let all = v.prev_pass.widgets.layers().flat_map(|(layer, ws)| ws.iter().map(move |w| (layer, w)));
        all.filter(|(_, w)| w.visible && w.sense.senses_click() && w.rect.width() < 600.0)
            .filter(|(l, w)| l.order != egui::Order::Background || !canvas.contains(w.rect.left_center()))
            .map(|(_, w)| (w.rect, w.interact_rect))
            .collect()
    })
}

/// Text, der am rechten Rand seiner Fläche ohne „…“ abgeschnitten ist.
/// Dazu die Fläche, die ihn abschneidet.
fn cut_off(p: &Probe) -> Vec<(String, Rect)> {
    fn walk(s: &egui::Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, clip, out)),
            egui::Shape::Text(t) => {
                let (r, text) = (t.visual_bounding_rect(), t.galley.text());
                let seen = r.intersect(clip);
                if !text.trim().is_empty() && seen.width() > 3.0 && seen.height() > 6.0 && r.right() > clip.right() + 2.0 {
                    out.push((format!("{text:?} {r:?} in {clip:?}"), clip));
                }
            }
            _ => {}
        }
    }
    let canvas = p.app.canvas_rect.filter(|_| p.app.backstage.is_none()).unwrap_or(Rect::NOTHING);
    let mut out = Vec::new();
    for s in p.shapes.iter().filter(|s| !canvas.expand(1.0).contains_rect(s.clip_rect)) {
        walk(&s.shape, s.clip_rect.intersect(Rect::from_min_size(Pos2::ZERO, p.size)), &mut out);
    }
    out
}

/// In jeder Sprache: Die Wörter sind verschieden lang.
#[test]
fn nothing_sticks_out_of_narrow_windows() {
    // Menüs stehen schon, wenn das Fenster hier schrumpft; ihre Lage bestimmt egui
    let list = surfaces::SURFACES.iter().filter(|(n, _)| !SIDEWAYS.contains(n) && !n.starts_with("Rechtsklick") && !n.starts_with("Menü"));
    let jobs: Vec<_> = list.flat_map(|s| crate::i18n::languages().iter().map(move |l| (s, l.code))).collect();
    let bad = super::buttons::each(&jobs, |&((name, setup), lang)| {
        let mut bad = Vec::new();
        let mut p = surfaces::start(*setup);
        crate::i18n::set(Some(lang));
        for size in SIZES {
            p.size = size;
            let (_, texts) = p.frames(vec![], 4);
            for (r, seen) in clickable(&p) {
                if r.right() > seen.right().min(size.x) + 1.0 || r.left() < -1.0 {
                    let text: Vec<_> = texts.iter().filter(|(t, _)| r.intersects(*t)).map(|(_, t)| t).collect();
                    bad.push(format!("{lang} {name} {size:?}: {r:?} {text:?}"));
                }
            }
            // das Protokoll rollt seitwärts
            if *name != "Protokoll" {
                bad.extend(cut_off(&p).into_iter().map(|(t, _)| format!("{lang} {name} {size:?}: abgeschnitten {t}")));
            }
        }
        bad
    });
    assert!(bad.is_empty(), "{} ragen hinaus:\n{}", bad.len(), bad.join("\n"));
}

/// Sehr lange Texte, Namen, Links und viele Tags machen nichts breiter als seine Fläche.
#[test]
fn long_texts_stay_inside() {
    use crate::model::{TAGS, TASK_OWNER};
    let long = "Dreidimensionale Werkstattzeichnung mit ausführlicher Beschreibung und allen Angaben zum Liefertermin ".repeat(2);
    let tags = (0..30).map(|i| format!("marke{i}")).chain([long.clone()]).collect::<Vec<_>>().join(", ");
    let list: Vec<_> = surfaces::SURFACES.iter().filter(|(n, _)| !SIDEWAYS[..2].contains(n) && !n.starts_with("Rechtsklick") && !n.starts_with("Menü")).collect();
    let bad = super::buttons::each(&list, |&(name, setup)| {
        let mut p = surfaces::start(*setup);
        // die Karte am Punkt rückt egui erst nach dem Anmelden ihrer Fläche ins Bild
        if p.app.edit.is_some() || *name == "Kommentare am Punkt" {
            return vec![];
        }
        let map = &mut p.app.s.map;
        for n in &mut map.nodes {
            n.text = format!("{} {long}", n.text);
            n.link.get_or_insert_with(|| format!("https://example.org/{}", "pfad/".repeat(40)));
            n.attributes.retain(|(k, _)| k != TAGS);
            n.attributes.push((TAGS.into(), tags.clone()));
            n.attributes.iter_mut().filter(|(k, _)| k == TASK_OWNER).for_each(|(_, v)| *v = long.clone());
            n.callout = n.callout.take().map(|_| long.clone());
        }
        map.arrows.iter_mut().for_each(|a| a.label = long.clone());
        map.page_title = long.clone();
        p.app.s.checkpoint("lang");
        let mut bad = Vec::new();
        for size in [SIZES[0], SIZES[1], vec2(1500.0, 950.0)] {
            // zwei lange Seitenreiter rollen in der schmalen Leiste
            if size == SIZES[0] && (SIDEWAYS.contains(name) || name.ends_with("auf allen Seiten")) {
                continue;
            }
            p.size = size;
            p.frames(vec![], 4);
            bad.extend(clickable(&p).into_iter().filter(|(r, seen)| r.right() > seen.right().min(size.x) + 1.0).map(|(r, _)| format!("{name} {size:?}: {r:?}")));
            if *name != "Protokoll" {
                // in Eingabefeldern rollt der Text
                let fields: Vec<Rect> = clickable(&p).into_iter().map(|(r, _)| r).filter(|r| r.height() < 34.0).collect();
                let field = |clip: Rect| fields.iter().any(|r| r.expand(1.0).contains_rect(clip));
                bad.extend(cut_off(&p).into_iter().filter(|(_, clip)| !field(*clip)).map(|(t, _)| format!("{name} {size:?}: abgeschnitten {t}")));
            }
        }
        bad
    });
    assert!(bad.is_empty(), "{} ragen hinaus:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn the_file_page_shows_every_entry_in_a_low_window() {
    let mut p = Probe::new(0);
    p.size = SIZES[0];
    p.app.backstage = Some(backstage::Page::Home);
    p.frames(vec![], 3);
    let rows: Vec<Rect> = clickable(&p).into_iter().map(|r| r.0).filter(|r| r.left() < 1.0 && r.top() > 40.0).collect();
    assert_eq!(rows.len(), 13, "{rows:?}");
    for (i, a) in rows.iter().enumerate() {
        assert!(a.bottom() <= p.size.y, "{a:?}");
        assert!(rows.iter().skip(i + 1).all(|b| !a.shrink(0.5).intersects(b.shrink(0.5))), "{a:?} liegt über einem anderen");
    }
}

/// Die Galerie der Schriftkopf-Vorlagen passt auch in das kleinste Fenster, wenn sie dort geöffnet wird.
#[test]
fn title_block_gallery_fits_small_windows() {
    let Some((_, setup)) = surfaces::SURFACES.iter().find(|s| s.0 == "Menü Vorlagen des Schriftkopfs") else { panic!("Fläche fehlt") };
    for (size, lang) in SIZES.into_iter().flat_map(|s| crate::i18n::languages().iter().map(move |l| (s, l.code))) {
        let mut p = Probe::new(0);
        crate::i18n::set(Some(lang));
        p.size = size;
        p.frames(vec![], 3);
        setup(&mut p);
        let (_, texts) = p.frames(vec![], 3);
        for t in ["Kompakt", "Aktuelles Normblatt exportieren …"].map(crate::i18n::tr_dyn) {
            let r = texts.iter().find(|x| x.1 == t).unwrap_or_else(|| panic!("{t} fehlt bei {size:?}")).0;
            assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(r), "{lang} {t}: {r:?} bei {size:?}");
        }
    }
}

#[test]
fn side_panes_leave_room_for_the_map() {
    let mut p = Probe::new(0);
    p.size = vec2(1500.0, 900.0);
    p.app.show_panel = true;
    p.frames(vec![], 8);
    let map = p.app.canvas_rect.unwrap();
    // am linken Rand des Eigenschaftsfensters ziehen, bis ganz nach links
    let from = pos2(map.max.x + 2.0, map.center().y);
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    p.frames(vec![egui::Event::PointerMoved(from)], 2);
    p.frame(vec![button(from, true)]);
    for x in [900.0, 500.0, 40.0] {
        p.frame(vec![egui::Event::PointerMoved(pos2(x, from.y))]);
    }
    p.frame(vec![button(pos2(40.0, from.y), false)]);
    p.frames(vec![], 4);
    let wide = p.app.canvas_rect.unwrap();
    assert!(wide.width() < map.width() - 200.0, "das Ziehen greift: {wide:?}");
    assert!(wide.width() > 700.0, "{wide:?}");
    // ein kleineres Fenster teilt den Platz neu auf
    p.size = vec2(1000.0, 700.0);
    p.frames(vec![], 4);
    assert!(p.app.canvas_rect.unwrap().width() > 450.0, "{:?}", p.app.canvas_rect);
}
