//! Zeit der Linienführung in einer großen Map (5 520 Punkte), wie beim Tippen: jede Runde ist ein
//! Punkt etwas breiter. Messung, kein Prüfstein:
//! `cargo test --release -p mindfrei-core --test route_speed -- --ignored --nocapture`

use mindfrei_core::layout::{self, LayoutKind};
use mindfrei_core::model::Map;

#[test]
#[ignore]
fn route_large_map() {
    let mut m = Map::new("Mitte");
    let r = m.root;
    for i in 0..20 {
        let a = m.add_child(r, &format!("Hauptast {i}"));
        for j in 0..25 {
            let b = m.add_child(a, &format!("Unterpunkt {i}.{j}"));
            for k in 0..10 {
                m.add_child(b, &format!("Blatt {i}.{j}.{k}"));
            }
        }
    }
    // Beziehungen quer über die Map
    let firsts: Vec<usize> = m.nodes[r].children.iter().map(|&a| m.nodes[a].children[0]).collect();
    for w in firsts.windows(2) {
        m.arrows.push(mindfrei_core::model::Arrow { from: w[0], to: w[1], label: String::new(), color: None, bend: None, look: None });
    }
    let typed = m.nodes[r].children[3];
    let mut times = Vec::new();
    let mut check = 0usize;
    for round in 0..30 {
        let extra = round as f32 * 7.0;
        let measure = |id: usize, d: usize| {
            let base = [(140.0, 44.0), (150.0, 30.0), (190.0, 36.0)][d.min(2)];
            if id == typed { (base.0 + extra, base.1) } else { base }
        };
        let t = std::time::Instant::now();
        let l = layout::compute(&m, LayoutKind::Mindmap, &measure);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        for c in l.curves.iter().flatten().flat_map(|p| p.iter()).chain(l.arrow_paths.iter().flatten().flatten()) {
            for (x, y) in c {
                check = check.rotate_left(7) ^ (x.to_bits() as usize) ^ ((y.to_bits() as usize) << 32);
            }
        }
    }
    times.sort_by(f64::total_cmp);
    eprintln!("Anordnen + Führen: min {:.2} ms, Median {:.2} ms (Prüfsumme {check})", times[0], times[times.len() / 2]);
}
