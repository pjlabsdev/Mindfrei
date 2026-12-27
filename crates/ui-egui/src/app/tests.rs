use super::*;

#[test]
fn wrap_breaks_on_words() {
    let w = |s: &str| s.chars().count() as f32 * 10.0;
    let l = draw::wrap_text("eins zwei drei vier", 95.0, &w);
    assert_eq!(l, vec!["eins zwei", "drei vier"]);
    let l = draw::wrap_text("a\nb", 1000.0, &w);
    assert_eq!(l, vec!["a", "b"]);
}

/// Eine lange Adresse oder ein Satz ohne Leerzeichen macht den Punkt nicht beliebig breit.
#[test]
fn wrap_cuts_what_has_no_spaces() {
    let w = |s: &str| s.chars().count() as f32 * 10.0;
    let address = "https://example.org/ordner/unterordner/noch-einer/seite.html?name=wert&zweiter=wert";
    let l = draw::wrap_text(&format!("Siehe {address} dort"), 230.0, &w);
    assert_eq!(l, ["Siehe", "https://example.org/", "ordner/unterordner/", "noch-einer/seite.html?", "name=wert&zweiter=wert", "dort"]);
    let l = draw::wrap_text(&"日本語".repeat(20), 230.0, &w);
    assert!(l.len() == 3 && l.concat() == "日本語".repeat(20) && l.iter().all(|x| w(x) <= 230.0), "{l:?}");
    // ein langes Wort bleibt ganz
    let word = "Donaudampfschifffahrtsgesellschaft";
    assert_eq!(draw::wrap_text(word, 230.0, &w), [word]);
}

/// Der schnelle Umbruch (Wortbreiten schätzen, nur nahe der Grenze genau messen) bricht mit
/// der echten Schrift genau wie das Messen jedes Zeilenanfangs.
#[test]
fn fast_wrap_matches_exact_wrap() {
    fn exact(text: &str, max: f32, width: &dyn Fn(&str) -> f32) -> Vec<String> {
        let mut out = Vec::new();
        for para in text.split('\n') {
            let mut line = String::new();
            for word in para.split(' ') {
                let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if !line.is_empty() && width(&cand) > max {
                    out.push(std::mem::take(&mut line));
                    line = word.to_string();
                } else {
                    line = cand;
                }
            }
            out.push(line);
        }
        out
    }
    let app = super::headless::app(Map::new("x"));
    let ctx = app.ctx.clone().expect("ctx");
    let words = ["Blatt", "mit", "längerem", "Text,", "der", "umbricht", "WWW", "iii", "Äpfel", "Übergröße", "AV", "To", "fi", "", "Kostenvoranschlag", "a", "Rückmeldung", "einholen", "1.2.3", "–", "Ziele"];
    let mut n = 0;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        let painter = ui.painter();
        for seed in 0..300u32 {
            let k = 3 + (seed as usize * 7) % 9;
            let text: Vec<&str> = (0..k).map(|i| words[(seed as usize * 13 + i * 5 + i * i) % words.len()]).collect();
            let text = text.join(" ");
            let (size, bold) = ([11.0, 13.0, 15.0, 18.0][seed as usize % 4], seed % 3 == 0);
            let w = |s: &str| app.widths.width_in(painter, None, s, size, bold);
            for max in [60.0, 95.0, 120.0, 160.0, 200.0, 240.0] {
                assert_eq!(draw::wrap_text(&text, max, &w), exact(&text, max, &w), "{text:?} bei {max}");
                n += 1;
            }
        }
    });
    out.textures_delta.clear();
    assert_eq!(n, 1800);
}

/// Sichtprüfung: `MINDFREI_RENDER_DIR=/tmp/x cargo test -p mindfrei-ui-egui render_layouts`
#[test]
fn render_layouts() {
    let theme = crate::theme::themes().into_iter().next().expect("Thema");
    for kind in crate::model::LayoutKind::ALL {
        let mut m = crate::model::Map::new("Projekt");
        for (i, t) in ["Planung", "Umsetzung", "Prüfung", "Abschluss", "Risiken", "Team"].iter().enumerate() {
            let b = m.add_child(m.root, t);
            m.nodes[b].side = if i % 2 == 0 { crate::model::Side::Right } else { crate::model::Side::Left };
            for j in 0..(1 + i % 3) {
                let c = m.add_child(b, &format!("{t} {}", j + 1));
                if j == 0 && i % 2 == 0 {
                    m.add_child(c, "Detail");
                }
            }
        }
        m.style.layout = kind;
        let svg = draw::standalone_svg(&m, &theme, &draw::NoImages);
        assert!(svg.starts_with("<svg"));
        if let Ok(dir) = std::env::var("MINDFREI_RENDER_DIR") {
            let png = render_png(&svg).expect("PNG");
            std::fs::write(format!("{dir}/{}.png", kind.id()), png).expect("schreiben");
        }
    }
}

