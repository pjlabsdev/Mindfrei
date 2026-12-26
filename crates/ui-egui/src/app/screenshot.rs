//! Bildschirmfoto einfügen: Mindfrei tritt zur Seite, das System lässt einen Ausschnitt wählen, und
//! das Bild kommt an den ausgewählten Punkt. macOS: `screencapture`, Windows: das Snipping Tool,
//! Linux: das Portal der Arbeitsumgebung.

use super::*;
use std::sync::mpsc::{channel, Receiver};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;

pub(super) const ID: &str = "node.screenshot";

/// Bild als Datei (PNG), `None` = abgebrochen, oder warum es nicht ging
type Taken = Result<Option<Vec<u8>>, String>;

/// Laufendes Foto.
pub(super) struct Shooting {
    answer: Receiver<Taken>,
    /// Punkt, an den es kommt, und seine Mindmap
    to: NodeId,
    document: u32,
}

fn take() -> Taken {
    // das Fenster braucht einen Moment, bis es verschwunden ist
    std::thread::sleep(std::time::Duration::from_millis(450));
    #[cfg(target_os = "macos")]
    return mac::take();
    #[cfg(windows)]
    return windows::take();
    #[cfg(target_os = "linux")]
    return linux::take();
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    Err("Bildschirmfotos gibt es auf diesem System nicht".into())
}

impl Mindfrei {
    pub(super) fn start_screenshot(&mut self) {
        if self.shooting.is_some() {
            return;
        }
        self.commit_edit();
        let (to, answer) = channel();
        self.shooting = Some(Shooting { answer, to: self.s.sel, document: self.document });
        let Some(ctx) = self.ctx.clone() else { return };
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        if cfg!(test) {
            return;
        }
        let wake = super::windows::waker(&ctx);
        std::thread::spawn(move || {
            let _ = to.send(take());
            wake();
        });
    }

    /// In jedem Bild: Ist das Foto fertig?
    pub(super) fn follow_screenshot(&mut self, ctx: &egui::Context) {
        let Some(s) = &self.shooting else { return };
        let Ok(got) = s.answer.try_recv() else {
            // ein verkleinertes Fenster zeichnet sonst nicht weiter
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            return;
        };
        let Some(s) = self.shooting.take() else { return };
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        match got {
            Ok(None) => {}
            Ok(Some(_)) if s.document != self.document || !self.s.map.nodes.get(s.to).is_some_and(|n| n.alive) => self.refuse(Some("Bildschirmfoto"), "Den Punkt dafür gibt es nicht mehr"),
            Ok(Some(png)) => {
                self.s.sel = s.to;
                self.multi.clear();
                self.insert_image(crate::media::embed_bytes(&png));
            }
            Err(e) => self.failed(&e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_lands_at_the_topic() {
        let mut p = surfaces::start(|_| {});
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(8, 8, image::Rgba([9, 9, 9, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        for (answer, there) in [(Ok(None), false), (Ok(Some(png.into_inner())), true)] {
            p.app.s.sel = 3;
            p.app.run(ID);
            let (to, from) = channel();
            p.app.shooting.as_mut().unwrap().answer = from;
            to.send(answer).unwrap();
            p.app.s.sel = 1;
            p.frames(vec![], 2);
            assert_eq!(p.app.s.map.nodes[3].image.is_some(), there);
            assert!(p.app.shooting.is_none());
        }
    }
}
