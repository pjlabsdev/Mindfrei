//! Bedienhilfen aller Flächen: Jedes Bedienelement hat einen Namen für Vorleseprogramme, jeder Text hebt
//! sich genug vom Grund ab, und nichts Anklickbares ist zu klein.
//! `ACCESS=1 SHOTS_DARK=1 cargo test --release -p mindfrei-ui-egui every_surface_is_accessible -- --ignored --nocapture`
//! Nur einzelne Flächen: `SURFACE=Name`.

use super::buttons::Probe;
use super::*;
use egui::accesskit::{Action, Role, TreeUpdate};
use std::collections::{BTreeSet, HashMap};

/// Bedienelemente ohne Namen und zu kleine, aus dem Baum für Vorleseprogramme.
fn controls(tree: &TreeUpdate, out: &mut BTreeSet<String>) {
    for (_, n) in &tree.nodes {
        // der Wert eines Felds ist kein Name
        let field = matches!(n.role(), Role::ComboBox | Role::TextInput | Role::MultilineTextInput | Role::SpinButton | Role::Slider);
        let named = [n.label(), n.value().filter(|_| !field), n.description(), n.placeholder().filter(|_| !field)].iter().flatten().any(|t| t.chars().any(char::is_alphanumeric));
        let control = matches!(n.role(), Role::Button | Role::CheckBox | Role::RadioButton | Role::Switch | Role::ComboBox | Role::Tab | Role::TextInput | Role::MultilineTextInput | Role::SpinButton | Role::Slider | Role::Link | Role::ColorWell | Role::ListBoxOption | Role::MenuItem);
        let b = n.bounds().unwrap_or_default();
        let place = || format!("{:?} {:.0}×{:.0} bei {:.0}, {:.0}", n.role(), b.width(), b.height(), b.x0, b.y0);
        // Beschriftung aus einem anderen Element zählt auch
        if control && !named && n.labelled_by().is_empty() {
            out.insert(format!("OHNE NAMEN {}", place()));
        }
        if control && n.supports_action(Action::Click) && !n.is_disabled() && (b.width() < 14.0 || b.height() < 14.0) && b.width() * b.height() > 0.0 {
            out.insert(format!("ZU KLEIN {} „{}“", place(), n.label().unwrap_or("")));
        }
    }
}

/// Texte, deren Farbe sich zu wenig vom Grund abhebt (4,5 zu 1, große Schrift 3 zu 1).
fn pale(p: &mut Probe, out: &mut BTreeSet<String>) {
    let shapes = std::mem::take(&mut p.shapes);
    let mut texts = Vec::new();
    fn collect(s: &egui::Shape, clip: Rect, v: &mut Vec<(Rect, Rect, String, f32, Color32)>) {
        match s {
            egui::Shape::Vec(l) => l.iter().for_each(|s| collect(s, clip, v)),
            egui::Shape::Text(t) if t.opacity_factor > 0.95 && t.angle == 0.0 => {
                let Some(f) = t.galley.job.sections.first().map(|s| &s.format) else { return };
                let color = t.override_text_color.unwrap_or(if f.color == Color32::PLACEHOLDER { t.fallback_color } else { f.color });
                v.push((Rect::from_min_size(t.pos, t.galley.size()), clip, t.galley.job.text.clone(), f.font_id.size, color));
            }
            _ => {}
        }
    }
    shapes.iter().for_each(|s| collect(&s.shape, s.clip_rect, &mut texts));
    let img = super::shots::paint(&p.ctx, shapes, &p.textures, p.size);
    for (r, clip, text, size, color) in texts {
        let seen = r.intersect(clip).intersect(Rect::from_min_size(Pos2::ZERO, p.size));
        if text.trim().chars().filter(|c| c.is_alphanumeric()).count() < 2 || seen.width() < 4.0 || seen.height() < 4.0 {
            continue;
        }
        // der Grund ist die häufigste Farbe rund um die Buchstaben
        let mut count: HashMap<[u8; 3], usize> = HashMap::new();
        for y in seen.top() as u32..seen.bottom() as u32 {
            for x in seen.left() as u32..seen.right() as u32 {
                *count.entry(img.get_pixel(x.min(img.width() - 1), y.min(img.height() - 1)).0).or_default() += 1;
            }
        }
        let (Some((bg, _)), all) = (count.iter().max_by_key(|c| *c.1), count.values().sum::<usize>()) else { continue };
        let bg = Color32::from_rgb(bg[0], bg[1], bg[2]);
        // verdeckt von etwas davor: dann fehlt die Schriftfarbe im Bild
        let near = |c: &[u8; 3]| (0..3).all(|i| c[i].abs_diff(color.to_array()[i]) < 40);
        if count.iter().filter(|c| near(c.0)).map(|c| c.1).sum::<usize>() * 200 < all {
            continue;
        }
        let ratio = views::presentation::contrast(color, bg);
        if ratio < if size >= 18.0 { 3.0 } else { 4.5 } {
            let short: String = text.chars().take(40).collect::<String>().replace('\n', " ");
            out.insert(format!("BLASS {ratio:.1} „{short}“ {color:?} auf {bg:?} ({size:.0} pt)"));
        }
    }
}

