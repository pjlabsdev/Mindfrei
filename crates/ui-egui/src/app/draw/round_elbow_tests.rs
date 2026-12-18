use super::*;

/// Die runden Ecken schließen ohne Sprung an: kein Schritt länger als die Strecken.
#[test]
fn round_elbow_is_continuous() {
    for (a, b) in [((0.0, 0.0), (100.0, 60.0)), ((0.0, 0.0), (100.0, -60.0)), ((0.0, 0.0), (-100.0, 60.0)), ((0.0, 0.0), (-100.0, -60.0))] {
        for vertical in [false, true] {
            let (a, b) = (pos2(a.0, a.1), pos2(b.0, b.1));
            let (a, b) = if vertical { (pos2(a.y, a.x), pos2(b.y, b.x)) } else { (a, b) };
            let pts = round_elbow(a, b, vertical, 10.0);
            let total: f32 = pts.windows(2).map(|w| (w[1] - w[0]).length()).sum();
            assert!(total < 100.0 + 60.0 + 1.0, "{a:?}→{b:?} {vertical}: Länge {total}");
            for w in pts.windows(2) {
                assert!((w[1] - w[0]).length() < 61.0, "{a:?}→{b:?} {vertical}: Sprung {:?}", w);
            }
        }
    }
}
