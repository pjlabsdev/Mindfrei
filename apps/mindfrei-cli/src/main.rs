//! Kommandozeile für Mindfrei – dieselben Befehle wie in der Oberfläche, ohne Fenster.
//! Nach dem Vorbild von `gridcraft-cli` (MIT/Apache-2.0).

use mindfrei_core::engine::{command_specs, Session};
use mindfrei_mcp as mcp;
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::process::ExitCode;

const HELP: &str = "Mindfrei-Kommandozeile

Verwendung:
  mindfrei-cli commands                         alle Befehle mit Parametern
  mindfrei-cli show <datei.mm>                  Gliederung ausgeben
  mindfrei-cli info <datei.mm>                  Kennzahlen als JSON
  mindfrei-cli run <datei.mm> <befehl> [json]   einen Befehl ausführen; Änderungen werden gespeichert
  mindfrei-cli batch <datei.mm>                 Befehle zeilenweise von stdin: <befehl> [json]
  mindfrei-cli export <datei.mm> <format> [ziel] [--pages all] [--view gantt] [--options json]
                                                Format: md, opml, txt, mm, html, docx, xlsx, pptx,
                                                xmind, mmap, json, km, ics, csv, enex,
                                                png, jpg, bmp, tiff, webp, gif, svg, pdf, eps, ps;
                                                --pages all: alle Seiten (Bilder/SVG: Datei je Seite)
                                                --view: map, gantt, outline, kanban, brainstorm,
                                                slides, details oder all (alles, auch alle Seiten)
                                                --options: weitere Angaben von file.export, z. B.
                                                '{\"branches\":[\"0\"],\"levels\":2,\"omit\":[\"notes\"]}'
  mindfrei-cli new <datei.mm> [titel] [vorlage 0-42] [--force]
  mindfrei-cli update-check                     auf GitHub nach einer neuen Version suchen
  mindfrei-cli mcp [datei.mm]                   MCP-Server über stdio (für KI-Agenten)

Geschützte Dateien: Kennwort in der Umgebungsvariable MINDFREI_PASSWORD übergeben;
schützen mit  mindfrei-cli run plan.mm file.protect '{\"password\":\"…\"}'

Punkte werden mit id, path (\"2/0\") oder find (exakter Text) angesprochen, z. B.:
  mindfrei-cli run plan.mm node.addChild '{\"path\":\"1\",\"text\":\"Neue Aufgabe\"}'";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // eigener Thread mit 32 MB Stack: tief verschachtelte Maps sicher verarbeiten
    let res = std::thread::Builder::new()
        .stack_size(32 << 20)
        .spawn(move || run(&args))
        .map_err(|e| e.to_string())
        .and_then(|h| h.join().map_err(|_| "interner Fehler".to_string()))
        .and_then(|r| r);
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Fehler: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Öffnet eine Datei; geschützte mit dem Kennwort aus `MINDFREI_PASSWORD`.
fn open(f: &str) -> Result<Session, String> {
    let pw = std::env::var("MINDFREI_PASSWORD").ok();
    Session::open_with(f, pw.as_deref()).map_err(|e| {
        if e == mindfrei_core::crypt::NEEDS_PASSWORD {
            format!("{e} – Kennwort in MINDFREI_PASSWORD angeben")
        } else {
            e
        }
    })
}

fn params(s: Option<&String>) -> Result<Value, String> {
    match s {
        None => Ok(json!({})),
        Some(t) => serde_json::from_str(t).map_err(|e| format!("ungültiges JSON: {e}")),
    }
}

/// Schreibt auf die Ausgabe. Liest dort niemand mehr mit (`… | head`), ist das kein Fehler:
/// Der Befehl läuft zu Ende und speichert.
fn say(text: &str) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}

fn print(v: &Value) {
    match v.get("content").and_then(Value::as_str) {
        Some(c) if v.as_object().is_some_and(|o| o.len() == 1) => say(c),
        _ => say(&format!("{}\n", serde_json::to_string_pretty(v).unwrap_or_default())),
    }
}

/// Speichert in die Ausgangsdatei – auch nach file.new/open/import, die die Sitzung ersetzen.
fn save_if_changed(s: &mut Session, orig: &str, replaced: bool) -> Result<(), String> {
    let is_mm = std::path::Path::new(orig).extension().is_some_and(|e| e.eq_ignore_ascii_case("mm"));
    if replaced || s.path.is_none() {
        if !is_mm {
            return Err(format!("{orig} ist keine .mm-Datei – Ergebnis mit file.saveAs {{\"path\":\"ziel.mm\"}} speichern"));
        }
        s.execute_headless("file.saveAs", json!({"path": orig, "overwrite": true}))?;
    } else if s.dirty {
        s.execute_headless("file.save", json!({}))?;
    }
    Ok(())
}

fn replaces_session(id: &str) -> bool {
    matches!(id, "file.new" | "file.open" | "file.import")
}