/// Formeln, Tabellen, Cliparts und eingebettete Bilder in Bildschirm- und SVG-Ausgabe
#[test]
fn render_content() {
    let theme = crate::theme::themes().into_iter().next().expect("Thema");
    let mut s = crate::engine::Session::new(crate::model::Map::new("Inhalte"));
    let r = s.map.root;
    let a = s.map.add_child(r, "Formel");
    s.execute("node.formula", serde_json::json!({"id": a, "tex": "\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}"})).expect("Formel");
    let b = s.map.add_child(r, "Tabelle");
    s.execute("node.table", serde_json::json!({"id": b, "csv": "Monat;Umsatz;Ziel\nJänner;12.400;12.000\nFebruar;9.800;12.000"})).expect("Tabelle");
    let c = s.map.add_child(r, "Cliparts");
    for (i, (name, _)) in crate::media::CLIPARTS.iter().enumerate() {
        let k = s.map.add_child(c, name);
        s.execute("node.clipart", serde_json::json!({"id": k, "name": name})).expect("Clipart");
        if i > 40 {
            break;
        }
    }
    let img = image::RgbImage::from_fn(64, 40, |x, y| image::Rgb([(x * 4) as u8, (y * 6) as u8, 160]));
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).expect("PNG");
    let d = s.map.add_child(r, "Bild");
    s.map.nodes[d].image = Some(crate::media::embed_bytes(&buf.into_inner()).expect("einbetten").into());
    let f = s.map.add_child(r, "");
    s.execute("node.formula", serde_json::json!({"id": f, "tex": "\\sqrt{a^2+b^2}"})).expect("Formel");
    s.map.style.layout = crate::model::LayoutKind::Logic;
    let images = draw::ImageCache::default();
    let svg = draw::standalone_svg(&s.map, &theme, &images);
    assert!(svg.contains("data:image/png;base64,"), "eingebettetes Bild im SVG");
    assert!(svg.contains("Jänner") && svg.contains("∑"));
    if let Ok(dir) = std::env::var("MINDFREI_RENDER_DIR") {
        std::fs::write(format!("{dir}/inhalte.png"), render_png(&svg).expect("PNG")).expect("schreiben");
    }
}

/// Designvorlagen wie EdrawMind: jedes Design zeichnet Mitte, Hauptäste und Unterpunkte in
/// seinen Farben. Sichtprüfung: `MINDFREI_RENDER_DIR=/tmp/x cargo test -p mindfrei-ui-egui render_designs`
#[test]
fn render_designs() {
    for d in mindfrei_core::edraw::designs() {
        let mut s = crate::engine::Session::new(crate::model::Map::new("Hauptidee"));
        let r = s.map.root;
        for (i, t) in ["Planung", "Umsetzung", "Prüfung", "Abschluss"].iter().enumerate() {
            let b = s.map.add_child(r, t);
            s.map.nodes[b].side = if i < 2 { crate::model::Side::Right } else { crate::model::Side::Left };
            for j in 0..2 {
                let c = s.map.add_child(b, &format!("Punkt {}", j + 1));
                if i == 0 && j == 0 {
                    s.map.add_child(c, "Detail");
                }
            }
        }
        s.execute("style.design", serde_json::json!({"name": d.name})).expect("Design");
        assert_eq!(s.map.style.design, Some(d.id));
        let (dd, pal) = draw::design_of(&s.map).expect("Design der Map");
        let theme = dd.theme(pal);
        let svg = draw::standalone_svg(&s.map, &theme, &draw::NoImages);
        // Hintergrund des Designs
        assert!(svg.contains(&crate::theme::to_hex(theme.background)), "{}: Hintergrund", d.name);
        if let Ok(dir) = std::env::var("MINDFREI_RENDER_DIR") {
            let png = render_png(&svg).expect("PNG");
            std::fs::write(format!("{dir}/design-{:03}-{}.png", d.id, d.name.replace(' ', "_")), png).expect("schreiben");
        }
    }
}

