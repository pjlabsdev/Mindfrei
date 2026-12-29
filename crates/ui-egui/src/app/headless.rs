use super::*;

/// Tests, die die Datei der eigenen Farben ändern, laufen nacheinander.
pub(super) static COLOR_FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(super) fn app(map: Map) -> Mindfrei {
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings { animations: false, ..Settings::default() });
    let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
    out.textures_delta.clear();
    app.s = Session::new(map);
    app
}

#[test]
fn failed_open_after_discard_keeps_unsaved_changes() {
    let mut app = app(Map::new("Vorher"));
    let root = app.s.map.root;
    app.start_edit(root, false, Some("Noch nicht gespeichert".into()));
    let missing = std::env::temp_dir().join(format!("mindfrei-missing-{}.mm", std::process::id()));
    app.request(Pending::OpenPath(missing.to_string_lossy().into_owned()));
    assert!(app.confirm);
    app.resolve_confirmation(Decision::Discard);
    assert!(app.s.dirty && !app.confirm && !app.allow_close);
    assert_eq!(app.s.map.nodes[root].text, "Noch nicht gespeichert");
    // eine zweite Rückfrage ersetzt die offene nicht
    app.request(Pending::Close);
    app.request(Pending::Template(0));
    assert!(app.confirm && app.pending == Pending::Close);
    app.resolve_confirmation(Decision::Cancel);
    assert!(app.s.dirty && !app.allow_close && app.pending == Pending::None);
}

