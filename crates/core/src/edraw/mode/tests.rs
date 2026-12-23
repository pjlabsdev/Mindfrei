use super::*;
use crate::edraw::{designs, palettes};

/// Jede Vorlage hat beide Modi: der Hintergrund wechselt, und Schrift bleibt auf jeder Ebene lesbar.
#[test]
fn every_design_has_a_readable_light_and_dark_mode() {
    let mut bad = Vec::new();
    for d in designs() {
        let pal = palette(d.palette).unwrap();
        let native = native_dark(d, pal);
        assert!(std::ptr::eq(design_in(d, pal, native), d), "{}: Original unverändert", d.name);
        let v = design_in(d, pal, !native);
        assert_eq!(v.theme(pal).dark, !native, "{}", d.name);
        assert_eq!((v.id, v.name, v.rainbow, v.cycle), (d.id, d.name, d.rainbow, d.cycle));
        let check = |d: &D, l: &L, s: Option<usize>| {
            let ground = l.fill.resolve(pal, s, d.cycle).unwrap_or(d.bg_color(pal));
            l.text.resolve(pal, s, d.cycle).map(|t| contrast(ground, t))
        };
        for (i, (l, old)) in v.levels.iter().zip(&d.levels).chain([(&v.callout, &d.callout), (&v.sum_topic, &d.sum_topic)]).enumerate() {
            for b in 0..d.cycle.max(1) as usize {
                let s = if i == 0 { d.rainbow.then_some(ROOT) } else { d.shift(b) };
                let (Some(new), Some(was)) = (check(v, l, s), check(d, old, s)) else { continue };
                // Projektmanagement verspricht starken Kontrast, in beiden Modi
                let strict = crate::edraw::own::group(d.id) == Some("Projektmanagement");
                if new < 4.5 && (strict || new < was * 0.9 && new < 3.0) {
                    bad.push(format!("{} Ebene {i} Ast {b}: {was:.1} → {new:.1}", d.name));
                }
            }
        }
        // Linien heben sich vom neuen Hintergrund ab, wenn sie es vorher taten
        for (e, old) in v.edges.iter().zip(&d.edges) {
            for b in 0..d.cycle.max(1) as usize {
                let c = |d: &D, p: P| p.resolve(pal, d.shift(b), d.cycle).map(|c| contrast(c, d.bg_color(pal)));
                if let (Some(new), Some(was)) = (c(v, e.col), c(d, old.col)) {
                    if new < was.min(2.4) {
                        bad.push(format!("{} Linie {b}: {was:.1} → {new:.1}", d.name));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Auch mit jedem anderen Farbschema bleibt das Papier im verlangten Modus.
#[test]
fn every_palette_follows_the_paper() {
    for d in designs() {
        for pal in palettes() {
            for dark in [false, true] {
                let v = design_in(d, pal, dark);
                assert_eq!(native_dark(v, pal), dark, "{} mit {}", d.name, pal.name);
            }
        }
    }
}

#[test]
fn plain_themes_turn_too() {
    for t in crate::theme::themes() {
        for dark in [false, true] {
            let v = theme_in(&t, dark);
            assert_eq!((v.name, v.dark, v.branches.len()), (t.name, dark, t.branches.len()));
            // blasse Schrift eines Originals (z. B. „Sahne“) darf blass bleiben, nicht blasser werden
            let was = contrast(t.text, t.background);
            assert!(contrast(v.text, v.background) >= was.min(4.5) * 0.9, "{} {dark}: Schrift", t.name);
        }
    }
}

#[test]
fn strong_fills_keep_their_color() {
    let red = Color32::from_rgb(0xc4, 0x45, 0x2b);
    assert!(stays(&[red], Color32::from_rgb(0x20, 0x21, 0x24)));
    assert!(!stays(&[Color32::WHITE], Color32::from_rgb(0x20, 0x21, 0x24)));
    // durchscheinende Farben behalten ihre Deckkraft
    let c = Tone::Line { dark: true }.apply(Color32::from_rgba_unmultiplied(20, 20, 20, 90));
    assert_eq!(c.a(), 90);
}
