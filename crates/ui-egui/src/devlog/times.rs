//! Wie lange die großen Schritte dauern: Zeiten je Bild, zusammengezählt für eine Handlung und für
//! eine Minute. Der Kern misst ([`mindfrei_core::watch::step`]), hier entstehen daraus Zeilen.

use super::*;
use mindfrei_core::watch::Step;
use std::cell::RefCell;
use std::time::Duration;

/// Kürzere Schritte nennt keine Zeile.
const TINY: Duration = Duration::from_micros(100);
/// Ab dieser Dauer steht ein Schritt außerhalb eines Bilds (eigener Thread) im Protokoll.
const NOTABLE: Duration = Duration::from_millis(5);
/// Dauert ein Bild länger, ruckelt es bei 60 Bildern in der Sekunde.
const SMOOTH: Duration = Duration::from_micros(16_700);
/// So oft kommt der Überblick.
const MINUTE: Duration = Duration::from_secs(60);

/// Zeiten eines oder mehrerer Bilder.
#[derive(Clone, Default, Debug)]
pub(crate) struct Times {
    /// Name, Zeit ohne innere Schritte, längster, Anzahl
    steps: Vec<(&'static str, Duration, Duration, u32)>,
    frames: u32,
    total: Duration,
    longest: Duration,
}

thread_local! {
    /// das laufende Bild dieses Threads
    static FRAME: RefCell<Option<Times>> = const { RefCell::new(None) };
    /// Prüfrechner sind manchmal langsam: Im Test stünden Zeiten zufällig zwischen den geprüften Zeilen
    #[cfg(test)]
    static TIMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn timed(on: bool) {
    TIMED.set(on);
}

fn silent() -> bool {
    #[cfg(test)]
    return !TIMED.get();
    #[cfg(not(test))]
    false
}

pub(crate) fn ms(d: Duration) -> String {
    format!("{} ms", crate::i18n::number(d.as_secs_f64() * 1000.0, 1))
}

pub(crate) fn mb(bytes: u64) -> String {
    let b = bytes as f64;
    if b < 1e6 { format!("{} KB", crate::i18n::number((b / 1e3).ceil(), 0)) } else { format!("{} MB", crate::i18n::number(b / 1e6, 1)) }
}

/// Zeile mit einer Dauer.
pub(crate) fn add_time(level: Level, text: impl Into<String>) {
    if !silent() {
        add(level, Kind::Time, text);
    }
}

pub(super) fn step(s: &Step) {
    let in_frame = FRAME.with_borrow_mut(|f| {
        if let Some(t) = f {
            t.count(s.name, s.own, s.own, 1);
        }
        f.is_some()
    });
    if silent() || !(s.single || !in_frame && s.took >= NOTABLE) {
        return;
    }
    let mut text = format!("{}: {}", tr(s.name), ms(s.took));
    if let Some(b) = s.bytes {
        text.push_str(&format!(", {}", mb(b as u64)));
    }
    if in_frame {
        add(Level::Debug, Kind::Time, text);
    } else {
        background(text);
    }
}

pub(crate) fn begin_frame() {
    FRAME.set(Some(Times::default()));
}

/// Das Bild ist fertig; `asked`: Es wartete auf ein Fenster des Systems, seine Dauer sagt nichts.
pub(crate) fn end_frame(took: Duration, asked: bool) -> Times {
    let Some(mut t) = FRAME.take().filter(|_| !asked) else { return Times::default() };
    let known: Duration = t.steps.iter().map(|s| s.1).sum();
    let rest = took.saturating_sub(known);
    t.count("Oberfläche", rest, rest, 1);
    (t.frames, t.total, t.longest) = (1, took, took);
    t
}

impl Times {
    fn count(&mut self, name: &'static str, own: Duration, longest: Duration, n: u32) {
        match self.steps.iter_mut().find(|s| s.0 == name) {
            Some(s) => (s.1, s.2, s.3) = (s.1 + own, s.2.max(longest), s.3 + n),
            None => self.steps.push((name, own, longest, n)),
        }
    }

    pub(crate) fn join(&mut self, o: &Times) {
        for &(name, own, longest, n) in &o.steps {
            self.count(name, own, longest, n);
        }
        self.frames += o.frames;
        self.total += o.total;
        self.longest = self.longest.max(o.longest);
    }

    /// Die Schritte, der teuerste zuerst; `each`: auch wie oft und der längste.
    pub(crate) fn parts(&self, each: bool) -> String {
        let mut steps: Vec<_> = self.steps.iter().filter(|s| s.1 >= TINY).collect();
        steps.sort_by_key(|s| std::cmp::Reverse(s.1));
        let one = |s: &&(&'static str, Duration, Duration, u32)| {
            let sum = format!("{} {}", tr(s.0), ms(s.1));
            if each && s.3 > 1 { format!("{sum} ({}×, {} {})", s.3, tr("längstens"), ms(s.2)) } else { sum }
        };
        steps.iter().map(one).collect::<Vec<_>>().join(" · ")
    }

    /// Zeile für eine Handlung; nichts, wenn sie nur die Anzeige aufgefrischt hat.
    pub(crate) fn of_action(&self) -> Option<String> {
        let worked = self.steps.iter().any(|s| !matches!(s.0, "Oberfläche" | "Zeichnen") && s.1 >= Duration::from_millis(1));
        (self.frames > 0 && (worked || self.longest > SMOOTH)).then(|| {
            let head = if self.frames == 1 { trf("1 Bild, {}", &[&ms(self.longest)]) } else { trf("{} Bilder, zusammen {}, längstens {}", &[&self.frames, &ms(self.total), &ms(self.longest)]) };
            format!("{head}: {}", self.parts(false))
        })
    }

    fn of_minute(&self) -> String {
        trf("Überblick: {} Bilder, im Mittel {}, längstens {}", &[&self.frames, &ms(self.total / self.frames.max(1)), &ms(self.longest)]) + ": " + &self.parts(true)
    }
}

/// Sammelt die Bilder einer Minute.
#[derive(Default)]
pub(crate) struct Minute {
    times: Times,
    since: Option<std::time::Instant>,
}

impl Minute {
    /// Der Überblick, wenn wieder eine Minute um ist.
    pub(crate) fn add(&mut self, t: &Times) -> Option<String> {
        self.times.join(t);
        let since = *self.since.get_or_insert_with(std::time::Instant::now);
        (since.elapsed() >= MINUTE).then(|| self.finish()).flatten()
    }

    pub(crate) fn finish(&mut self) -> Option<String> {
        self.since = None;
        let t = std::mem::take(&mut self.times);
        (t.frames > 0 && !silent()).then(|| t.of_minute())
    }
}
