//! Pipette: eine Farbe von irgendwo auf dem Bildschirm übernehmen, auch aus anderen Programmen.
//! Die Lupe stellt das System: macOS mit `NSColorSampler`, Linux über das Portal der
//! Arbeitsumgebung, Windows über ein durchsichtiges Fenster, das den nächsten Klick abfängt.

use super::colors_ui::ColorTarget;
use super::*;
use std::sync::mpsc::{channel, Receiver, Sender};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;

/// Gewählte Farbe, `None` = abgebrochen, oder warum es nicht ging
type Picked = Result<Option<[u8; 3]>, String>;

/// Laufende Wahl; eine neue löst sie ab.
pub(super) struct Dropper {
    target: ColorTarget,
    /// für das Fenster „Farben“ statt gleich für die Map
    dialog: bool,
    answer: Receiver<Picked>,
}

/// Wohin das Ergebnis geht; weckt danach die Oberfläche.
struct Answer {
    to: Sender<Picked>,
    ctx: Option<egui::Context>,
}

impl Answer {
    fn send(&self, p: Picked) {
        let _ = self.to.send(p);
        if let Some(c) = &self.ctx {
            c.request_repaint();
        }
    }
}

/// Startet die Wahl; das Ergebnis kommt später.
fn open(answer: Answer) {
    #[cfg(target_os = "macos")]
    mac::open(answer);
    #[cfg(any(windows, target_os = "linux"))]
    std::thread::spawn(move || {
        #[cfg(windows)]
        answer.send(windows::pick());
        #[cfg(target_os = "linux")]
        answer.send(linux::pick());
    });
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    answer.send(Err("Die Pipette gibt es auf diesem System nicht".into()));
}

impl Mindfrei {
    pub(super) fn pick_from_screen(&mut self, target: ColorTarget, dialog: bool) {
        let (to, answer) = channel();
        self.dropper = Some(Dropper { target, dialog, answer });
        // Tests fassen den Bildschirm nicht an
        if !cfg!(test) {
            open(Answer { to, ctx: self.ctx.clone() });
        }
    }

    /// In jedem Bild: Ist eine Farbe gewählt?
    pub(super) fn follow_dropper(&mut self) {
        let Some(d) = &self.dropper else { return };
        let Ok(p) = d.answer.try_recv() else { return };
        let Some(d) = self.dropper.take() else { return };
        match p {
            Ok(Some(rgb)) if d.dialog => self.color_from_screen(rgb),
            Ok(Some([r, g, b])) => {
                let hex = to_hex(Color32::from_rgb(r, g, b));
                self.remember_color(&hex);
                self.apply_color(d.target, Some(&hex));
            }
            Ok(None) => {}
            Err(e) => self.refuse(Some("Pipette"), crate::i18n::tr_dyn(&e).as_ref()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picked_color_goes_to_the_selection() {
        let mut p = surfaces::start(|_| {});
        let id = p.app.s.map.nodes[p.app.s.map.root].children[0];
        p.app.s.sel = id;
        let answer = |p: &mut buttons::Probe, a: Picked| {
            let (to, answer) = channel();
            p.app.dropper.as_mut().unwrap().answer = answer;
            to.send(a).unwrap();
            p.frames(vec![], 2);
            assert!(p.app.dropper.is_none());
        };
        let target = || ColorTarget::Sel("node.fill", "color");
        p.app.pick_from_screen(target(), false);
        answer(&mut p, Ok(Some([0x12, 0x34, 0x56])));
        assert_eq!(p.app.s.map.nodes[id].background.as_deref(), Some("#123456"));
        assert_eq!(p.app.recent_colors[0], "#123456");
        // abgebrochen: nichts ändert sich
        p.app.pick_from_screen(target(), false);
        answer(&mut p, Ok(None));
        assert_eq!(p.app.s.map.nodes[id].background.as_deref(), Some("#123456"));
        // aus dem Fenster „Farben“: erst mit OK
        p.app.open_colors(target(), None);
        p.frames(vec![], 2);
        p.press("Pipette");
        answer(&mut p, Ok(Some([1, 2, 3])));
        assert_eq!(p.app.s.map.nodes[id].background.as_deref(), Some("#123456"));
        p.press("OK");
        assert_eq!(p.app.s.map.nodes[id].background.as_deref(), Some("#010203"));
    }
}
