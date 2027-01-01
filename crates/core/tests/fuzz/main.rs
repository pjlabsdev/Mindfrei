//! Zufallstests mit den Parametern, die jeder Befehl selbst nennt, und mit beschädigten Dateien.
//! `FUZZ_SEED=100 FUZZ_COUNT=200 [FUZZ_FILES=Ordner] cargo test -p mindfrei-core --test fuzz -- --nocapture`

mod commands;
mod files;
mod laws;
mod paste;
mod replace;
mod tables;

use mindfrei_core::engine::Session;
use serde_json::json;

struct R(u64);

impl R {
    fn u(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n.max(1)
    }

    fn of<T: Clone>(&mut self, v: &[T]) -> T {
        v[self.u(v.len())].clone()
    }
}

fn setting(name: &str, or: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

fn picture() -> String {
    let img = image::RgbImage::from_fn(12, 8, |x, y| image::Rgb([x as u8 * 20, y as u8 * 30, 90]));
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    mindfrei_core::media::embed_bytes(&buf.into_inner()).unwrap()
}

fn sample() -> Session {
    let mut s = Session::default();
    let root = s.map.root;
    for i in 0..4 {
        let a = s.map.add_child(root, &format!("Ast {i}"));
        for j in 0..3 {
            let b = s.map.add_child(a, &format!("Punkt {i}.{j}"));
            s.map.nodes[b].set_attr("Start", Some(&format!("2026-0{}-1{j}", i + 1)));
            s.map.nodes[b].set_attr("Ende", Some(&format!("2026-0{}-2{j}", i + 1)));
            s.map.add_child(b, "Blatt");
        }
    }
    let (a, b) = (s.map.nodes[root].children[0], s.map.nodes[root].children[2]);
    s.execute("table.create", json!({"id": a, "rows": 3, "cols": 3})).unwrap();
    s.execute("node.comment", json!({"id": b, "text": "Kommentar"})).unwrap();
    let c = s.map.nodes[root].children[1];
    s.map.nodes[c].image = Some(picture().into());
    s.execute("node.tags", json!({"id": c, "tags": ["wichtig", "neu"]})).unwrap();
    s.execute("arrow.add", json!({"from": a, "to": b, "label": "hängt ab"})).unwrap();
    s
}