/// Vergleich mit den Vorschaubildern von EdrawMind: `MINDFREI_THUMB_DIR=/tmp/x cargo test -p mindfrei-ui-egui render_thumbs`
#[test]
fn render_thumbs() {
    let Ok(dir) = std::env::var("MINDFREI_THUMB_DIR") else { return };
    for d in mindfrei_core::edraw::designs() {
        let mut s = crate::engine::Session::new(crate::model::Map::new("Hauptthema"));
        let r = s.map.root;
        let a = s.map.add_child(r, "Thema");
        for _ in 0..2 {
            s.map.add_child(a, "Unterthema");
        }
        s.map.nodes[a].summary = Some("Zusammenf.".into());
        let m = s.map.add_child(r, "Thema");
        s.map.nodes[m].callout = Some("Callout".into());
        let c = s.map.add_child(r, "Thema");
        s.map.nodes[c].boundary = Some(String::new());
        for _ in 0..2 {
            s.map.add_child(c, "Unterthema");
        }
        s.execute("style.design", serde_json::json!({"name": d.name})).expect("Design");
        s.map.style.layout = crate::model::LayoutKind::Logic;
        let (dd, pal) = draw::design_of(&s.map).expect("Design der Map");
        let theme = dd.theme(pal);
        let svg = draw::standalone_svg(&s.map, &theme, &draw::NoImages);
        std::fs::write(format!("{dir}/{}.png", d.id), render_png(&svg).expect("PNG")).expect("schreiben");
    }
}

/// Alle eigenen Formen nebeneinander: `MINDFREI_SHAPES_PNG=/tmp/formen.png cargo test -p mindfrei-ui-egui render_shapes`
#[test]
fn render_shapes() {
    let Ok(out) = std::env::var("MINDFREI_SHAPES_PNG") else { return };
    let mut s = crate::engine::Session::new(crate::model::Map::new("Formen"));
    let r = s.map.root;
    for k in mindfrei_core::more::SHAPES {
        let c = s.map.add_child(r, k);
        s.execute("node.shape", serde_json::json!({"id": c, "shape": k})).expect("Form");
    }
    let theme = crate::theme::themes().into_iter().next().expect("Thema");
    let svg = draw::standalone_svg(&s.map, &theme, &draw::NoImages);
    std::fs::write(out, render_png(&svg).expect("PNG")).expect("schreiben");
}

/// Sichtprüfung einer Datei: `MINDFREI_RENDER_FILE=x.emmx MINDFREI_RENDER_DIR=/tmp/x cargo test -p mindfrei-ui-egui render_file`
#[test]
fn render_file() {
    let (Ok(file), Ok(dir)) = (std::env::var("MINDFREI_RENDER_FILE"), std::env::var("MINDFREI_RENDER_DIR")) else { return };
    let theme = crate::theme::themes().into_iter().next().expect("Thema");
    let s = crate::engine::Session::open(&file).expect("öffnen");
    let images = draw::ImageCache::default();
    let mut m = s.map.clone();
    for p in 0..m.page_count() {
        m.switch_page(p).expect("Seite");
        let svg = draw::standalone_svg(&m, &theme, &images);
        std::fs::write(format!("{dir}/datei-{p}.png"), render_png(&svg).expect("PNG")).expect("schreiben");
    }
}

