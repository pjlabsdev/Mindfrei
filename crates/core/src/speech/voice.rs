//! Die Stimme des Systems: `say` auf dem Mac, die Sprachausgabe von Windows, unter Linux
//! speech-dispatcher oder eSpeak. Texte gehen nie ins Netz.

use super::with;
use crate::engine::Result;
use std::process::{Child, Command, Stdio};

/// Ohne Stimme sagt die Meldung, was zu tun ist
#[cfg(not(any(windows, target_os = "macos")))]
pub const NO_VOICE: &str = "Auf diesem Rechner fehlt eine Stimme zum Vorlesen. Das Paket speech-dispatcher oder espeak-ng bringt sie mit.";
#[cfg(windows)]
pub const NO_VOICE: &str = "Auf diesem Rechner fehlt eine Stimme zum Vorlesen. In den Windows-Einstellungen unter „Zeit und Sprache“ lässt sich eine hinzufügen.";
#[cfg(target_os = "macos")]
pub const NO_VOICE: &str = "Auf diesem Rechner fehlt eine Stimme zum Vorlesen. In den Systemeinstellungen unter „Bedienungshilfen“ lässt sich eine laden.";

/// Sprachkürzel aus zwei bis drei Buchstaben: `de` aus `de_DE.UTF-8`.
fn short(lang: &str) -> String {
    let s: String = lang.chars().take_while(char::is_ascii_alphabetic).collect::<String>().to_lowercase();
    if (2..=3).contains(&s.len()) { s } else { "en".into() }
}

/// Wörter je Minute für ein Tempo von -10 bis 10, wie der Regler von Word: ein Drittel bis dreifach.
#[cfg(any(not(windows), test))]
pub fn words(rate: i32) -> u32 {
    (175.0 * 3f64.powf(f64::from(rate) / 10.0)).round() as u32
}

/// Merkt sich ein gestartetes Programm, damit [`super::stop`] es beenden kann; `false`, wenn der Auftrag schon
/// abgelöst ist.
fn keep(mut child: Child, ticket: u64) -> bool {
    with(|n| {
        if n.ticket == ticket {
            n.child = Some(child);
            return true;
        }
        let _ = child.kill();
        let _ = child.wait();
        false
    })
}

/// Wartet auf das Ende des laufenden Programms; `None`, wenn es von außen beendet wurde. Ohne
/// Tonausgabe wartet speech-dispatcher ewig: Dauert es viel länger als der Text, gilt es als gescheitert.
#[cfg(not(windows))]
fn finished(ticket: u64, text: &str) -> Option<bool> {
    let until = std::time::Instant::now() + std::time::Duration::from_millis(15_000 + 250 * text.chars().count() as u64);
    loop {
        if std::time::Instant::now() > until {
            if let Some(mut c) = with(|n| if n.ticket == ticket { n.child.take() } else { None }) {
                let _ = c.kill();
                let _ = c.wait();
                return Some(false);
            }
        }
        let now = with(|n| if n.ticket == ticket { n.child.as_mut().map(Child::try_wait) } else { None });
        match now? {
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(15)),
            Ok(Some(s)) => return Some(s.success()),
            Err(_) => return Some(false),
        }
    }
}

/// Je Punkt ein Aufruf eines Programms, das bis zum Ende des Satzes läuft.
#[cfg(not(windows))]
pub struct Voice {
    ticket: u64,
    /// Programme mit ihren Angaben, das erste, das geht, bleibt
    ways: Vec<(String, Vec<String>)>,
}

#[cfg(not(windows))]
impl Voice {
    pub fn say(&mut self, text: &str) -> Result<()> {
        // „[[“ leitet bei `say` Steuerbefehle ein
        let text = text.replace("[[", "[ [");
        while let Some((program, args)) = self.ways.first() {
            let mut c = Command::new(program);
            c.args(args).arg("--").arg(&text).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            match c.spawn().map(|child| keep(child, self.ticket)) {
                Ok(false) => return Ok(()),
                Ok(true) => match finished(self.ticket, &text) {
                    Some(false) => {}
                    _ => return Ok(()),
                },
                Err(_) => {}
            }
            self.ways.remove(0);
        }
        Err(NO_VOICE.into())
    }
}

#[cfg(target_os = "macos")]
pub fn open(lang: &str, rate: i32, mute: bool, ticket: u64) -> Result<Voice> {
    let mut args = Vec::new();
    if let Some(v) = Command::new("/usr/bin/say").args(["-v", "?"]).stdin(Stdio::null()).output().ok().and_then(|o| pick(&String::from_utf8_lossy(&o.stdout), lang)) {
        args.extend(["-v".to_string(), v]);
    }
    if rate != 0 {
        args.extend(["-r".to_string(), words(rate).to_string()]);
    }
    if mute {
        let to = std::env::temp_dir().join(format!("mindfrei-stumm-{}.aiff", std::process::id()));
        args.extend(["-o".to_string(), to.display().to_string()]);
    }
    Ok(Voice { ticket, ways: vec![("/usr/bin/say".into(), args), ("/usr/bin/say".into(), Vec::new())] })
}

