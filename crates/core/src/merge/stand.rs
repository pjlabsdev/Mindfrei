//! Welche Fassung einer Datei das ist und aus welchen sie entstand.
//!
//! Jede Sitzung, die eine Datei bearbeitet, zählt mit, wie oft sie gespeichert hat. Die Datei nennt
//! alle Sitzungen und ihre Zahlen. Eine Fassung ist aus einer anderen entstanden, wenn sie von jeder
//! Sitzung mindestens so viel kennt; kennt jede etwas, das der anderen fehlt, sind sie auseinandergelaufen.

use crate::mm;

/// Beginn des Kommentars in der .mm-Datei. Andere Programme überlesen ihn, schreiben ihn aber auch nicht
/// zurück: Dann gilt ihre Fassung zu Recht als eine ohne bekannte Herkunft.
const MARK: &str = "<!--Mindfrei-Fassung: ";
/// So viele Sitzungen merkt sich eine Datei, die jüngsten zuerst.
const MOST: usize = 400;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stand {
    /// Sitzung und wie oft sie gespeichert hat, zuletzt gespeicherte zuerst
    seen: Vec<(String, u64)>,
    /// Sekunden seit 1970 (UTC) des letzten Speicherns
    pub time: i64,
    pub author: String,
}

/// Steht statt eines Namens, wenn die persönlichen Angaben entfernt wurden.
const NAMELESS: &str = "-";

/// Prüfsumme, die auf jedem Rechner dieselbe ist (FNV-1a).
pub(crate) fn hash(parts: &[&[u8]]) -> u64 {
    parts.iter().flat_map(|p| p.iter().chain(&[0xff])).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// Zufallszahl; ohne Zufallsquelle eine aus Uhr und Prozessnummer.
pub(crate) fn random() -> u64 {
    let mut b = [0u8; 8];
    match getrandom::getrandom(&mut b) {
        Ok(()) => u64::from_le_bytes(b),
        Err(_) => hash(&[&seconds().to_le_bytes(), &std::process::id().to_le_bytes()]),
    }
}

/// Sekunden seit 1970 (UTC).
fn seconds() -> i64 {
    #[cfg(not(target_arch = "wasm32"))]
    return chrono::Utc::now().timestamp();
    #[cfg(target_arch = "wasm32")]
    crate::more::day_number(&crate::comments::now()).map_or(0, |d| d * 86_400)
}

/// Name für eine neue Sitzung.
pub(super) fn session_name() -> String {
    format!("{:012x}", random() >> 16)
}

impl Stand {
    /// Die Angabe aus einer Datei. Fehlt sie, steht der Inhalt selbst für seine Herkunft: Wer dieselbe
    /// alte Datei öffnet, geht vom selben Stand aus.
    pub fn read(text: &str) -> Self {
        let head = text.find("<node").map_or(text, |i| &text[..i]);
        let found = head.find(MARK).and_then(|i| head[i + MARK.len()..].split_once("-->")).and_then(|(s, _)| Self::parse(s));
        found.unwrap_or_else(|| Stand { seen: vec![(format!("~{:016x}", hash(&[text.as_bytes()])), 1)], time: 0, author: String::new() })
    }

    fn parse(s: &str) -> Option<Self> {
        let mut parts = s.splitn(3, "; ");
        let seen = parts.next()?.split_whitespace().map(|p| p.split_once(':').and_then(|(k, n)| Some((k.to_string(), n.parse().ok()?)))).collect::<Option<Vec<_>>>()?;
        let time = parts.next()?.trim().parse().ok()?;
        Some(Stand { seen, time, author: mm::unescape(parts.next().unwrap_or_default().trim()) }).filter(|s| !s.seen.is_empty())
    }

    /// Wer sie gespeichert hat; leer, wenn die Datei keine Namen nennen soll.
    pub fn name(&self) -> &str {
        if self.nameless() { "" } else { &self.author }
    }

    fn nameless(&self) -> bool {
        self.author == NAMELESS
    }

    /// Ab jetzt nennt die Datei keine Namen mehr, auch nicht nach späterem Speichern.
    pub fn forget_name(&mut self) {
        self.author = NAMELESS.into();
    }

    /// Schreibt die Angabe vor das zentrale Thema.
    pub fn write_into(&self, xml: &mut String) {
        let seen = self.seen.iter().map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(" ");
        // zwei Striche beenden in XML einen Kommentar
        let author = mm::escape(&self.author.split_whitespace().collect::<Vec<_>>().join(" ")).replace('-', "&#45;");
        let at = xml.find("<node").unwrap_or(xml.len());
        xml.insert_str(at, &format!("{MARK}{seen}; {}; {author}-->\n", self.time));
    }

    fn count(&self, session: &str) -> u64 {
        self.seen.iter().find(|s| s.0 == session).map_or(0, |s| s.1)
    }

    /// Ist dieser Stand in `later` enthalten?
    pub fn within(&self, later: &Stand) -> bool {
        self.seen.iter().all(|(k, n)| *n <= later.count(k))
    }

    /// Je größer, desto jünger unter Ständen, die auseinander entstanden sind.
    pub fn age(&self) -> u64 {
        self.seen.iter().map(|s| s.1).sum()
    }

    /// Ist diese von zwei auseinandergelaufenen Fassungen die neuere? Auf jedem Rechner gleich entschieden.
    pub fn newer_than(&self, other: &Stand) -> bool {
        let sorted = |s: &Stand| {
            let mut v = s.seen.clone();
            v.sort();
            v
        };
        (self.time, sorted(self)) > (other.time, sorted(other))
    }

    /// Derselbe Stand, einmal weiter von `session` bearbeitet.
    pub fn next(&self, session: &str, author: &str) -> Self {
        let n = self.count(session) + 1;
        let mut seen = vec![(session.to_string(), n)];
        seen.extend(self.seen.iter().filter(|s| s.0 != session).cloned());
        seen.truncate(MOST);
        let author = if self.nameless() || author.trim() == NAMELESS { NAMELESS } else { author.trim() };
        Stand { seen, time: seconds(), author: author.to_string() }
    }

    /// Beide Stände zusammen.
    pub fn joined(&self, other: &Stand) -> Self {
        if other.within(self) {
            return self.clone();
        }
        let (new, old) = if self.within(other) || !self.newer_than(other) { (other, self) } else { (self, other) };
        let mut seen: Vec<(String, u64)> = new.seen.iter().map(|(k, n)| (k.clone(), (*n).max(old.count(k)))).collect();
        seen.extend(old.seen.iter().filter(|s| new.count(&s.0) == 0).cloned());
        seen.truncate(MOST);
        let author = if old.nameless() { &old.author } else { &new.author };
        Stand { seen, time: new.time, author: author.clone() }
    }

    /// Zeitpunkt wie an nachverfolgten Änderungen, in Ortszeit.
    pub fn date(&self) -> String {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(t) = chrono::DateTime::from_timestamp(self.time, 0).filter(|_| self.time > 0) {
            return crate::comments::stamp(t.with_timezone(&chrono::Local));
        }
        crate::comments::now()
    }
}