fn run(args: &[String]) -> Result<(), String> {
    // Bilder, SVG und PDF mit dem Zeichenkern der App
    mindfrei_ui_egui::register_renderer();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let file = args.get(1);
    let need_file = || file.ok_or_else(|| "Datei fehlt".to_string());
    match cmd {
        "help" | "-h" | "--help" => say(&format!("{HELP}\n")),
        "-V" | "--version" => println!("mindfrei-cli {}", mindfrei_core::build::full()),
        "update-check" => match mindfrei_ui_egui::update::check()? {
            Some(r) => println!("Neue Version {} verfügbar: {}", r.version, r.page),
            None => println!("Mindfrei {} ist aktuell", env!("CARGO_PKG_VERSION")),
        },
        "commands" => {
            for c in command_specs() {
                let sc = c.shortcut.map(|s| format!("  [{s}]")).unwrap_or_default();
                say(&format!("{:<20} {}{}\n{:<20} {}\n", c.id, c.label, sc, "", c.params));
            }
        }
        "show" => {
            let mut s = open(need_file()?)?;
            print(&s.execute_headless("file.export", json!({"format": "txt"}))?);
        }
        "info" => {
            let mut s = open(need_file()?)?;
            print(&s.execute_headless("inspect.stats", json!({}))?);
        }
        "run" => {
            let mut s = open(need_file()?)?;
            let id = args.get(2).ok_or("Befehl fehlt")?;
            let r = s.execute_headless(id, params(args.get(3))?)?;
            print(&r);
            if let Some(why) = s.why_unchanged() {
                eprintln!("Nichts geändert: {why}");
            }
            let f = need_file()?;
            if s.dirty || replaces_session(id) {
                save_if_changed(&mut s, f, replaces_session(id))?;
            }
        }
        "batch" => {
            let mut s = open(need_file()?)?;
            let mut replaced = false;
            let stdin = std::io::stdin();
            for (n, line) in stdin.lock().lines().enumerate() {
                let line = line.map_err(|e| e.to_string())?;
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let (id, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
                let p = if rest.trim().is_empty() { json!({}) } else { serde_json::from_str(rest).map_err(|e| format!("Zeile {}: {e}", n + 1))? };
                s.execute_headless(id, p).map_err(|e| format!("Zeile {}: {e}", n + 1))?;
                if let Some(why) = s.why_unchanged() {
                    eprintln!("Zeile {}: {id} hat nichts geändert: {why}", n + 1);
                }
                // mit file.saveAs hat das Ergebnis seinen eigenen Platz, die Ausgangsdatei bleibt, wie sie ist
                replaced = replaces_session(id) || replaced && id != "file.saveAs";
            }
            if s.dirty || replaced {
                save_if_changed(&mut s, need_file()?, replaced)?;
            }
            say(&format!("{} Punkte\n", s.map.count()));
        }
        "export" => {
            let mut s = open(need_file()?)?;
            let mut rest: Vec<&String> = Vec::new();
            let mut p = json!({});
            let mut it = args.iter().skip(2);
            while let Some(a) = it.next() {
                let (key, inline) = a.split_once('=').map_or((a.as_str(), None), |(k, v)| (k, Some(v.to_string())));
                if !matches!(key, "--pages" | "--view" | "--options") {
                    rest.push(a);
                    continue;
                }
                let v = inline.or_else(|| it.next().cloned()).ok_or_else(|| format!("{key} braucht einen Wert"))?;
                if key == "--options" {
                    for (k, x) in params(Some(&v))?.as_object().ok_or("--options braucht ein JSON-Objekt")? {
                        p[k] = x.clone();
                    }
                } else {
                    p[key.trim_start_matches('-')] = json!(v);
                }
            }
            let fmt = rest.first().ok_or("Format fehlt (md, opml, txt, mm, html, docx, xlsx, pptx, xmind, mmap, json, km, ics, csv, enex, png, jpg, bmp, tiff, webp, gif, svg, pdf, eps, ps)")?;
            p["format"] = json!(fmt);
            if let Some(t) = rest.get(1) {
                p["path"] = json!(t);
            }
            print(&s.execute_headless("file.export", p)?);
        }
        "new" => {
            let path = need_file()?;
            let force = args.iter().any(|a| a == "--force");
            let mut s = Session::default();
            let mut p = json!({});
            let rest: Vec<&String> = args.iter().skip(2).filter(|a| *a != "--force").collect();
            if let Some(t) = rest.first() {
                p["title"] = json!(t);
            }
            if let Some(t) = rest.get(1) {
                p["template"] = json!(t.parse::<u64>().map_err(|_| "Vorlage: Nummer ab 0")?);
            }
            s.execute_headless("file.new", p)?;
            // der Befehl ergänzt „.mm“ und sieht erst dann nach, ob es die Datei schon gibt
            let r = s.execute_headless("file.saveAs", json!({"path": path, "overwrite": force})).map_err(|e| e.replace("mit `overwrite: true`", "mit --force"))?;
            say(&format!("angelegt: {}\n", r["path"].as_str().unwrap_or(path)));
        }
        "mcp" => {
            let session = match file {
                Some(f) => open(f)?,
                None => Session::default(),
            };
            let mut srv = mcp::Server::new(session);
            let stdin = std::io::stdin();
            srv.serve(stdin.lock(), std::io::stdout()).map_err(|e| e.to_string())?;
        }
        "eval" => {
            // Hilfsmodus für Tests: JSON-RPC-Nachrichten von stdin, Antworten auf stdout
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf).map_err(|e| e.to_string())?;
            let mut srv = mcp::Server::new(Session::default());
            srv.serve(buf.as_bytes(), std::io::stdout()).map_err(|e| e.to_string())?;
        }
        other => return Err(format!("unbekannter Unterbefehl „{other}“\n\n{HELP}")),
    }
    Ok(())
}
