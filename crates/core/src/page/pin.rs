//! Fixiertes Blatt: Das Normblatt bleibt liegen, wenn Zweige verschoben werden.
//!
//! Beim ersten Zeigen wird die Lage der Blätter festgehalten (`pin`). Danach zählt nur noch diese
//! Lage; ragt die Map über die Blätter hinaus, kommen Blätter am Rand dazu, ohne dass die
//! vorhandenen wandern. Papier oder Maßstab ändern, Ausschalten oder „Blatt neu ausrichten“
//! setzen das Blatt wieder mittig um die Map.

use super::*;

impl PageSetup {
    /// Gilt die Fixierung gerade (Blatt auf der Arbeitsfläche, nicht auf ein Blatt verkleinert)?
    pub fn pins(&self) -> bool {
        self.fixed && self.canvas && !self.fit_one
    }

    /// Festgehaltene Lage, wenn sie zu Papier und Maßstab passt; `auto` = Blätter ohne Fixierung.
    pub fn live_pin(&self, auto: &Sheets) -> Option<Sheets> {
        let pin = self.pin.filter(|_| self.pins())?;
        let close = |a: f32, b: f32| (a - b).abs() < 0.5;
        if (pin.scale - auto.scale).abs() > 1e-4 {
            return None;
        }
        let same = close(pin.page.0, auto.page.0) && close(pin.page.1, auto.page.1);
        // „Automatisch“ hoch/quer: die festgehaltene Ausrichtung bleibt
        let turned = self.orientation == Orientation::Auto && close(pin.page.0, auto.page.1) && close(pin.page.1, auto.page.0);
        (same || turned).then_some(pin)
    }

    /// Muss die Lage (neu) festgehalten werden? Dann liefert das die Blätter dafür.
    pub fn pin_needed(&self, content: (f32, f32, f32, f32)) -> Option<Sheets> {
        if !self.pins() {
            return None;
        }
        let auto = self.sheets_auto(content);
        self.live_pin(&auto).is_none().then_some(auto)
    }

    /// Festgehaltene Blätter, nach Bedarf am Rand erweitert, damit die Map darauf passt.
    pub(super) fn extend_pin(&self, pin: Sheets, content: (f32, f32, f32, f32)) -> Sheets {
        let (x, y, w, h) = content;
        let z = pin.scale;
        let (pw, ph) = (pin.page.0 / z, pin.page.1 / z);
        let [l, t, r, b] = self.insets().map(|v| v / z);
        let (ox, oy) = pin.origin;
        let more = |over: f32, step: f32| if over > 0.5 { (over / step).ceil() as u32 } else { 0 };
        let left = more(ox + l - x, pw);
        let up = more(oy + t - y, ph);
        let right = more(x + w - (ox + pin.cols as f32 * pw - r), pw);
        let down = more(y + h - (oy + pin.rows as f32 * ph - b), ph);
        let cols = (pin.cols + left + right).min(400);
        let rows = (pin.rows + up + down).min(400);
        Sheets { cols, rows, origin: (ox - left as f32 * pw, oy - up as f32 * ph), ..pin }
    }

    pub(super) fn encode_pin(&self) -> String {
        let flag = if self.fixed { "fix" } else { "free" };
        match self.pin {
            Some(p) => format!("{flag}:{}:{}:{}:{}:{}:{}:{}", p.origin.0, p.origin.1, p.cols, p.rows, p.page.0, p.page.1, p.scale),
            None if self.fixed => String::new(),
            None => flag.into(),
        }
    }

    pub(super) fn decode_pin(&mut self, s: &str) {
        let mut it = s.split(':');
        self.fixed = it.next() != Some("free");
        let v: Vec<f32> = it.filter_map(|x| x.parse::<f32>().ok()).filter(|x| x.is_finite()).collect();
        if let [ox, oy, c, r, pw, ph, z] = v[..] {
            if c >= 1.0 && r >= 1.0 && pw > 1.0 && ph > 1.0 && z > 0.0 {
                self.pin = Some(Sheets { page: (pw, ph), cols: (c as u32).min(400), rows: (r as u32).min(400), scale: z, origin: (ox, oy) });
            }
        }
    }
}