#[test]
fn failed_save_keeps_dialog_until_retry_and_saves_current_edits() {
    let dir = std::env::temp_dir().join(format!("mindfrei-retry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("neu").join("Plan.mm");
    let mut map = Map::new("Plan");
    let col = map.add_child(map.root, "Planung");
    let card = map.add_child(col, "Alt");
    let mut app = app(map);
    app.s.path = Some(path.clone());
    app.board.edit = Some((card, "Neue Karte".into(), false));
    app.page_rename = Some((0, "Zeitplan".into()));
    app.request(Pending::Close);
    app.resolve_confirmation(Decision::Accept);
    assert!(app.confirm && app.pending == Pending::Close && app.dialog_error.is_some());
    assert!(!app.allow_close && app.s.dirty && !path.exists());
    std::fs::create_dir(dir.join("neu")).unwrap();
    app.resolve_confirmation(Decision::Accept);
    assert!(app.allow_close && !app.s.dirty && !app.confirm && app.dialog_error.is_none());
    let saved = Session::open(&path).unwrap();
    assert!(saved.map.nodes.iter().any(|n| n.alive && n.text == "Neue Karte"));
    assert_eq!(saved.map.title_of_page(), "Zeitplan");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn restart_commits_live_edits_and_preserves_recovered_original() {
    let dir = std::env::temp_dir().join(format!("mindfrei-restart-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let orig = dir.join("Original.mm");
    let backup = dir.join("Sicherung.mm");
    let mut a = app(Map::new("Alt"));
    a.s.save_to(orig.clone()).unwrap();
    a.start_edit(a.s.map.root, false, Some("Neu".into()));
    assert!(!a.s.dirty);
    assert!(a.keep_changes_for_restart());
    assert_eq!(Session::open(&orig).unwrap().map.nodes[0].text, "Neu");
    // wiederhergestellt, aber noch nicht gespeichert: das Original bleibt unberührt
    a.recovery_file = Some(backup.clone());
    std::fs::write(backup.with_extension("txt"), orig.to_string_lossy().as_bytes()).unwrap();
    a.page_rename = Some((0, "Wiederhergestellt".into()));
    assert!(a.keep_changes_for_restart());
    assert!(a.s.dirty);
    assert_eq!(Session::open(&orig).unwrap().map.title_of_page(), "Seite 1");
    assert_eq!(Session::open(&backup).unwrap().map.title_of_page(), "Wiederhergestellt");
    assert_eq!(std::fs::read_to_string(backup.with_extension("txt")).unwrap(), orig.to_string_lossy());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn recovery_preserves_backup_until_successful_save() {
    let dir = std::env::temp_dir().join(format!("mindfrei-recovery-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let mm = dir.join("Sicherung.mm");
    let orig = dir.join("Original.mm");
    let meta = mm.with_extension("txt");
    std::fs::write(&mm, "<defekt>").unwrap();
    std::fs::write(&meta, orig.to_string_lossy().as_bytes()).unwrap();
    let mut app = app(Map::new("Unverändert"));
    app.recovery = Some(orig.to_string_lossy().into_owned());
    app.recovery_file = Some(mm.clone());
    // unlesbare Sicherung: Fehler zeigen, nichts löschen
    app.resolve_recovery(Decision::Accept);
    assert!(app.recovery.is_some() && app.dialog_error.is_some());
    assert_eq!(app.s.map.nodes[app.s.map.root].text, "Unverändert");
    assert!(mm.exists() && meta.exists());
    app.resolve_recovery(Decision::Cancel);
    assert!(mm.exists() && meta.exists());
    app.recovery = Some(orig.to_string_lossy().into_owned());
    app.recovery_file = Some(mm.clone());
    Session::new(Map::new("Gerettet")).save_to(mm.clone()).unwrap();
    app.resolve_recovery(Decision::Accept);
    assert!(app.s.dirty && app.recovery.is_none() && app.recovery_file.is_some());
    assert!(mm.exists() && meta.exists() && !orig.exists());
    assert!(app.save(false));
    assert!(!mm.exists() && !meta.exists() && app.recovery_file.is_none());
    let saved = Session::open(orig).unwrap();
    assert_eq!(saved.map.nodes[saved.map.root].text, "Gerettet");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn fast_drag_stops_before_root_and_undo_restores_position() {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Start");
    map.nodes[id].free = Some((-260.0, 0.0));
    let mut a = app(map);
    a.fit_next = false;
    a.zoom = 1.25;
    a.pan = Vec2::ZERO;
    let ctx = a.ctx.clone().unwrap();
    let frame = |a: &mut Mindfrei, events| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), events, ..Default::default() };
        ctx.run_ui(input, |ui| a.canvas(ui)).textures_delta.clear();
    };
    frame(&mut a, vec![]);
    let layout = a.last_layout.as_ref().unwrap();
    let original = layout.get(id).unwrap().rect;
    let (x, y) = original.center();
    let start = pos2(600.0, 400.0) + a.pan + vec2(x, y) * a.zoom;
    // bis auf die Mitte; dahinter wäre wieder Platz
    let end = start + vec2(325.0, 0.0);
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(&mut a, vec![egui::Event::PointerMoved(start), button(start, true)]);
    frame(&mut a, vec![egui::Event::PointerMoved(end)]);
    frame(&mut a, vec![button(end, false)]);
    frame(&mut a, vec![]);
    let result = a.last_layout.as_ref().unwrap();
    let moved = result.get(id).unwrap().rect;
    assert!(moved.x > original.x);
    assert!((result.get(a.s.map.root).unwrap().rect.x - moved.right() - 6.0).abs() < 0.01);
    assert_eq!(a.s.undo.len(), 1);
    a.undo();
    assert_eq!(a.s.map.nodes[id].free, Some((-260.0, 0.0)));
}

/// Alle Koordinaten der SVG-Elemente (ohne den Hintergrund) und die Größe des Dokuments.
pub(super) fn coords(svg: &str) -> ((f32, f32), Vec<(f32, f32)>) {
    let num = |s: &str| s.trim().parse::<f32>().unwrap_or(f32::NAN);
    let attr = |tag: &str, k: &str| -> Option<f32> {
        let i = tag.find(&format!(" {k}=\""))? + k.len() + 3;
        let j = tag[i..].find('"')? + i;
        Some(num(&tag[i..j]))
    };
    let head = svg.lines().next().unwrap_or_default();
    let size = (attr(head, "width").unwrap_or(0.0), attr(head, "height").unwrap_or(0.0));
    let mut pts = Vec::new();
    for tag in svg.lines().skip(2) {
        if tag.starts_with("<rect") {
            let (x, y, w, h) = (attr(tag, "x"), attr(tag, "y"), attr(tag, "width"), attr(tag, "height"));
            if let (Some(x), Some(y), Some(w), Some(h)) = (x, y, w, h) {
                pts.push((x, y));
                pts.push((x + w, y + h));
            }
        } else if tag.starts_with("<circle") {
            if let (Some(x), Some(y), Some(r)) = (attr(tag, "cx"), attr(tag, "cy"), attr(tag, "r")) {
                pts.push((x - r, y - r));
                pts.push((x + r, y + r));
            }
        } else if tag.starts_with("<text") {
            if let (Some(x), Some(y)) = (attr(tag, "x"), attr(tag, "y")) {
                pts.push((x, y));
            }
        } else if let Some(i) = tag.find(" points=\"").map(|i| i + 9).or_else(|| tag.find(" d=\"").map(|i| i + 4)) {
            let j = tag[i..].find('"').map(|j| j + i).unwrap_or(i);
            let ns: Vec<f32> = tag[i..j]
                .split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
                .filter(|s| !s.is_empty())
                .map(num)
                .collect();
            // bei Kurven liegen die Stützpunkte außerhalb – nur Anfangs- und Endpunkt zählen sicher
            if tag.starts_with("<path") && ns.len() == 8 {
                let [x0, y0, x1, y1, x2, y2, x3, y3] = [ns[0], ns[1], ns[2], ns[3], ns[4], ns[5], ns[6], ns[7]];
                for k in 0..=20 {
                    let t = k as f32 / 20.0;
                    let u = 1.0 - t;
                    let b = |a: f32, b: f32, c: f32, d: f32| a * u * u * u + 3.0 * b * u * u * t + 3.0 * c * u * t * t + d * t * t * t;
                    pts.push((b(x0, x1, x2, x3), b(y0, y1, y2, y3)));
                }
            } else {
                for c in ns.chunks(2) {
                    if let [x, y] = c {
                        pts.push((*x, *y));
                    }
                }
            }
        }
    }
    (size, pts)
}

fn sample_map(layout: LayoutKind) -> Map {
    let mut m = Map::new("Mitte");
    let r = m.root;
    let a = m.add_child(r, "Rechts oben");
    let a1 = m.add_child(a, "Rechts unten tief");
    let b = m.add_child(r, "Links");
    m.nodes[b].side = Side::Left;
    let b1 = m.add_child(b, "Links tief");
    let c = m.add_child(r, "Dritter Ast");
    let c1 = m.add_child(c, "Ganz unten");
    m.nodes[a].boundary = Some("#3366ff".into());
    m.nodes[c].summary = Some("Zusammenfassung".into());
    m.nodes[b].summary = Some("Summe links".into());
    m.nodes[b1].callout = Some("Sprechblase links".into());
    m.nodes[a1].callout = Some("Sprechblase rechts".into());
    m.nodes[c1].callout = Some("Unten".into());
    m.nodes[c].callout = Some("Am Hauptast".into());
    m.nodes[r].callout = Some("An der Mitte\nzweizeilig".into());
    m.arrows.push(crate::model::Arrow { from: a1, to: b1, label: "Beziehung mit langer Beschriftung".into(), color: None, bend: None, look: None });
    m.arrows.push(crate::model::Arrow { from: b1, to: c1, label: String::new(), color: None, bend: None, look: None });
    m.arrows.push(crate::model::Arrow { from: a1, to: c1, label: "kurz".into(), color: None, bend: None, look: None });
    m.style.layout = layout;
    m
}

/// Punkte, Sprechblasen und Beschriftungen der Zusammenfassungen dürfen sich nicht überdecken.
#[test]
fn callouts_and_summaries_do_not_overlap() {
    for layout in LayoutKind::ALL {
        let mut app = app(sample_map(layout));
        let ctx = app.ctx.clone().expect("ctx");
        let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        let lines = app.compute_lines(&painter);
        let l = app.make_layout(&painter, &lines, app.s.map.root);
        let mut boxes: Vec<(String, layout::Rect)> = Vec::new();
        for p in &l.placed {
            boxes.push((format!("Punkt {}", app.s.map.nodes[p.id].text), p.rect));
            if let Some(c) = p.callout {
                boxes.push((format!("Sprechblase an {}", app.s.map.nodes[p.id].text), c));
            }
        }
        for sb in &l.summaries {
            boxes.push((format!("Zusammenfassung an {}", app.s.map.nodes[sb.id].text), sb.label));
        }
        for (i, (na, a)) in boxes.iter().enumerate() {
            for (nb, b) in &boxes[i + 1..] {
                let hit = a.x < b.right() - 0.5 && b.x < a.right() - 0.5 && a.y < b.bottom() - 0.5 && b.y < a.bottom() - 0.5;
                assert!(!hit, "{layout:?}: {na} überdeckt {nb}");
            }
        }
    }
}

/// 3000 Ebenen: Anordnen, Zeichnen und Export laufen auf dem kleinen Test-Stapel (2 MB) ohne Absturz.
#[test]
fn three_thousand_levels() {
    let mut m = Map::new("Mitte");
    let mut id = m.root;
    for i in 0..3000 {
        id = m.add_child(id, &format!("Ebene {i}"));
    }
    m.nodes[id].callout = Some("ganz unten".into());
    if let Some(&c) = m.nodes[m.root].children.first() {
        m.nodes[c].summary = Some("Summe".into());
    }
    let mut app = app(m);
    app.s.map.check_depth().expect("3000 Ebenen erlaubt");
    for layout in [LayoutKind::Mindmap, LayoutKind::OrgChart, LayoutKind::Fishbone] {
        app.s.map.style.layout = layout;
        let svg = app.svg_string(false).expect("svg");
        assert!(svg.matches("<text").count() >= 3000, "{layout:?}");
    }
    let png = render_png(&app.svg_string(false).expect("svg")).expect("png");
    assert!(png.starts_with(b"\x89PNG"));
    // Speichern und wieder öffnen
    let text = crate::mm::write(&app.s.map);
    let back = crate::mm::parse(&text).expect("mm");
    assert_eq!(back.max_depth(), 3000);
    assert!(crate::office::docx(&back).is_ok() && crate::office::xmind(&back).is_ok());
}

/// „Keine Farbe“: Themen ohne Füllung, Bild-Export ohne Hintergrundfläche.
#[test]
fn no_color_fills_and_background() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Ast");
    let a1 = m.add_child(a, "Blatt");
    let mut app = app(m);
    let normal = app.svg_string(false).expect("svg");
    assert!(normal.lines().nth(1).is_some_and(|l| l.starts_with("<rect width=\"100%\"")));
    app.s.map.style.background = Some("none".into());
    app.s.map.style.shape = crate::model::Shape::Rounded;
    for id in [app.s.map.root, a, a1] {
        app.s.map.nodes[id].background = Some("none".into());
    }
    let svg = app.svg_string(false).expect("svg");
    assert!(!svg.contains("<rect width=\"100%\""), "kein Hintergrund");
    // jedes Thema nur als Umriss: keine gefüllten Rechtecke mehr
    let filled = svg.lines().filter(|l| l.starts_with("<rect") && !l.contains("fill=\"none\"")).count();
    assert_eq!(filled, 0, "{svg}");
    let png = render_png(&svg).expect("png");
    let img = image::load_from_memory(&png).expect("png lesbar").to_rgba8();
    assert_eq!(img.get_pixel(0, 0)[3], 0, "Ecke durchsichtig");
    let jpg = convert_image(&png, "jpg").expect("jpg");
    let img = image::load_from_memory(&jpg).expect("jpg lesbar").to_rgb8();
    assert!(img.get_pixel(0, 0)[0] > 240, "JPEG auf Weiß");
    // Ast ohne Farbe: Hauptthema ohne Füllung, neutrale Linie
    app.s.map.nodes[a].background = None;
    app.s.map.nodes[a].color = Some("none".into());
    let t = app.view_theme();
    assert_eq!(draw::branch_color(&app.s.map, &t, a1), draw::mix(t.muted, t.text, 0.3));
    assert!(draw::branch_uncolored(&app.s.map, a1));
}

/// Menüband bei gegebener Fensterbreite zeichnen (zwei Bilder: messen, dann aufteilen).
pub(super) fn ribbon_at(app: &mut Mindfrei, ctx: &egui::Context, width: f32) {
    for _ in 0..3 {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 800.0))), ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| ribbon::show(app, ui));
        out.textures_delta.clear();
    }
}

/// Gewähltes Papierformat: Blatt auf der Arbeitsfläche umschließt die Map im selben
/// Seitenverhältnis wie die PDF-Seite; „Unbegrenzt“ zeigt kein Blatt.
#[test]
fn paper_sheet_matches_print() {
    let mut app = app(sample_map(LayoutKind::Mindmap));
    let ctx = app.ctx.clone().unwrap();
    let painter = egui::Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
    let lines = app.compute_lines(&painter);
    let layout = app.make_layout(&painter, &lines, app.s.map.root);
    assert!(app.sheet_for(&painter, &lines, &layout).is_none());
    app.run("paper.A4");
    app.run("paper.portrait");
    let sh = app.sheet_for(&painter, &lines, &layout).expect("Blatt");
    let b = layout.bounds;
    let map = Rect::from_min_size(pos2(b.x, b.y), vec2(b.w, b.h));
    assert!(sh.inner.expand(0.5).contains_rect(map), "Map ragt über den Rand: {map:?} in {:?}", sh.inner);
    // Originalgröße: ein A4-Blatt ist 595 Punkte der Arbeitsfläche breit
    assert_eq!(sh.sheets.scale, 1.0);
    let a4w = 210.0 * crate::page::MM_TO_PT;
    assert!((sh.block.width() - sh.sheets.cols as f32 * a4w).abs() < 0.5);
    let (svg, sheets) = app.svg_paged().unwrap();
    assert_eq!(sheets, sh.sheets);
    let ((pw, ph), _) = coords(&svg);
    assert!((pw - sh.block.width()).abs() < 0.5 && (ph - sh.block.height()).abs() < 0.5, "SVG {pw}×{ph}, Blätter {:?}", sh.block);
    // PDF hat eine Seite je Blatt
    let pdf = render_pdf_pages(&svg, &sheets).unwrap();
    assert!(String::from_utf8_lossy(&pdf).contains(&format!("/Count {}", sheets.count())));
    // Maßstab 400 %: dieselbe Map braucht mehrere Seiten, das PDF auch
    app.exec("style.paper", json!({"scale": 400}));
    let (svg4, sheets4) = app.svg_paged().unwrap();
    assert!(sheets4.count() > 1);
    let pdf4 = render_pdf_pages(&svg4, &sheets4).unwrap();
    assert!(String::from_utf8_lossy(&pdf4).contains(&format!("/Count {}", sheets4.count())));
    // Maßstab 50 %: Blatt deckt doppelt so viel Arbeitsfläche
    app.exec("style.paper", json!({"scale": 50}));
    let half = app.sheet_for(&painter, &lines, &layout).unwrap();
    assert!((half.block.width() / half.sheets.cols as f32 - 2.0 * a4w).abs() < 1.0);
    // Kopfzeile landet im PDF-SVG
    app.exec("style.paper", json!({"header": ["{titel}", "", "Seite {seite} von {seiten}"]}));
    let (svg, sheets) = app.svg_paged().unwrap();
    assert!(svg.contains(&format!("Seite 1 von {}", sheets.count())));
    // Schriftkopf: im PDF-SVG mit eingesetzten Platzhaltern, die Map rückt von ihm weg
    app.exec("style.paper", json!({"scale": 100, "titleBlock": {"on": true}}));
    let sh = app.sheet_for(&painter, &lines, &layout).unwrap();
    let (svg, sheets) = app.svg_paged().unwrap();
    assert!(svg.contains("Erstellt von") && svg.contains("A4 hoch") && svg.contains(&format!("1 / {}", sheets.count())));
    if sheets.count() == 1 {
        let ((x, y, w, h), _) = sh.setup.title_cells(sh.sheets.page);
        let z = sh.sheets.scale;
        let tb = Rect::from_min_size(pos2(sh.sheets.origin.0 + x / z, sh.sheets.origin.1 + y / z), vec2(w, h) / z);
        assert!(!tb.intersects(map), "Schriftkopf {tb:?} über der Map {map:?}");
    }
    app.run("paper.none");
    assert!(app.sheet_for(&painter, &lines, &layout).is_none());
}

/// Normblatt ISO 7200: Normrahmen mit Feldeinteilung im PDF, Map innerhalb des Rahmens und
/// über dem Schriftkopf, Felder mit eigener Breite; Verwaltung und Galerie zeichnen ohne Fehler.
#[test]
fn norm_sheet_frame_and_layout() {
    let mut app = app(sample_map(LayoutKind::Mindmap));
    let ctx = app.ctx.clone().unwrap();
    let painter = egui::Painter::new(ctx.clone(), egui::LayerId::background(), Rect::EVERYTHING);
    app.run("paper.A3");
    app.exec("style.paper", json!({"orientation": "landscape", "fitOne": true}));
    app.exec("sheet.apply", json!({"id": "iso7200"})).expect("Vorlage");
    let lines = app.compute_lines(&painter);
    let layout = app.make_layout(&painter, &lines, app.s.map.root);
    let sh = app.sheet_for(&painter, &lines, &layout).expect("Blatt");
    assert_eq!(sh.sheets.count(), 1);
    let z = sh.sheets.scale;
    let (ix, iy, iw, ih) = sh.setup.frame.parts(sh.sheets.page).inner;
    let frame = Rect::from_min_size(pos2(sh.sheets.origin.0 + ix / z, sh.sheets.origin.1 + iy / z), vec2(iw, ih) / z);
    let b = layout.bounds;
    let map = Rect::from_min_size(pos2(b.x, b.y), vec2(b.w, b.h));
    assert!(frame.contains_rect(map), "Map {map:?} außerhalb des Rahmens {frame:?}");
    assert!(sh.inner.expand(0.5).contains_rect(map));
    let ((x, y, w, h), cells) = sh.setup.title_cells(sh.sheets.page);
    let tb = Rect::from_min_size(pos2(sh.sheets.origin.0 + x / z, sh.sheets.origin.1 + y / z), vec2(w, h) / z);
    assert!(!tb.intersects(map), "Schriftkopf {tb:?} über der Map {map:?}");
    // Titel 8/12, Sachnummer 4/12 in der ersten Zeile
    assert!((cells[0].w / w - 6.0 / 12.0).abs() < 0.01 && (cells[1].w / w - 3.0 / 12.0).abs() < 0.01);
    let (svg, sheets) = app.svg_paged().unwrap();
    assert!(svg.contains("Sachnummer") && svg.contains("Rechtlicher Eigentümer"));
    // Feldeinteilung: 1–8 und A–F, dicke Rahmenlinie 0,7 mm
    assert!(svg.contains(">8</text>") && svg.contains(">F</text>") && !svg.contains(">G</text>"));
    assert!(svg.contains(&format!("stroke-width=\"{:.2}\"", 0.7 * crate::page::MM_TO_PT)));
    let pdf = render_pdf_pages(&svg, &sheets).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    // ohne Rahmen keine Feldeinteilung
    app.exec("style.paper", json!({"frame": "none"}));
    let (plain, _) = app.svg_paged().unwrap();
    assert!(!plain.contains(">F</text>"));
    // Register, Galerie und Verwaltung zeichnen
    app.exec("style.paper", json!({"frame": "norm"}));
    app.open_title_block(Some(0));
    app.open_sheet_manager(None);
    for _ in 0..3 {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 950.0))), ..Default::default() };
        ctx.run_ui(raw, |ui| app.frame_ui(ui)).textures_delta.clear();
    }
    assert!(app.sheet_dlg.is_some());
    app.open_fields_dialog();
    for _ in 0..2 {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 950.0))), ..Default::default() };
        ctx.run_ui(raw, |ui| app.frame_ui(ui)).textures_delta.clear();
    }
    assert!(matches!(app.sheet_dlg, Some(super::sheet_ui::SheetDlg::Fields(_))));
    app.open_sheet_save();
    for _ in 0..2 {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 950.0))), ..Default::default() };
        ctx.run_ui(raw, |ui| app.frame_ui(ui)).textures_delta.clear();
    }
    assert!(app.sheet_dlg.is_some());
}

