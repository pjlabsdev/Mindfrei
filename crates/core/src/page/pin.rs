//! Fixiertes Blatt: Das Normblatt bleibt liegen, wenn Zweige verschoben werden.
//!
//! Beim ersten Zeigen wird die Lage der Blätter festgehalten (`pin`). Danach zählt nur noch diese
//! Lage. Was geschieht, wenn die Map hinausragt ([`Overflow`]) und wenn Papier, Ausrichtung oder
//! Maßstab wechseln ([`OnChange`]), ist einstellbar. Ausschalten oder „Blatt neu ausrichten“
//! setzen das Blatt wieder mittig um die Map.

use super::*;

/// Fixiertes Blatt, wenn die Map darüber hinausragt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Overflow {
    /// Blätter am Rand anfügen, die vorhandenen bleiben liegen
    #[default]
    Add,
    /// Blatt bleibt, wie es ist; die Map ragt hinaus
    Stay,
    /// Blatt springt neu mittig um die Map
    Follow,
}

impl Overflow {
    pub const ALL: [(Overflow, &'static str, &'static str); 3] =
        [(Overflow::Add, "add", "Blätter am Rand anfügen"), (Overflow::Stay, "stay", "Blatt bleibt, Map ragt hinaus"), (Overflow::Follow, "follow", "Blatt neu mittig um die Map legen")];
    pub fn id(self) -> &'static str {
        Overflow::ALL.iter().find(|o| o.0 == self).map_or("add", |o| o.1)
    }
    pub fn parse(s: &str) -> Option<Overflow> {
        Overflow::ALL.iter().find(|o| o.1 == s).map(|o| o.0)
    }
}

/// Fixiertes Blatt, wenn Papier, Ausrichtung oder Maßstab wechseln.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OnChange {
    /// neu mittig um die Map
    #[default]
    Center,
    /// Mitte des Blatts bleibt, wo sie war
    Keep,
}

impl OnChange {
    pub const ALL: [(OnChange, &'static str, &'static str); 2] = [(OnChange::Center, "center", "Neu mittig um die Map legen"), (OnChange::Keep, "keep", "Mitte des Blatts beibehalten")];
    pub fn id(self) -> &'static str {
        OnChange::ALL.iter().find(|o| o.0 == self).map_or("center", |o| o.1)
    }
    pub fn parse(s: &str) -> Option<OnChange> {
        OnChange::ALL.iter().find(|o| o.1 == s).map(|o| o.0)
    }
}

impl PageSetup {
    /// Gilt die Fixierung gerade (Blatt auf der Arbeitsfläche, nicht eingepasst)?
    pub fn pins(&self) -> bool {
        self.fixed && self.canvas && !self.fit_one && !self.fit_width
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
        match self.live_pin(&auto) {
            // „Blatt neu mittig“: ragt die Map hinaus, gilt eine neue Lage
            Some(pin) if self.overflow == Overflow::Follow => {
                let grown = self.extend_pin(pin, content);
                (grown.cols != pin.cols || grown.rows != pin.rows).then_some(auto)
            }
            Some(_) => None,
            // anderes Papier oder anderer Maßstab: Mitte der alten Lage behalten
            None => match self.pin.filter(|_| self.on_change == OnChange::Keep) {
                Some(old) => {
                    let (ow, oh) = old.world_size();
                    let (nw, nh) = auto.world_size();
                    let c = (old.origin.0 + ow / 2.0, old.origin.1 + oh / 2.0);
                    Some(Sheets { origin: (c.0 - nw / 2.0, c.1 - nh / 2.0), ..auto })
                }
                None => Some(auto),
            },
        }
    }

    /// Blätter für die festgehaltene Lage, je nach [`Overflow`].
    pub(super) fn pinned(&self, pin: Sheets, content: (f32, f32, f32, f32)) -> Sheets {
        match self.overflow {
            Overflow::Stay => pin,
            _ => self.extend_pin(pin, content),
        }
    }

    /// Festgehaltene Blätter, nach Bedarf am Rand erweitert, damit die Map darauf passt.
    /// Es zählt die Papierkante: Rahmen und Seitenrand dürfen berührt oder überdeckt werden, erst
    /// was über das Papier hinausragt, braucht ein weiteres Blatt.
    pub(super) fn extend_pin(&self, pin: Sheets, content: (f32, f32, f32, f32)) -> Sheets {
        let (x, y, w, h) = content;
        let z = pin.scale;
        let (pw, ph) = (pin.page.0 / z, pin.page.1 / z);
        let (ox, oy) = pin.origin;
        let more = |over: f32, step: f32| if over > 0.5 { (over / step).ceil() as u32 } else { 0 };
        let left = more(ox - x, pw);
        let up = more(oy - y, ph);
        let right = more(x + w - (ox + pin.cols as f32 * pw), pw);
        let down = more(y + h - (oy + pin.rows as f32 * ph), ph);
        let cols = (pin.cols + left + right).min(400);
        let rows = (pin.rows + up + down).min(400);
        Sheets { cols, rows, origin: (ox - left as f32 * pw, oy - up as f32 * ph), ..pin }
    }

    /// Teil 15 der Seiteneinrichtung: Lage des Blatts (leer = Standard).
    pub(super) fn encode_pin(&self) -> String {
        let flag = if self.fixed { "fix" } else { "free" };
        match self.pin {
            Some(p) => format!("{flag}:{}:{}:{}:{}:{}:{}:{}", p.origin.0, p.origin.1, p.cols, p.rows, p.page.0, p.page.1, p.scale),
            None if self.fixed => String::new(),
            None => flag.into(),
        }
    }

    /// Teil 16: Verhalten des fixierten Blatts (leer = Standard).
    pub(super) fn encode_pin_options(&self) -> String {
        if self.overflow == Overflow::default() && self.on_change == OnChange::default() {
            return String::new();
        }
        format!("{}:{}", self.overflow.id(), self.on_change.id())
    }

    pub(super) fn decode_pin_options(&mut self, s: &str) {
        let mut it = s.split(':');
        self.overflow = it.next().and_then(Overflow::parse).unwrap_or_default();
        self.on_change = it.next().and_then(OnChange::parse).unwrap_or_default();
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
