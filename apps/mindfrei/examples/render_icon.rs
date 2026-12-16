//! Rendert ein SVG in eine PNG-Datei: `cargo run --example render_icon -- in.svg out.png 256`
//! (für packaging/icons.py; ersetzt die resvg-Kommandozeile der Crafting Apps)
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (src, out, size) = (&a[0], &a[1], a[2].parse::<u32>().expect("Größe"));
    let data = std::fs::read(src).expect("SVG lesen");
    let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).expect("SVG");
    let mut pm = resvg::tiny_skia::Pixmap::new(size, size).unwrap();
    let s = tree.size();
    let t = resvg::tiny_skia::Transform::from_scale(size as f32 / s.width(), size as f32 / s.height());
    resvg::render(&tree, t, &mut pm.as_mut());
    pm.save_png(out).expect("PNG schreiben");
}