/// Schriftkopf: Vorlage wählen öffnet das Kontext-Register, ein Feld wird direkt bearbeitet.
#[test]
fn title_block_tools_edit_field() {
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings::default());
    app.s = Session::new(Map::new("Mitte"));
    app.run("paper.tb.compact");
    assert!(app.tb_tools && app.ribbon_tab == ribbon::TB_TAB);
    app.start_tb_edit(1);
    app.tb_edit.as_mut().unwrap().value = "pj".into();
    app.commit_tb_edit();
    let tb = crate::page::PageSetup::decode(app.s.map.style.page.as_deref().unwrap()).title_block;
    assert_eq!(tb.fields[1], ("Erstellt von".into(), "pj".into()));
    app.close_title_block();
    assert!(!app.tb_tools && app.ribbon_tab == 2);
    // danach ist das Register weg, bis man den Schriftkopf wieder anklickt
    assert!(!app.tb_tab_shown());
    app.open_title_block(None);
    assert!(app.tb_tab_shown() && app.ribbon_tab == ribbon::TB_TAB);
    // ausgeblendet: Register weg
    app.close_title_block();
    app.exec("style.paper", json!({"titleBlock": {"on": false}}));
    assert!(!app.tb_tab_shown());
}

/// Format erscheint nur, solange ein Punkt ausgewählt ist, dessen Aussehen es ändert.
#[test]
fn point_format_tab_only_with_topic_selected() {
    let mut map = Map::new("Mitte");
    let a = map.add_child(map.root, "A");
    let mut app = app(map);
    app.s.sel = a;
    assert!(app.pt_tab_shown());
    // Klick ins Leere: nichts ausgewählt
    app.s.sel = app.s.map.root;
    app.deselected = Some(app.s.sel);
    assert!(!app.pt_tab_shown());
    // wieder ein Punkt gewählt
    app.deselected = None;
    app.s.sel = a;
    assert!(app.pt_tab_shown());
    // nur eine Beziehung gewählt: Format ändert sie nicht
    app.sel_arrow = Some(0);
    assert!(!app.pt_tab_shown());
    app.sel_arrow = None;
    // Schriftkopf in Bearbeitung
    app.tb_tools = true;
    assert!(!app.pt_tab_shown());
    app.tb_tools = false;
    // war das Register offen, springt das Menüband beim Abwählen auf ein festes Register
    app.ribbon_tab = ribbon::PT_TAB;
    app.deselected = Some(app.s.sel);
    ribbon_at(&mut app, &egui::Context::default(), 1360.0);
    assert_ne!(app.ribbon_tab, ribbon::PT_TAB);
    // Zentrales Thema über die Suche (oder Pos1) wieder gewählt: Register ist zurück
    app.search = "Mitte".into();
    app.run_search();
    app.next_hit();
    assert!(app.pt_tab_shown());
    app.deselected = Some(app.s.sel);
    app.run("node.home");
    assert!(app.pt_tab_shown());
    // offene KeyTips des Registers verfallen, sobald es verschwindet
    let ctx = egui::Context::default();
    app.keytips.level = Some((Some(ribbon::PT_TAB), String::new()));
    app.sel_arrow = Some(0);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| keytips::KeyTips::process(&mut app, ui.ctx()));
    out.textures_delta.clear();
    assert!(app.keytips.level.is_none());
    // Nebenansichten kennen keine leere Auswahl und keine Beziehung: Punkt dort gewählt
    app.deselected = Some(app.s.sel);
    app.view = View::Gantt;
    assert!(app.pt_tab_shown());
    app.pick_topic(app.s.map.root);
    app.view = View::Map;
    assert!(app.pt_tab_shown());
}