#[test]
fn sanitize_names() {
    assert_eq!(sanitize("NISG 2026 / Lactosan"), "NISG 2026 Lactosan");
    assert_eq!(sanitize(""), "Mindmap");
}
#[test]
fn canvas_mode_separate_from_ui() {
    // ältere Einstellungen ohne Feld: Arbeitsfläche hell, Oberfläche unverändert
    let s: Settings = serde_json::from_str(r#"{"ui_mode":"Dark"}"#).unwrap_or_default();
    assert!(s.ui_mode == UiMode::Dark && s.canvas_mode == CanvasMode::Light);
    let j = serde_json::to_string(&Settings { canvas_mode: CanvasMode::FollowUi, ..Settings::default() }).unwrap_or_default();
    let back: Settings = serde_json::from_str(&j).unwrap_or_default();
    assert!(back.canvas_mode == CanvasMode::FollowUi);
}

/// Tabellen mit Formatvorlage, Rahmen, Ausrichtung, Textrichtung und Umbruch in der Bildausgabe.
/// Sichtprüfung: `MINDFREI_RENDER_DIR=/tmp/x cargo test -p mindfrei-ui-egui render_tables`
#[test]
fn render_tables() {
    use serde_json::json;
    let theme = crate::theme::themes().into_iter().next().expect("Thema");
    let mut s = crate::engine::Session::new(crate::model::Map::new("Tabellen"));
    let r = s.map.root;
    for (i, (fam, name)) in mindfrei_core::table::FAMILIES.iter().enumerate() {
        let b = s.map.add_child(r, name);
        s.map.nodes[b].side = if i % 2 == 0 { crate::model::Side::Right } else { crate::model::Side::Left };
        s.execute("node.table", json!({"id": b, "csv": "Monat;Umsatz;Ziel\nJänner;12.400;12.000\nFebruar;9.800;12.000\nMärz;14.100;12.000"})).expect("Tabelle");
        s.execute("table.formula", json!({"id": b, "row": 3, "col": 1, "formula": "=SUM(ABOVE)"})).expect("Formel");
        s.execute("table.style", json!({"id": b, "style": format!("{fam}-{}", i % 7), "total": i % 2 == 1, "firstCol": true})).expect("Vorlage");
    }
    let x = s.map.add_child(r, "Frei gestaltet");
    s.execute("node.table", json!({"id": x, "cells": [["Gedreht", "Ein langer Satz, der in der festen Spaltenbreite umbricht"], ["", "Donaudampfschifffahrtsgesellschaft"], ["zwei\nZeilen", "rechts unten"]]})).expect("Tabelle");
    s.execute("table.merge", json!({"id": x, "row": 0, "col": 0, "rows": 2})).expect("verbinden");
    s.execute("table.format", json!({"id": x, "row": 0, "col": 0, "turn": 270, "align": "center"})).expect("drehen");
    s.execute("table.width", json!({"id": x, "col": 1, "width": 120})).expect("Breite");
    s.execute("table.height", json!({"id": x, "row": 2, "height": 70})).expect("Höhe");
    s.execute("table.format", json!({"id": x, "row": 2, "col": 1, "align": "right", "valign": "bottom", "italic": true, "underline": true, "strike": true})).expect("Format");
    s.execute("table.border", json!({"id": x, "row": 0, "col": 0, "rows": 3, "cols": 2, "which": "outside", "line": "double", "width": 2.25, "color": "#ffffff"})).expect("Rahmen");
    s.execute("table.border", json!({"id": x, "row": 0, "col": 0, "rows": 3, "cols": 2, "which": "insideH", "line": "dashed", "color": "#ffffff"})).expect("Rahmen");
    s.execute("table.border", json!({"id": x, "row": 0, "col": 0, "rows": 3, "cols": 2, "which": "insideV", "line": "dotted", "color": "#ffffff"})).expect("Rahmen");
    let svg = draw::standalone_svg(&s.map, &theme, &draw::ImageCache::default());
    assert!(svg.contains("rotate(270") && svg.contains("22.200") && !svg.contains(">Donaudampfschifffahrtsgesellschaft<"));
    if let Ok(dir) = std::env::var("MINDFREI_RENDER_DIR") {
        std::fs::write(format!("{dir}/tabellen.png"), render_png(&svg).expect("PNG")).expect("schreiben");
    }
}

/// Jede Designvorlage und jedes Farbthema sieht in jedem Modus gleich aus: Bildschirm, Galerie,
/// Export der App und Export ohne App. Nur Mindmaps ohne Vorlage folgen dem Papier.
/// Sichtprüfung: `MINDFREI_MODE_DIR=/tmp/x cargo test -p mindfrei-ui-egui designs_look_the_same`
#[test]
fn designs_look_the_same_in_every_mode() {
    const MODES: [(UiMode, CanvasMode); 5] = [
        (UiMode::Light, CanvasMode::Light),
        (UiMode::Light, CanvasMode::Dark),
        (UiMode::Dark, CanvasMode::Light),
        (UiMode::Dark, CanvasMode::Dark),
        (UiMode::Dark, CanvasMode::FollowUi),
    ];
    let dir = std::env::var("MINDFREI_MODE_DIR").ok();
    let mut app = headless::app(crate::model::Map::new("Projekt"));
    let r = app.s.map.root;
    for (i, t) in ["Planung", "Umsetzung", "Prüfung", "Abschluss", "Kosten", "Team"].iter().enumerate() {
        let b = app.s.map.add_child(r, t);
        app.s.map.nodes[b].side = if i < 3 { crate::model::Side::Right } else { crate::model::Side::Left };
        for j in 0..2 {
            let c = app.s.map.add_child(b, &format!("Punkt {}", j + 1));
            if i % 3 == 0 && j == 0 {
                app.s.map.add_child(c, "Detail");
            }
        }
        match i {
            1 => app.s.map.nodes[b].callout = Some("Hinweis".into()),
            2 => app.s.map.nodes[b].boundary = Some(String::new()),
            4 => app.s.map.nodes[b].summary = Some("Summe".into()),
            _ => {}
        }
    }
    // eigene Farben gehören dazu: auch sie bleiben, wie sie gewählt sind
    let (b, c) = (app.s.map.nodes[r].children[0], app.s.map.nodes[r].children[3]);
    app.s.map.nodes[b].color = Some("#102040".into());
    app.s.map.nodes[c].text_color = Some("#f4f4f4".into());
    app.s.map.style.gradient = Some("#203050".into());
    let looks = |app: &mut Mindfrei| -> Vec<(String, String)> {
        MODES
            .iter()
            .map(|&(ui, paper)| {
                (app.ui_mode, app.canvas_mode) = (ui, paper);
                (to_hex(app.style_theme(&app.s.map.style).background), app.svg_string(false).expect("SVG"))
            })
            .collect()
    };
    let same = |app: &mut Mindfrei, name: &str| {
        let seen = looks(app);
        assert!(seen.iter().all(|l| *l == seen[0]), "{name}: überall gleich");
        assert!(seen[0].1.contains(&seen[0].0) && !seen[0].1.contains("NaN"), "{name}: Hintergrund");
        assert!(!app.paper_counts() && !app.gate("view.paperDark").open(), "{name}: Papier ohne Wirkung");
        seen.into_iter().next().expect("Bild").1
    };
    for d in mindfrei_core::edraw::designs() {
        app.s.execute("style.design", serde_json::json!({"name": d.id.to_string()})).expect("Design");
        let svg = same(&mut app, d.name);
        if let Some(dir) = &dir {
            std::fs::write(format!("{dir}/{:04}.svg", d.id), &svg).expect("schreiben");
        }
    }
    app.s.map.style.design = None;
    app.s.map.style.palette = None;
    for t in crate::theme::themes() {
        app.s.map.style.theme = Some(t.name.into());
        same(&mut app, t.name);
    }
    app.s.map.style.theme = None;
    let seen = looks(&mut app);
    assert!(app.paper_counts() && seen[0] == seen[2] && seen[1] == seen[3] && seen[0] != seen[1], "ohne Vorlage gilt das Papier");
}

/// `file.export` mit `paper` stellt das Papier einer Mindmap ohne Vorlage um; Vorlagen bleiben.
#[test]
fn export_command_takes_the_paper() {
    register_renderer();
    let mut s = crate::engine::Session::new(crate::model::Map::new("Projekt"));
    let svg = |s: &mut crate::engine::Session, p: serde_json::Value| s.execute_headless("file.export", p).map(|v| v["content"].as_str().unwrap_or_default().to_string());
    let three = |s: &mut crate::engine::Session| [json!({"format": "svg"}), json!({"format": "svg", "paper": "light"}), json!({"format": "svg", "paper": "dark"})].map(|p| svg(s, p).expect("SVG"));
    let [own, light, dark] = three(&mut s);
    assert!(own == light && own != dark);
    s.execute("style.design", json!({"name": "Sternbild"})).expect("Design");
    let [own, light, dark] = three(&mut s);
    assert!(own == light && own == dark);
    assert!(svg(&mut s, json!({"format": "svg", "paper": "grau"})).is_err());
}

/// Die Umschalter für Hell und Dunkel zeigen den aktiven Zustand, Oberfläche und Papier getrennt.
#[test]
fn mode_icons_follow_the_active_mode() {
    use icons::Icon;
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings { ui_mode: UiMode::Light, canvas_mode: CanvasMode::Light, ..Settings::default() });
    let mut now = |cmd: &str| {
        if !cmd.is_empty() {
            app.run(cmd);
        }
        ctx.run_ui(Default::default(), |ui| app.frame_ui(ui)).textures_delta.clear();
        (icons::current(Icon::UiMode), icons::current(Icon::PaperMode))
    };
    assert_eq!(now(""), (Icon::Sun, Icon::PaperLight));
    assert_eq!(now("view.darkMode"), (Icon::Moon, Icon::PaperLight));
    assert_eq!(now("view.paperToggle"), (Icon::Moon, Icon::PaperDark));
    assert_eq!(now("view.uiLight"), (Icon::Sun, Icon::PaperDark));
    assert_eq!(now("view.paperUi"), (Icon::Sun, Icon::PaperLight));
    assert_eq!(now("view.uiDark"), (Icon::Moon, Icon::PaperDark));
}