#[test]
#[ignore = "langer Lauf über alle Flächen"]
fn every_surface_is_accessible() {
    let only = std::env::var("SURFACE").unwrap_or_default();
    let list: Vec<_> = surfaces::SURFACES.iter().filter(|(n, _)| only.is_empty() || only.split(',').any(|o| n.contains(o))).collect();
    let all: std::sync::Mutex<std::collections::BTreeMap<String, Vec<&str>>> = Default::default();
    super::shots::each(&list, |(name, setup)| {
        let mut p = surfaces::start(*setup);
        p.still();
        p.ctx.enable_accesskit();
        p.frames(vec![], 2);
        let mut found = BTreeSet::new();
        match p.tree.take() {
            Some(t) => controls(&t, &mut found),
            None => _ = found.insert("KEIN BAUM".into()),
        }
        pale(&mut p, &mut found);
        for f in found {
            all.lock().unwrap().entry(f).or_default().push(name);
        }
    });
    for (what, at) in all.into_inner().unwrap() {
        println!("{what}  [{}× {}]", at.len(), at[0]);
    }
}

/// Der Tabulator beginnt in jedem Fenster wie in Word beim ersten Bedienelement und nicht beim ×, bleibt im
/// Fenster und fängt danach wieder vorn an.
#[test]
fn tab_goes_through_every_window() {
    let failed: std::sync::Mutex<Vec<String>> = Default::default();
    let list: Vec<_> = surfaces::SURFACES.iter().collect();
    super::shots::each(&list, |(name, setup)| {
        let mut p = surfaces::start(*setup);
        p.still();
        // „Suchen und Ersetzen“ sperrt die App dahinter nicht
        if !p.app.modal_open() || p.app.replace.is_some() {
            return;
        }
        p.ctx.enable_accesskit();
        let mut stops: Vec<(u64, String)> = Vec::new();
        for _ in 0..200 {
            p.frame(vec![egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
            p.frames(vec![], 2);
            let t = p.tree.as_ref().unwrap();
            let Some((id, n)) = t.nodes.iter().find(|n| n.0 == t.focus && n.1.role() != Role::Window) else { continue };
            if stops.first().is_some_and(|s| s.0 == id.0) {
                break;
            }
            stops.push((id.0, format!("{:?} „{}“", n.role(), n.label().or(n.value()).unwrap_or(""))));
        }
        let names: Vec<&str> = stops.iter().map(|s| s.1.as_str()).collect();
        if names.is_empty() || names.len() > 150 || names.contains(&"Unknown „Schließen“") {
            failed.lock().unwrap().push(format!("{name}: {names:?}"));
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
