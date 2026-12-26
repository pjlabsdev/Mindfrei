//! Fertige Zeichnung aus dem letzten Bild gegen frisch gezeichnete: jedes Bild muss gleich aussehen.

use super::buttons::Probe;
use super::*;

type Act = fn(&mut Probe) -> Vec<egui::Event>;

fn at(x: f32, y: f32) -> egui::Event {
    egui::Event::PointerMoved(pos2(x, y))
}

/// Alltägliche Schritte; dazwischen und danach stehen je zwei Bilder ohne Eingabe.
fn steps() -> Vec<(&'static str, Act)> {
    vec![
        ("Ruhe", |_| vec![]),
        ("Zeigen", |_| vec![at(500.0, 420.0)]),
        ("Zeigen auf einen Ast", |p| {
            let r = p.app.last_layout.as_ref().and_then(|l| l.get(1)).map(|n| n.rect.center()).unwrap();
            let c = p.app.canvas_rect.unwrap().center() + p.app.pan + vec2(r.0, r.1) * p.app.zoom;
            vec![egui::Event::PointerMoved(c)]
        }),
        ("Verschieben", |p| { p.app.pan += vec2(12.0, -7.0); vec![] }),
        ("Verschieben, krumm", |p| { p.app.pan += vec2(3.3, 0.45); vec![] }),
        ("Verschieben zurück", |p| { p.app.pan -= vec2(40.0, 25.0); vec![] }),
        ("weit weg", |p| { p.app.pan += vec2(300.0, 100.0); vec![] }),
        ("und zurück", |p| { p.app.pan -= vec2(290.0, 90.0); vec![] }),
        ("Zoom", |p| { p.app.zoom *= 1.13; vec![] }),
        ("Auswahl", |p| { p.app.s.sel = 1; vec![] }),
        ("mehrere", |p| { p.app.multi = [2, 3].into(); vec![] }),
        ("Suche", |p| { p.app.multi.clear(); p.app.hits = vec![3]; vec![] }),
        ("neues Thema", |p| { p.app.hits.clear(); p.app.exec("node.addChild", json!({"id": 1, "text": "Žluťoučký kůň ŵ ẅ § ¶ ∑ Ω"})); vec![] }),
        ("Farbe", |p| { p.app.exec("node.set", json!({"id": 2, "background": "#cc3300"})); vec![] }),
        ("Symbol", |p| { p.app.exec("node.icon", json!({"id": 2, "icon": "todo-open"})); vec![] }),
        ("Verschieben mit Symbol", |p| { p.app.pan += vec2(30.0, 10.0); vec![] }),
        ("noch ein Stück", |p| { p.app.pan += vec2(30.0, 10.0); vec![] }),
        ("Bild", |p| { p.app.s.map.nodes[3].image = Some(headless::sample_picture().into()); vec![] }),
        ("Tabelle", |p| { p.app.exec("node.table", json!({"id": 4, "cells": [["a", "1"], ["b", "2"]]})); vec![] }),
        ("Tabelle verschoben", |p| { p.app.pan += vec2(-20.0, 10.0); vec![] }),
        ("Tabelle weiter", |p| { p.app.pan += vec2(-20.0, 10.0); vec![] }),
        ("Raster", |p| { p.app.s.map.style.grid = !p.app.s.map.style.grid; vec![] }),
        ("Raster verschoben", |p| { p.app.pan += vec2(17.0, 9.0); vec![] }),
        ("Raster weiter", |p| { p.app.pan += vec2(17.0, 9.0); vec![] }),
        ("Verlauf", |p| { p.app.s.map.style.gradient = Some("#88aaff".into()); vec![] }),
        ("Verlauf verschoben", |p| { p.app.pan += vec2(9.0, 9.0); vec![] }),
        ("Muster", |p| { p.app.s.map.style.gradient = None; p.app.s.map.style.texture = Some("grid".into()); vec![] }),
        ("Muster verschoben", |p| { p.app.pan += vec2(9.0, 9.0); vec![] }),
        ("Muster weiter", |p| { p.app.pan += vec2(9.0, 9.0); vec![] }),
        ("Papier", |p| { p.app.s.map.style.texture = None; p.app.exec("sheet.apply", json!({"id": "iso7200"})); vec![] }),
        ("Papier verschoben", |p| { p.app.pan += vec2(21.0, 6.0); vec![] }),
        ("Papier weiter", |p| { p.app.pan += vec2(21.0, 6.0); vec![] }),
        ("Beziehung", |p| { p.app.sel_arrow = Some(0); vec![] }),
        ("Klappen", |p| { p.app.sel_arrow = None; p.app.toggle_fold(1); vec![] }),
        ("Rückgängig", |p| { p.app.run("edit.undo"); vec![] }),
        ("dunkel", |p| { p.app.run("view.paperDark"); vec![] }),
        ("große neue Schrift", |p| { p.app.zoom *= 2.4; vec![] }),
        ("Menü darüber", |p| { p.app.ribbon_tab = 2; vec![] }),
        ("Änderungen", |p| {
            p.app.author = "Kim".into();
            p.app.run("track.set");
            p.app.exec("node.edit", json!({"id": 2, "newText": "Žluťoučký anders"}));
            p.app.exec("node.addChild", json!({"id": 1, "text": "eingefügt"}));
            p.app.exec("node.delete", json!({"id": 3}));
            vec![]
        }),
        ("Änderungen verschoben", |p| { p.app.pan += vec2(14.0, 5.0); vec![] }),
        ("Änderungen einfach", |p| { p.app.run("track.markup.simple"); vec![] }),
        ("Änderungen ohne", |p| { p.app.run("track.markup.none"); vec![] }),
        ("Änderungen Original", |p| { p.app.run("track.markup.original"); vec![] }),
        ("Änderungen wieder alle", |p| { p.app.run("track.markup.all"); vec![] }),
        ("Gliederung", |p| { p.app.run("view.outline"); vec![] }),
        ("wieder Map", |p| { p.app.run("view.map"); vec![] }),
    ]
}