/// Kleines eingebettetes Bild für Tests (PNG mit Farbverlauf).
pub(super) fn sample_picture() -> String {
    let img = image::RgbImage::from_fn(240, 160, |x, y| image::Rgb([x as u8, y as u8, 200 - (x / 2) as u8]));
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).expect("PNG");
    mindfrei_core::media::embed_bytes(&buf.into_inner()).expect("einbetten")
}

/// Kein Register scrollt quer; jedes passt bei der Standardgröße des Fensters ganz hinein,
/// bei schmalen Fenstern kommen die übrigen Gruppen hinter „Weitere“.
/// Oberflächenschrift lässt sich umschalten; die Map bleibt bei ihrer Schrift.
#[test]
fn ui_font_switch() {
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings::default());
    app.s = Session::new(Map::new("Mitte"));
    let first = |ctx: &egui::Context| ctx.fonts_mut(|f| f.definitions().families[&FontFamily::Proportional][0].clone());
    app.set_ui_font(Some("lato".into()));
    assert_eq!(app.ui_font.as_deref(), Some("Lato"));
    ribbon_at(&mut app, &ctx, 1360.0);
    assert_eq!(first(&ctx), "ui:Lato");
    // Map-Text weiter in Fira Sans
    assert_eq!(draw::family(false), FontFamily::Name(crate::fonts::family_name(crate::fonts::DEFAULT, false).into()));
    app.set_ui_font(Some("keine Schrift".into()));
    assert_eq!(app.ui_font, None);
    app.set_ui_font(Some("Fira Sans".into()));
    ribbon_at(&mut app, &ctx, 1360.0);
    assert_eq!(first(&ctx), "fira");
}

