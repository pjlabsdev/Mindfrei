use super::*;

struct NoImages;
impl Images for NoImages {
    fn size(&self, _: &str) -> Option<(f32, f32)> {
        None
    }
}

fn svg(name: &str) -> String {
    let mut pen = SvgPen { out: String::new(), images: &NoImages, size: None };
    paint_icon(&mut pen, name, pos2(10.0, 10.0), 16.0);
    pen.out
}

/// Jedes Symbol der Bibliothek hat eine eigene Zeichnung (nicht den Platzhalterkreis),
/// und keine zwei Symbole sehen gleich aus.
#[test]
fn every_icon_is_drawn() {
    let fallback = svg("gibt-es-nicht");
    let mut seen = std::collections::HashMap::new();
    for name in mindfrei_core::model::icons() {
        let out = svg(name);
        assert_ne!(out, fallback, "{name} wird nicht gezeichnet");
        if let Some(other) = seen.insert(out, name) {
            panic!("{name} sieht aus wie {other}");
        }
    }
    assert!(seen.len() >= 100);
}

/// Kein Symbol verschwindet im dunklen Menü oder auf weißem Papier: Mindestens eine Farbe
/// hebt sich vom jeweiligen Grund ab.
#[test]
fn every_icon_shows_on_dark_and_light() {
    let lum = |v: u32| {
        let f = |v: u32| ((v & 255) as f32 / 255.0).powf(2.2);
        0.2126 * f(v >> 16) + 0.7152 * f(v >> 8) + 0.0722 * f(v)
    };
    let contrast = |a: f32, b: f32| (a.max(b) + 0.05) / (a.min(b) + 0.05);
    for name in mindfrei_core::model::icons() {
        let out = svg(name);
        let colors: Vec<f32> = out.match_indices('#').filter_map(|(i, _)| u32::from_str_radix(out.get(i + 1..i + 7)?, 16).ok()).map(lum).collect();
        for (ground, what) in [(0x2B2B2B, "Dunkel"), (0xFFFFFF, "Weiß")] {
            let best = colors.iter().map(|c| contrast(*c, lum(ground))).fold(0.0, f32::max);
            assert!(best >= 1.5, "{name} hebt sich von {what} kaum ab: {best:.2}");
        }
    }
}