/// Stimme für `lang` aus der Liste von `say -v ?`: zuerst die übliche der Sprache, denn im Alphabet
/// stehen die Spaßstimmen vorn. `None` lässt die Stimme der Systemeinstellungen sprechen.
#[cfg(any(target_os = "macos", test))]
pub fn pick(list: &str, lang: &str) -> Option<String> {
    const USUAL: [&str; 14] = ["Anna", "Samantha", "Daniel", "Karen", "Mónica", "Paulina", "Thomas", "Amélie", "Luciana", "Joana", "Alice", "Xander", "Zosia", "Milena"];
    let want = short(lang);
    let region = lang.split('.').next().unwrap_or(lang).replace('-', "_");
    let voices: Vec<(&str, &str)> = list
        .lines()
        .filter_map(|l| l.split('#').next()?.trim_end().rsplit_once(char::is_whitespace))
        .map(|(name, locale)| (name.trim(), locale))
        .filter(|(name, locale)| !name.is_empty() && short(locale) == want)
        .collect();
    let usual = |v: &&(&str, &str)| USUAL.contains(&v.0);
    let here = |v: &&(&str, &str)| v.1.replace('-', "_") == region;
    let best = voices.iter().find(|v| usual(v) && here(v)).or_else(|| voices.iter().find(usual)).or_else(|| voices.iter().find(here)).or_else(|| voices.first());
    best.map(|v| v.0.to_string())
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn open(lang: &str, rate: i32, mute: bool, ticket: u64) -> Result<Voice> {
    let lang = short(lang);
    let pace = words(rate).to_string();
    let way = |program: &str, args: &[&str]| (program.to_string(), args.iter().map(|a| a.to_string()).collect());
    let ways = if mute {
        // spricht nicht, dauert aber einen Augenblick
        vec![way("sh", &["-c", "sleep 0.05"])]
    } else {
        vec![way("spd-say", &["--wait", "--rate", &(rate * 10).to_string(), "--language", &lang]), way("espeak-ng", &["-s", &pace, "-v", &lang]), way("espeak", &["-s", &pace, "-v", &lang])]
    };
    Ok(Voice { ticket, ways })
}

/// Eine PowerShell für den ganzen Auftrag: Sie braucht zum Starten zu lange, um es je Punkt zu tun.
/// Texte kommen Zeile für Zeile, in Base64 wegen der Zeichensätze; nach jedem antwortet sie.
#[cfg(windows)]
pub struct Voice {
    texts: std::process::ChildStdin,
    answers: std::io::BufReader<std::process::ChildStdout>,
    ticket: u64,
}

#[cfg(windows)]
impl Voice {
    pub fn say(&mut self, text: &str) -> Result<()> {
        use std::io::{BufRead as _, Write as _};
        let mut answer = String::new();
        let sent = writeln!(self.texts, "{}", crate::media::base64_encode(text.as_bytes())).and_then(|_| self.texts.flush());
        let heard = sent.and_then(|_| self.answers.read_line(&mut answer));
        // beendet: kein Fehler. Sonst fehlt die Stimme oder die Tonausgabe
        if heard.is_ok_and(|n| n > 0) || with(|n| n.ticket != self.ticket) { Ok(()) } else { Err(NO_VOICE.into()) }
    }
}

#[cfg(windows)]
pub fn open(lang: &str, rate: i32, mute: bool, ticket: u64) -> Result<Voice> {
    use std::os::windows::process::CommandExt as _;
    // immer die PowerShell von Windows: nur sie bringt System.Speech mit
    let shell = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let script = r#"$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Speech
$s=New-Object System.Speech.Synthesis.SpeechSynthesizer
$s.Rate=RATE
if('MUTE' -eq 'True'){$s.SetOutputToNull()}
if($s.Voice.Culture.TwoLetterISOLanguageName -ne 'LANG'){
$v=$s.GetInstalledVoices()|Where-Object{$_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq 'LANG'}|Select-Object -First 1
if($v){$s.SelectVoice($v.VoiceInfo.Name)}}
while($null -ne ($l=[Console]::In.ReadLine())){
$s.Speak([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($l)))
[Console]::Out.WriteLine('.')}"#
        .replace("LANG", &short(lang))
        .replace("RATE", &rate.to_string())
        .replace("MUTE", if mute { "True" } else { "False" });
    let mut c = Command::new(shell);
    c.args(["-NoProfile", "-NonInteractive", "-Command", &script]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000);
    let mut child = c.spawn().map_err(|_| NO_VOICE)?;
    let (Some(texts), Some(answers)) = (child.stdin.take(), child.stdout.take()) else { return Err(NO_VOICE.into()) };
    keep(child, ticket);
    Ok(Voice { texts, answers: std::io::BufReader::new(answers), ticket })
}

/// Nach dem Abbrechen: speech-dispatcher spricht in einem eigenen Dienst und redete sonst weiter.
pub fn hush() {
    #[cfg(not(any(windows, target_os = "macos")))]
    if let Ok(mut c) = Command::new("spd-say").arg("--cancel").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        std::thread::spawn(move || c.wait());
    }
}
