//! Blättern in der Präsentation, schwarze und weiße Fläche und die Schlussfolie, wie in PowerPoint.

use super::*;

/// Fläche, die gerade statt der Folie zu sehen ist.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Cover {
    #[default]
    None,
    /// `B` oder Punkt: schwarz, bis die nächste Taste kommt
    Black,
    /// `W` oder Komma: weiß
    White,
    /// hinter der letzten Folie
    End,
}

impl Mindfrei {
    /// Tasten und Klicks der Präsentation. Ergebnis: die Folie dieses Bildes (`step` von `count`), oder
    /// `None`, wenn die Präsentation zu Ende ist.
    pub(super) fn present_step(&mut self, ctx: &egui::Context, resp: &egui::Response, step: usize, count: usize) -> Option<usize> {
        let hit = |keys: &[Key]| ctx.input_mut(|i| keys.iter().any(|&k| i.consume_key(Modifiers::NONE, k)));
        // Zahl und Eingabetaste springen zu dieser Folie; eine einzelne 0 legt das Werkzeug weg
        const DIGITS: [Key; 10] = [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        for (d, &key) in DIGITS.iter().enumerate() {
            if (d > 0 || self.ink.typed > 0) && hit(&[key]) {
                self.ink.typed = (self.ink.typed * 10 + d).min(99_999);
            }
        }
        let jump = Some(self.ink.typed).filter(|&n| n > 0 && hit(&[Key::Enter]));
        // jede Raste des Mausrads blättert; Trackpads rollen stufenlos und würden Folien überspringen
        let notches: f32 = ctx.input(|i| {
            let line = |e: &egui::Event| match e {
                egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, modifiers, .. } if modifiers.is_none() => delta.y,
                _ => 0.0,
            };
            i.events.iter().map(line).sum()
        });
        let mut next = hit(&[Key::ArrowRight, Key::ArrowDown, Key::Space, Key::PageDown, Key::Enter, Key::N]);
        let mut prev = hit(&[Key::ArrowLeft, Key::ArrowUp, Key::PageUp, Key::Backspace]);
        let (first, last, esc) = (hit(&[Key::Home]), hit(&[Key::End]), hit(&[Key::Escape]));
        let (black, white) = (hit(&[Key::B, Key::Period]), hit(&[Key::W, Key::Comma]));
        next |= notches < 0.0;
        prev |= notches > 0.0;
        let inking = self.ink.tool != InkTool::None;
        next |= resp.clicked() && (!inking || self.ink.cover != Cover::None);
        prev |= resp.secondary_clicked() && !inking;
        // Esc legt zuerst das Werkzeug weg
        let leave = if esc && inking && self.ink.cover == Cover::None {
            self.ink.tool = InkTool::None;
            false
        } else {
            esc
        };
        let end = count.saturating_sub(1);
        // Punkte oder Folien können inzwischen weniger sein
        let step = step.min(end);
        let was = self.ink.cover;
        if leave || count == 0 || (next && was == Cover::End) {
            self.present = None;
            self.present_traverse = false;
            self.ink = Ink::default();
            // aus dem Zen-Modus gestartet: dort bleibt das Vollbild
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.zen));
            return None;
        }
        let mut now = step;
        if jump.is_some() || next || prev || first || last || esc || black || white {
            self.ink.typed = 0;
        }
        if let Some(n) = jump {
            self.ink.cover = Cover::None;
            now = (n - 1).min(end);
        } else if first || last {
            self.ink.cover = Cover::None;
            now = if first { 0 } else { end };
        } else if black || white {
            let want = if black { Cover::Black } else { Cover::White };
            self.ink.cover = if was == want { Cover::None } else { want };
        } else if was != Cover::None {
            // die erste Taste holt die Folie zurück
            if next || prev {
                self.ink.cover = Cover::None;
            }
        } else if next {
            if step == end {
                self.ink.cover = Cover::End;
            } else {
                now = step + 1;
            }
        } else if prev {
            now = step.saturating_sub(1);
        }
        self.present = Some(now);
        Some(now)
    }

    /// Zeichnet die schwarze oder weiße Fläche; `true`, wenn sie die Folie verdeckt.
    pub(super) fn present_cover(&self, painter: &egui::Painter, area: Rect) -> bool {
        let (fill, ink) = match self.ink.cover {
            Cover::None => return false,
            Cover::White => (Color32::WHITE, Color32::BLACK),
            Cover::Black | Cover::End => (Color32::BLACK, Color32::from_gray(200)),
        };
        painter.rect_filled(area, 0.0, fill);
        if self.ink.cover == Cover::End {
            painter.text(area.center_top() + vec2(0.0, 28.0), Align2::CENTER_CENTER, crate::i18n::tr("Ende der Präsentation. Zum Beenden klicken."), FontId::proportional(15.0), ink);
        }
        true
    }
}