#[test]
fn ribbon_fits_without_scrolling() {
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings::default());
    app.s = Session::new(Map::new("Mitte"));
    // Tabellen-Register brauchen eine ausgewählte Tabelle
    app.s.execute("node.table", json!({"rows": 3, "cols": 3})).unwrap();
    // auch das Kontext-Register „Schriftkopf“
    app.tb_tools = true;
    let root = app.s.map.root;
    app.s.map.nodes[root].image = Some(sample_picture().into());
    let other = app.s.map.add_child(root, "A");
    app.s.map.arrows.push(crate::model::Arrow { from: root, to: other, label: String::new(), color: None, bend: None, look: None });
    let name = ribbon::tab_label;
    let mut wide = Vec::new();
    // Register Ansicht auch in der Gantt-Ansicht (dort ohne die Gruppe Gliederung), dazu ihr eigenes
    for (tab, view) in (0..=ribbon::GR_TAB).map(|t| (t, View::Map)).chain([(5, View::Gantt), (ribbon::GA_TAB, View::Gantt)]) {
        app.ribbon_tab = tab;
        app.view = view;
        // Format steht nur, solange der Schriftkopf nicht gewählt ist
        app.tb_tools = tab < ribbon::PT_TAB;
        app.page_tools = tab == ribbon::PP_TAB;
        app.grid_tools = tab == ribbon::GR_TAB;
        app.sel_arrow = (tab == ribbon::LN_TAB).then_some(0);
        ribbon::take_too_tall();
        ribbon_at(&mut app, &ctx, 4000.0);
        // kein Inhalt ragt in die Gruppennamen darunter
        let tall = ribbon::take_too_tall();
        assert!(tall.is_empty(), "Register {}: Gruppen zu hoch: {tall:?}", name(tab));
        let groups = ribbon::group_widths(&ctx, tab);
        let w: Vec<f32> = groups.iter().map(|g| g.w[0]).collect();
        let total: f32 = w.iter().sum();
        eprintln!("Register {}: {:.0} px, Gruppen {:?}", name(tab), total, w.iter().map(|x| x.round() as i32).collect::<Vec<_>>());
        // Standardfenster 1360 px: Rand des Menübands abgezogen, mit Luft für die breiteren Schriften
        // von macOS und Windows; dort misst der Test sie selbst
        if total > 1360.0 - 36.0 - if crate::ui_font::system_name().is_some() { 10.0 } else { 60.0 } {
            wide.push(format!("{} {total:.0} px", name(tab)));
        }
        assert!(ribbon::pick(&groups, 1360.0 - 36.0).0.iter().all(|l| *l == ribbon::Level::Full));
        ribbon_at(&mut app, &ctx, 760.0);
    }
    assert!(wide.is_empty(), "Register zu breit: {wide:?}");
}

