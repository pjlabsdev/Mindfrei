use super::*;
use mindfrei_core::edraw::own;

fn session(id: u16) -> crate::engine::Session {
    let mut s = crate::engine::Session::new(Map::new("Neue Wege"));
    let r = s.map.root;
    for (i, t) in ["Ideen sammeln", "Team", "Zeitplan", "Budget", "Werkzeuge", "Ausblick"].iter().enumerate() {
        let b = s.map.add_child(r, t);
        s.map.nodes[b].side = if i < 3 { crate::model::Side::Right } else { crate::model::Side::Left };
        for (j, c) in ["Erster Schritt", "Fragen klären", "Ergebnis"].iter().enumerate().take(2 + i % 2) {
            let k = s.map.add_child(b, c);
            if j == 0 && i % 3 == 0 {
                s.map.add_child(k, "Detail");
            }
        }
    }
    s.execute("style.design", serde_json::json!({"name": id.to_string()})).expect("Design");
    s
}

fn svg(map: &Map) -> String {
    let (d, pal) = design_of(map).expect("Design");
    standalone_svg(map, &d.theme(pal), &NoImages)
}

/// Jedes eigene Design zeichnet in jeder Anordnung einen Hintergrund und gültige Zahlen, und der
/// Hintergrund lässt sich abschalten.
/// Sichtprüfung: `MINDFREI_MOTIF_DIR=/tmp/x cargo test -p mindfrei-ui-egui motif`
#[test]
fn every_motif_draws_in_every_layout() {
    let dir = std::env::var("MINDFREI_MOTIF_DIR").ok();
    for d in mindfrei_core::edraw::designs().iter().filter(|d| own::motif(d.id).is_some()) {
        let mut s = session(d.id);
        assert_eq!(s.map.style.texture.as_deref(), own::backdrop(d.id).then_some("design"));
        assert_eq!(s.map.style.font.as_deref(), own::font(d.id));
        // Speichern und Laden behält alles
        let back = crate::model::MapStyle::decode(&s.map.style.encode());
        assert_eq!((back.design, back.texture, back.font), (Some(d.id), s.map.style.texture.clone(), s.map.style.font.clone()));
        for kind in crate::model::LayoutKind::ALL {
            s.map.style.layout = kind;
            let out = svg(&s.map);
            assert!(!out.contains("NaN") && !out.contains("inf"), "{} {}", d.name, kind.id());
        }
        s.map.style.layout = LayoutKind::Mindmap;
        let with = svg(&s.map);
        if let Some(dir) = &dir {
            let png = crate::app::render_png(&with).expect("PNG");
            std::fs::write(format!("{dir}/{}.png", d.id), png).expect("schreiben");
        }
        if !own::backdrop(d.id) {
            continue;
        }
        s.execute("style.canvas", serde_json::json!({"texture": "none"})).expect("Muster");
        assert!(svg(&s.map).len() < with.len(), "{}: Hintergrund abschaltbar", d.name);
    }
}

/// Auch weit herausgezoomt bleibt die Zahl der Musterteile begrenzt.
#[test]
fn backdrop_is_bounded_when_zoomed_out() {
    for d in mindfrei_core::edraw::designs().iter().filter(|d| own::backdrop(d.id)) {
        let s = session(d.id);
        let (dd, pal) = design_of(&s.map).expect("Design");
        let theme = dd.theme(pal);
        let layout = layout::compute(&s.map, LayoutKind::Mindmap, &|_, _| (80.0, 24.0));
        let none = HashSet::new();
        for z in [0.02, 0.3, 1.0, 6.0] {
            let area = Rect::from_min_size(pos2(-37.0, 12.0), vec2(2560.0, 1440.0));
            let scene = Scene { map: &s.map, layout: &layout, theme: &theme, lines: &|_| Default::default(), text_w: &|_, _, _| 0.0, z, origin: pos2(400.0, 300.0), selected: None, multi: &none, images: &NoImages, clip: Some(area), hits: &none, sel_arrow: None, hover: None, ui: false, show: Default::default() };
            let mut pen = SvgPen { out: String::new(), images: &NoImages, size: None };
            scene.backdrop(&mut pen, None);
            let n = pen.out.lines().count();
            assert!(n > 0 && n < 16_000, "{} bei {z}: {n}", d.name);
        }
    }
}
