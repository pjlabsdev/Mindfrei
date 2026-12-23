//! Symbole, Leiste und Fenster als PNG-Dateien, um sie ohne Bildschirm anzusehen.

use super::*;
use crate::app::headless::app;

/// Alle Symbole mit Namen als Bild, hell und dunkel, um sie auf einmal anzusehen:
/// `MINDFREI_QUICK_SHEET=<Ordner>` beim Test `symbol_sheet`.
#[test]
fn symbol_sheet() {
    let Some(dir) = std::env::var_os("MINDFREI_QUICK_SHEET") else { return };
    let all = Source::All.commands();
    for (name, dark) in [("hell", false), ("dunkel", true)] {
        let ctx = app(Map::new("Mitte")).ctx.clone().unwrap();
        let mut tex = crate::app::shots::Textures::default();
        let (cols, cell) = (7, vec2(200.0, 26.0));
        // zweimal: erst danach stehen alle Schriftzeichen im Bildspeicher
        for (page, ids) in all.chunks(cols * 36).enumerate().cycle().take(all.len().div_ceil(cols * 36) * 2) {
            let size = vec2(cols as f32 * cell.x, 36.0 * cell.y);
            let mut shapes = Vec::new();
            for _ in 0..2 {
                let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), ..Default::default() };
                let mut out = ctx.run_ui(raw, |ui| {
                    let (bg, c) = if dark { (Color32::from_gray(0x24), Color32::from_gray(0xE0)) } else { (Color32::WHITE, Color32::from_gray(0x30)) };
                    ribbon::UI_DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
                    let q = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("sheet")));
                    q.rect_filled(Rect::from_min_size(Pos2::ZERO, size), 0.0, bg);
                    for (i, id) in ids.iter().enumerate() {
                        let at = pos2((i / 36) as f32 * cell.x + 6.0, (i % 36) as f32 * cell.y + 3.0);
                        paint_command(&q, Rect::from_min_size(at, Vec2::splat(20.0)), id, c, Color32::from_rgb(0x1E, 0x6F, 0xD9));
                        let text: String = name_of(id).chars().take(29).collect();
                        q.text(at + vec2(26.0, 10.0), Align2::LEFT_CENTER, text, FontId::proportional(11.0), c);
                    }
                });
                tex.apply(&out.textures_delta);
                out.textures_delta.clear();
                shapes = out.shapes;
            }
            crate::app::shots::paint(&ctx, shapes, &tex, size).save(std::path::Path::new(&dir).join(format!("{name}-{page}.png"))).unwrap();
        }
    }
}

/// Fenster „Weitere Befehle“ und eine gut gefüllte Leiste als Bild (wie `symbol_sheet`).
#[test]
fn toolbar_picture() {
    let Some(dir) = std::env::var_os("MINDFREI_QUICK_SHEET") else { return };
    for (name, dark, open) in [("leiste-hell", false, false), ("leiste-dunkel", true, false), ("fenster-hell", false, true), ("fenster-dunkel", true, true)] {
        let mut m = Map::new("Mitte");
        m.add_child(m.root, "A");
        let mut app = app(m);
        app.auto_update = false;
        app.ui_mode = if dark { UiMode::Dark } else { UiMode::Light };
        app.quick.below = true;
        app.quick.labels = false;
        app.quick.items = [
            "file.save", "edit.undo", "edit.redo", SEP, "menu.font", "menu.fontSize", "node.bold", "menu.fontColor", "menu.highlight", "align.left", SEP, "menu.shape", "menu.icons", "node.icon.star-full", "node.icon.flag-green", "menu.table", "table.insertDialog",
            "menu.picture", SEP, "menu.designs", "design.Modern", "menu.layouts", "layout.org", "direction.left", "page.margins.narrow", "titleBlock.corner.br", "view.level.2", "format.marker.2", "node.shape.cloud", "node.clipart.rocket",
        ].map(String::from).to_vec();
        let ctx = app.ctx.clone().unwrap();
        if open {
            app.run("quick.customize");
            app.quick_dlg.as_mut().unwrap().source = Source::All;
        }
        let mut tex = crate::app::shots::Textures::default();
        let size = vec2(1360.0, 850.0);
        let mut shapes = Vec::new();
        for i in 0..6 {
            let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(f64::from(i)), ..Default::default() };
            let mut out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
            tex.apply(&out.textures_delta);
            out.textures_delta.clear();
            shapes = out.shapes;
        }
        crate::app::shots::paint(&ctx, shapes, &tex, size).save(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
}