/// Dunkles Farbthema auf eigenem hellem Hintergrund (und umgekehrt): Schrift bleibt lesbar.
#[test]
fn text_readable_on_custom_background() {
    let lum = |c: Color32| 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    for (theme, bg) in [(Some("Nacht"), "#fafafa"), (None, "#1e1e24")] {
        let mut m = sample_map(LayoutKind::Mindmap);
        m.style.theme = theme.map(String::from);
        m.style.background = Some(bg.into());
        let app = app(m);
        let t = app.view_theme();
        let contrast = (lum(t.text) - lum(t.background)).abs();
        assert!(contrast > 120.0, "{theme:?} auf {bg}: Schrift {:?}", t.text);
        assert!((lum(t.muted) - lum(t.background)).abs() > 60.0);
    }
}

#[test]
fn export_all_pages_and_engine_renderer() {
    let mut m = Map::new("Erste");
    m.add_child(m.root, "A");
    let mut app = headless::app(m);
    app.s.execute("page.add", json!({"title": "Zweite"})).unwrap();
    app.s.execute("node.addChild", json!({"text": "B"})).unwrap();
    let before = app.s.map.clone();
    let pngs = app.export_pages("png", &export::Scope::All.into()).unwrap();
    assert_eq!(pngs.len(), 2);
    assert_eq!(app.s.map, before, "Export darf die Seiten nicht umstellen");
    let pdf = app.export_pages("pdf", &export::Scope::All.into()).unwrap();
    assert_eq!(pdf.len(), 1);
    let count = |b: &[u8]| String::from_utf8_lossy(b).matches("/Type /Page\n").count() + String::from_utf8_lossy(b).matches("/Type /Page ").count() + String::from_utf8_lossy(b).matches("/Type /Page/").count();
    assert!(count(&pdf[0]) >= 2 || String::from_utf8_lossy(&pdf[0]).contains("/Count 2"), "zwei PDF-Seiten");
    assert_eq!(app.export_pages("svg", &export::Scope::Current.into()).unwrap().len(), 1);
    // derselbe Zeichenkern über den Engine-Befehl (Kommandozeile, MCP)
    register_renderer();
    let dir = std::env::temp_dir().join(format!("mindfrei-render-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let f = dir.join("karte.png");
    let r = app.s.execute("file.export", json!({"format": "png", "pages": "all", "path": f.to_string_lossy()})).unwrap();
    assert_eq!(r["paths"].as_array().map(|a| a.len()), Some(2));
    assert!(std::fs::read(dir.join("karte-2.png")).unwrap().starts_with(b"\x89PNG"));
    let svg = app.s.execute("file.export", json!({"format": "svg"})).unwrap();
    assert!(svg["content"].as_str().unwrap().starts_with("<svg"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_keeps_relationship_arcs_inside() {
    for layout in LayoutKind::ALL {
        let mut app = app(sample_map(layout));
        // Bild/SVG und Seite für PDF und Druck
        for paged in [false, true] {
            let svg = app.svg_string(paged).expect("svg");
            if std::env::var("DUMP").is_ok() && !paged {
                std::fs::write(format!("/tmp/dump_{layout:?}.png"), render_png(&svg).unwrap_or_default()).ok();
            }
            let ((w, h), pts) = coords(&svg);
            assert!(w > 0.0 && h > 0.0);
            for (x, y) in pts {
                assert!(x >= -0.5 && y >= -0.5 && x <= w + 0.5 && y <= h + 0.5, "{layout:?} (Seite: {paged}): Punkt {x},{y} außerhalb {w}×{h}");
            }
        }
    }
}

/// Jedes Zeichen aus den Texten von Oberfläche und Kern (Symbole, Pfeile, Emoji, Marker)
/// muss eine Glyphe haben, sonst zeichnet egui ein leeres Kästchen.
#[test]
fn every_symbol_has_a_glyph() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut chars = std::collections::BTreeSet::new();
    let mut stack = vec![root.join("ui-egui/src"), root.join("core/src")];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                for line in std::fs::read_to_string(&p).unwrap_or_default().lines() {
                    let code = line.trim_start();
                    if code.starts_with("//") {
                        continue;
                    }
                    // nur Zeichen in Zeichenketten und Zeichenliteralen
                    let mut inside = false;
                    for c in code.chars() {
                        match c {
                            '"' | '\'' => inside = !inside,
                            c if inside && !c.is_ascii() && !c.is_control() && c != '\u{fe0f}' && c != '\u{200d}' => {
                                chars.insert(c);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    assert!(chars.len() > 20, "zu wenige Zeichen gefunden: {chars:?}");
    // was man oft selbst eintippt
    chars.extend("✓✔✗✘★☆→←↑↓↔⇒⚠❤♥☺😀😊👍👎🎉📌📎🔥💡✅❌⭐©®™§°±×÷½¼∞≈≠≤≥√∑∏∫€£¥•…–—„“”‚‘’«»αβγδπΩµ".chars());
    // Chinesisch, Japanisch und Koreanisch kommen aus den Systemschriften (eframe `system_fonts`)
    let cjk = |c: char| matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF);
    chars.retain(|&c| !cjk(c));
    let ctx = egui::Context::default();
    install_fonts(&ctx, None);
    let mut out = ctx.run_ui(egui::RawInput::default(), |_| {});
    out.textures_delta.clear();
    let mut missing = Vec::new();
    for fam in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
        let id = egui::FontId::new(14.0, fam.clone());
        for &c in &chars {
            if !ctx.fonts_mut(|f| f.has_glyph(&id, c)) {
                missing.push(format!("{c} U+{:04X} ({fam:?})", c as u32));
            }
        }
    }
    assert!(missing.is_empty(), "{} Zeichen ohne Glyphe:\n{}", missing.len(), missing.join("\n"));
}

#[test]
fn review_edit() {
    let mut a = app(Map::new("Alpha"));
    let id = a.s.map.root;
    a.s.execute("node.lock",json!({"id":id,"locked":true})).unwrap();
    a.start_edit(id,false,Some("Changed".into()));
    a.commit_edit();
    assert_eq!(a.s.map.nodes[id].text,"Alpha");
}
#[test]
fn review_drag() {
    let mut map = Map::new("Mitte");
    let id = map.add_child(map.root, "Start");
    map.nodes[id].free = Some((-260.0, 0.0));
    let mut a = app(map);
    a.s.execute("node.lock",json!({"id":id,"locked":true})).unwrap();
    a.fit_next = false;
    a.zoom = 1.25;
    a.pan = Vec2::ZERO;
    let ctx = a.ctx.clone().unwrap();
    let frame = |a: &mut Mindfrei, events| {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))), events, ..Default::default() };
        ctx.run_ui(input, |ui| a.canvas(ui)).textures_delta.clear();
    };
    frame(&mut a, vec![]);
    let layout = a.last_layout.as_ref().unwrap();
    let original = layout.get(id).unwrap().rect;
    let (x, y) = original.center();
    let start = pos2(600.0, 400.0) + a.pan + vec2(x, y) * a.zoom;
    let end = start + vec2(650.0, 0.0);
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    frame(&mut a, vec![egui::Event::PointerMoved(start), button(start, true)]);
    frame(&mut a, vec![egui::Event::PointerMoved(end)]);
    frame(&mut a, vec![button(end, false)]);
    frame(&mut a, vec![]);
    assert_eq!(a.s.map.nodes[id].free, Some((-260.0, 0.0)));
}

#[cfg(not(target_arch="wasm32"))]
fn review_dir(id:&str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mf-review-{id}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&d).unwrap();
    d
}

#[test]
#[cfg(not(target_arch="wasm32"))]
fn review_batch() {
    register_renderer();
    let d = review_dir("batch");
    let mut files = vec![];
    for title in ["A","B"] {
        let dst = d.join(title);
        std::fs::create_dir(&dst).unwrap();
        let p = dst.join("Plan.mm");
        Session::new(Map::new(title)).save_to(p.clone()).unwrap();
        files.push(p);
    }
    let out = d.join("out");
    let r = Session::default().execute("file.exportBatch",json!({"files":files,"format":"pdf","dir":out})).unwrap();
    let n = std::fs::read_dir(out).unwrap().count();
    std::fs::remove_dir_all(d).unwrap();
    assert!(!r["written"].as_array().unwrap().is_empty(),"{r}");
    assert_eq!(r["written"].as_array().unwrap().len(),n,"{r}");
}


#[test]
#[cfg(not(target_arch="wasm32"))]
fn review_pages() {
    register_renderer();
    let d = review_dir("pages");
    let mut s = Session::new(Map::new("One"));
    s.execute("page.add",json!({"title":"Two"})).unwrap();
    let p = d.join("Plan.mm");
    s.save_to(p.clone()).unwrap();
    let out = d.join("out");
    let r = s.execute("file.exportBatch",json!({"files":[p],"format":"svg","dir":out,"pages":"all"})).unwrap();
    let actual:Vec<_> = std::fs::read_dir(out).unwrap().map(|e|e.unwrap().file_name()).collect();
    let written = r["written"].as_array().unwrap();
    let exists = written.iter().all(|v|std::path::Path::new(v.as_str().unwrap()).is_file());
    std::fs::remove_dir_all(d).unwrap();
    assert!(exists && written.len()==actual.len() && actual.len()==2,"{r} {actual:?}");
}

#[test]
#[cfg(not(target_arch="wasm32"))]
fn review_numbered() {
    register_renderer();
    let d = review_dir("numbered");
    let mut s = Session::new(Map::new("One"));
    s.execute("page.add",json!({"title":"Two"})).unwrap();
    let existing = d.join("Plan-2.svg");
    std::fs::write(&existing,b"previous").unwrap();
    let r = s.execute("file.export",json!({"path":d.join("Plan.svg"),"format":"svg","pages":"all"}));
    let intact = std::fs::read(&existing).unwrap()==b"previous";
    std::fs::remove_dir_all(d).unwrap();
    assert!(intact,"{r:?}");
}

/// Rückfragen der Vorlagenverwaltung: Esc schließt nur die Rückfrage, dann die Verwaltung.
#[test]
fn sheet_manager_escape_closes_sub_dialog_first() {
    let ctx = egui::Context::default();
    let mut app = Mindfrei::with_settings(&ctx, Settings::default());
    app.exec("sheet.apply", json!({"id": "iso7200"}));
    app.open_title_block(Some(0));
    app.open_sheet_manager(Some("iso7200".into()));
    let frame = |app: &mut Mindfrei, events: Vec<egui::Event>| {
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500.0, 950.0))), events, ..Default::default() };
        ctx.run_ui(raw, |ui| app.frame_ui(ui)).textures_delta.clear();
    };
    let esc = || vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
    if let Some(super::sheet_ui::SheetDlg::Manage(m)) = &mut app.sheet_dlg {
        m.sub = Some(super::sheet_ui::Sub::Rename("x".into()));
    }
    for _ in 0..3 {
        frame(&mut app, vec![]);
    }
    frame(&mut app, esc());
    match &app.sheet_dlg {
        Some(super::sheet_ui::SheetDlg::Manage(m)) => assert!(m.sub.is_none(), "Esc schließt die Rückfrage"),
        _ => panic!("Verwaltung muss offen bleiben"),
    }
    frame(&mut app, vec![]);
    frame(&mut app, esc());
    assert!(app.sheet_dlg.is_none(), "zweites Esc schließt die Verwaltung");
}

