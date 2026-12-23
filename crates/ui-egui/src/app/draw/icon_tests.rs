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
