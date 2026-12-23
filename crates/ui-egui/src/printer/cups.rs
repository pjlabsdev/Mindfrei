//! macOS und Linux: CUPS über `lpstat` und `lp`.

use super::sheets::Media;
use super::*;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Nach Druckern im Netz sucht CUPS ein paar Sekunden.
const LIST_TIMEOUT: Duration = Duration::from_secs(15);
const SEND_TIMEOUT: Duration = Duration::from_secs(120);

/// Meldungen auf Englisch: nur die lassen sich zuverlässig lesen.
fn command(name: &str) -> Command {
    let mut c = Command::new(name);
    c.env("LC_ALL", "C").env("LANG", "C").env("LANGUAGE", "C");
    c
}

/// Befehl ausführen, mit Zeitgrenze. Ergebnis: Ausgabe, oder die Fehlermeldung des Programms.
pub(super) fn run(mut c: Command, input: Option<&[u8]>, limit: Duration) -> Result<String, String> {
    let name = c.get_program().to_string_lossy().into_owned();
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => format!("„{name}“ fehlt: Das Drucksystem CUPS ist nicht installiert."),
        _ => format!("{name}: {e}"),
    })?;
    let read = |r: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut s = Vec::new();
            if let Some(r) = r {
                let _ = r.take(1 << 20).read_to_end(&mut s);
            }
            String::from_utf8_lossy(&s).into_owned()
        })
    };
    let out = read(child.stdout.take().map(|s| Box::new(s) as _));
    let err = read(child.stderr.take().map(|s| Box::new(s) as _));
    if let (Some(mut stdin), Some(data)) = (child.stdin.take(), input.map(<[u8]>::to_vec)) {
        // eigener Thread: Nimmt das Programm nichts an, greift trotzdem die Zeitgrenze
        std::thread::spawn(move || {
            let _ = stdin.write_all(&data);
        });
    }
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Das Drucksystem antwortet nicht.".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return Err(format!("{name}: {e}")),
        }
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    if status.success() {
        return Ok(out);
    }
    let why = err.trim().trim_start_matches(&format!("{name}: ")).to_string();
    Err(if why.is_empty() { format!("{name}: {status}") } else { why })
}

fn lpstat(args: &[&str]) -> Result<String, String> {
    let mut c = command("lpstat");
    c.args(args);
    run(c, None, LIST_TIMEOUT)
}

pub fn printers() -> Result<Vec<Printer>, String> {
    // „-e“ kennt auch Drucker im Netz ohne eingerichtete Warteschlange. Ohne Drucker enden beide
    // mit einem Fehler; nur ein fehlendes Programm ist einer.
    let names = match lpstat(&["-e"]) {
        Err(e) if e.contains("CUPS") => return Err(e),
        r => r.unwrap_or_default(),
    };
    let details = lpstat(&["-l", "-p"]).unwrap_or_default();
    let default = lpstat(&["-d"]).unwrap_or_default();
    Ok(parse(&names, &details, &default))
}

/// `lpstat -e` (Namen), `lpstat -l -p` (Beschreibungen) und `lpstat -d` (Standard) zusammenführen.
pub(super) fn parse(names: &str, details: &str, default: &str) -> Vec<Printer> {
    // Name, Beschreibung, angehalten
    let mut labels: Vec<(String, String, bool)> = Vec::new();
    for line in details.lines() {
        if let Some(rest) = line.strip_prefix("printer ") {
            let mut words = rest.split_whitespace();
            let name = words.next().unwrap_or_default().to_string();
            labels.push((name, String::new(), words.next() == Some("disabled")));
        } else if let (Some(d), Some(last)) = (line.trim().strip_prefix("Description:"), labels.last_mut()) {
            last.1 = d.trim().to_string();
        }
    }
    let default = default.lines().find_map(|l| l.strip_prefix("system default destination:")).map(str::trim).unwrap_or_default();
    let mut out: Vec<Printer> = Vec::new();
    for name in names.lines().map(str::trim).chain(labels.iter().map(|l| l.0.as_str())) {
        if name.is_empty() || out.iter().any(|p| p.name == name) {
            continue;
        }
        let known = labels.iter().find(|l| l.0 == name);
        let label = known.map(|l| l.1.clone()).filter(|l| !l.is_empty()).unwrap_or_else(|| name.replace('_', " "));
        out.push(Printer { name: name.into(), label, default: name == default, ready: known.map(|l| !l.2) });
    }
    out
}

/// Papier in der Schreibweise von CUPS.
pub(super) fn media_name(m: &Media) -> String {
    match m.id {
        Some(id @ ("A0" | "A1" | "A2" | "A3" | "A4" | "A5" | "Letter" | "Legal" | "Tabloid" | "Executive")) => id.into(),
        // „B5“ heißt bei vielen Treibern das japanische Maß
        Some(id) if id.starts_with('B') => format!("iso_{}_{:.0}x{:.0}mm", id.to_lowercase(), m.w_mm, m.h_mm),
        _ => format!("Custom.{:.1}x{:.1}mm", m.w_mm, m.h_mm),
    }
}

pub(super) fn args(job: &Job, media: &Media) -> Vec<String> {
    let sides = match job.sides {
        Sides::One => "one-sided",
        Sides::LongEdge => "two-sided-long-edge",
        Sides::ShortEdge => "two-sided-short-edge",
    };
    let mut a = vec!["-d".to_string(), job.printer.clone(), "-n".into(), job.copies.to_string(), "-t".into(), job.title.clone()];
    // Die Seiten passen schon genau: nichts mehr skalieren
    let grey = job.grey.then(|| "print-color-mode=monochrome".to_string());
    for o in [format!("media={}", media_name(media)), format!("sides={sides}"), format!("collate={}", job.collate), "print-scaling=none".into(), "fit-to-page=false".into(), "document-format=application/pdf".into()].into_iter().chain(grey) {
        a.extend(["-o".into(), o]);
    }
    a
}

pub fn submit(pdf: &[u8], job: &Job, media: &Media) -> Result<(), String> {
    let mut c = command("lp");
    c.args(args(job, media));
    run(c, Some(pdf), SEND_TIMEOUT).map(|_| ())
}

/// macOS: Systemeinstellungen › Drucker & Scanner. Linux: das Programm des Desktops, sonst die
/// Seite des Druckers in CUPS.
pub fn properties(printer: &str) -> Result<(), String> {
    let start = |name: &str, args: &[&str]| Command::new(name).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(|e| format!("{name}: {e}"));
    if cfg!(target_os = "macos") {
        return start("open", &["x-apple.systempreferences:com.apple.Print-Scan-Settings.extension"]);
    }
    start("system-config-printer", &[]).or_else(|_| start("xdg-open", &[&printer_page(printer)]))
}

/// Adresse des Druckers in der Verwaltung von CUPS.
pub(super) fn printer_page(printer: &str) -> String {
    let name: String = printer.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
    format!("http://localhost:631/printers/{name}")
}