#[test]
fn a_file_changed_elsewhere_is_not_overwritten_silently() {
    let dir = std::env::temp_dir().join(format!("mindfrei-konflikt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let f = dir.join("plan.mm");
    let title = |s: &Session| s.map.nodes[s.map.root].text.clone();
    let mut a = app(Map::new("Alt"));
    a.s.save_to(f.clone()).unwrap();
    let mut other = Session::open(&f).unwrap();
    other.execute("node.edit", json!({"path": "", "newText": "Assistent"})).unwrap();
    other.execute("file.save", json!({})).unwrap();
    a.exec("node.edit", json!({"path": "", "newText": "Ich"}));
    assert!(!a.save(false) && a.disk_conflict && a.s.dirty);
    assert_eq!(title(&Session::open(&f).unwrap()), "Assistent");
    // Abbrechen: nichts geschrieben, AutoSpeichern fragt nicht in jedem Bild neu
    a.resolve_disk_conflict(Decision::Cancel);
    assert!(!a.disk_conflict && a.s.dirty && a.autosave_pause_until.is_infinite());
    // beim Schließen: Speichern → Rückfrage → Überschreiben → schließt
    a.request(Pending::Close);
    a.resolve_confirmation(Decision::Accept);
    assert!(a.confirm && a.disk_conflict && !a.allow_close);
    a.resolve_disk_conflict(Decision::Discard);
    assert!(a.allow_close && !a.confirm && !a.s.dirty && a.autosave_pause_until == 0.0);
    assert_eq!(title(&Session::open(&f).unwrap()), "Ich");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Anzeigeprogramme zeigen im Fenster den Titel der Mindmap statt des Dateinamens.
#[test]
fn the_pdf_carries_the_title() {
    let mut a = app(sample_map(LayoutKind::Mindmap));
    let root = a.s.map.root;
    for (topic, title) in [("Übersicht\n2026 (Entwurf)", "Übersicht 2026 (Entwurf)"), ("Plan", "Plan")] {
        a.s.map.nodes[root].text = topic.into();
        let pdf = a.export_pages("pdf", &Default::default()).unwrap().remove(0);
        let doc = lopdf::Document::load_mem(&pdf).unwrap();
        let info = doc.trailer.get(b"Info").and_then(|i| doc.dereference(i)).unwrap().1.as_dict().unwrap();
        assert_eq!(lopdf::decode_text_string(info.get(b"Title").unwrap()).unwrap(), title);
        let shown = doc.catalog().unwrap().get(b"ViewerPreferences").unwrap().as_dict().unwrap().get(b"DisplayDocTitle").unwrap();
        assert!(shown.as_bool().unwrap());
        assert_eq!(doc.get_pages().len(), 1);
    }
    // was sich nicht lesen lässt, bleibt unverändert
    assert_eq!(titled_pdf(b"kein PDF".to_vec(), "x", &Default::default(), &[], "de"), b"kein PDF");
}

/// Im Dateimanager verschoben oder gelöscht: fragen, statt am alten Ort eine zweite Datei anzulegen.
#[test]
fn a_file_moved_elsewhere_does_not_come_back_silently() {
    let dir = std::env::temp_dir().join(format!("mindfrei-verschoben-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let f = dir.join("plan.mm");
    let mut a = app(Map::new("Plan"));
    a.s.save_to(f.clone()).unwrap();
    std::fs::rename(&f, dir.join("woanders.mm")).unwrap();
    a.exec("node.addMain", json!({"text": "Neu"}));
    assert!(!a.save(false) && a.disk_conflict && a.disk_gone && a.s.dirty && !f.exists());
    a.resolve_disk_conflict(Decision::Cancel);
    assert!(!f.exists() && a.s.dirty && a.autosave_pause_until.is_infinite());
    assert!(!a.save(false) && a.disk_gone);
    a.resolve_disk_conflict(Decision::Discard);
    assert!(f.exists() && !a.s.dirty && a.autosave_pause_until == 0.0);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Neues Thema mit Esc abbrechen, während die Übersichtskarte offen ist: sie zeichnete den
/// zurückgenommenen Punkt noch und stürzte ab.
#[test]
fn cancelling_a_new_topic_with_the_minimap_open() {
    let mut a = app(sample_map(LayoutKind::Logic));
    let ctx = a.ctx.clone().unwrap_or_default();
    a.minimap = true;
    let count = a.s.map.nodes.len();
    let mut time = 0.0;
    let mut frame = |a: &mut Mindfrei, events: Vec<egui::Event>| {
        time += 0.05;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))), time: Some(time), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| a.canvas(ui));
        out.textures_delta.clear();
    };
    frame(&mut a, vec![]);
    a.add_child();
    frame(&mut a, vec![]);
    assert_eq!(a.s.map.nodes.len(), count + 1);
    frame(&mut a, vec![egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert!(a.edit.is_none());
    assert_eq!(a.s.map.nodes.len(), count);
}

/// Die Gliederung zeichnet nur sichtbare Zeilen, rollt aber weiter zu jedem Thema.
#[test]
fn outline_scrolls_to_far_topics() {
    let mut m = Map::new("Mitte");
    let ids: Vec<_> = (0..400).map(|i| m.add_child(m.root, &format!("Zeile {i}"))).collect();
    let mut a = app(m);
    let ctx = a.ctx.clone().unwrap_or_default();
    let mut time = 0.0;
    let mut texts = |a: &mut Mindfrei| {
        time += 0.5;
        let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))), time: Some(time), ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| a.outline_view(ui));
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None }).collect::<Vec<_>>()
    };
    let first = texts(&mut a);
    assert!(first.iter().any(|t| t == "Zeile 3") && first.len() < 80, "{} Texte", first.len());
    a.center_on = Some(ids[390]);
    for _ in 0..6 {
        texts(&mut a);
    }
    let last = texts(&mut a);
    assert!(last.iter().any(|t| t == "Zeile 390"), "nicht gerollt: {last:?}");
}