/// Bilder und Trefferflächen nach jedem Schritt; `fresh`: nie etwas Fertiges nehmen.
fn film(fresh: bool) -> (Vec<(String, image::RgbImage, Vec<String>)>, u32) {
    let mut p = Probe::undrawn(0);
    p.size = vec2(900.0, 620.0);
    p.app.stills.on = true;
    p.frames(vec![], 6);
    let mut out = Vec::new();
    for (name, act) in steps() {
        let zoom = p.app.zoom;
        let mut events = act(&mut p);
        for i in 0..3 {
            if fresh {
                p.app.stills.forget();
            }
            p.frame(std::mem::take(&mut events));
            // Endstand jedes Schritts und das Bild gleich nach der Eingabe; beim Zoomen ist es noch unscharf
            if i == 1 || (i == 0 && zoom != p.app.zoom) {
                continue;
            }
            let area = p.app.canvas_rect.unwrap_or(Rect::NOTHING);
            let near = |r: &Rect| r.intersects(area);
            let mut hits: Vec<String> = draw::icon_hits().iter().filter(|h| near(&h.0)).map(|h| format!("{:.1?} {} {}", h.0, h.1, h.2.len())).collect();
            hits.extend(draw::table_hits().iter().filter(|h| near(&h.rect())).map(|h| format!("{:.1?} {}", h.origin, h.id)));
            hits.sort();
            let picture = shots::paint(&p.ctx, p.shapes.clone(), &p.textures, p.size);
            out.push((format!("{name}, Bild {i}"), picture, hits));
        }
    }
    (out, p.app.stills.reused.get())
}

#[test]
fn a_kept_drawing_looks_like_a_fresh_one() {
    // je eigener Thread: Trefferflächen gehören zum Thread
    let (a, b) = std::thread::scope(|s| {
        let (a, b) = (s.spawn(|| film(false)), s.spawn(|| film(true)));
        (a.join().unwrap(), b.join().unwrap())
    });
    assert!(a.1 > 60, "wird benutzt: {}", a.1);
    // nur der zweite Durchgang eines Bildes, den egui selbst verlangt
    assert!(b.1 < 30, "{}", b.1);
    if let Some(dir) = std::env::var_os("STILLS") {
        for (i, (x, y)) in a.0.iter().zip(&b.0).enumerate() {
            x.1.save(std::path::Path::new(&dir).join(format!("{i:02}-behalten.png"))).unwrap();
            y.1.save(std::path::Path::new(&dir).join(format!("{i:02}-frisch.png"))).unwrap();
        }
    }
    let mut bad = Vec::new();
    for ((name, x, hx), (_, y, hy)) in a.0.iter().zip(&b.0) {
        // Rundung an Kanten: höchstens ein paar Stufen
        let off = x.pixels().zip(y.pixels()).filter(|(p, q)| p.0.iter().zip(&q.0).any(|(a, b)| a.abs_diff(*b) > 6)).count();
        if off > 0 {
            bad.push(format!("{name}: {off} Bildpunkte anders"));
        }
        if hx != hy {
            bad.push(format!("{name}: Trefferflächen anders\n  {hx:?}\n  {hy:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