/// Die Gliederung zeigt das Textformat der Themen, am Bildschirm wie auf dem Papier.
#[test]
fn outline_shows_the_text_format() {
    let mut m = Map::new("Mitte");
    let (plain, a, b) = (m.add_child(m.root, "Schlicht"), m.add_child(m.root, "Zwei Worte"), m.add_child(m.root, &"Langer Text ".repeat(40)));
    let mut app = app(m);
    app.exec("node.font", json!({"id": a, "italic": true, "caps": "all", "letterSpacing": 2, "underline": "words", "strike": "double"}));
    app.exec("node.font", json!({"id": b, "underline": true}));
    app.s.sel = plain;
    app.run("view.outline");
    let ctx = app.ctx.clone().unwrap_or_default();
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))), ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| app.outline_view(ui));
    out.textures_delta.clear();
    let format = |text: &str| out.shapes.iter().find_map(|s| if let egui::Shape::Text(t) = &s.shape { (t.galley.text() == text).then(|| t.galley.job.sections[0].format.clone()) } else { None });
    let (f, g) = (format("ZWEI WORTE").expect("Großbuchstaben"), format("Schlicht").expect("schlicht"));
    assert!(f.italics && f.extra_letter_spacing > 0.0 && !g.italics && g.extra_letter_spacing == 0.0);
    let sel = app.export_selection().unwrap();
    let svg = app.drawn(&sel, false).unwrap().remove(0).0;
    if let Some(to) = std::env::var_os("SHOTS") {
        std::fs::write(std::path::Path::new(&to).join("gliederung.png"), render_png(&svg).unwrap()).unwrap();
    }
    let line = svg.lines().find(|l| l.contains(">ZWEI WORTE<")).expect("auf dem Papier");
    assert!(line.contains("matrix(1 0 -0.25") && line.contains("letter-spacing"), "{line}");
    // je Wort eine Linie, zwei Striche durch beide, dazu eine Linie je Zeile des langen Texts
    let lines = svg.lines().filter(|l| l.starts_with("<polyline") || l.starts_with("<line") || l.starts_with("<path")).count();
    assert!(lines >= 2 + 2 + 3, "{lines} Linien\n{svg}");
}
