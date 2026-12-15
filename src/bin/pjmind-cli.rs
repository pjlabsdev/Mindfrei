//! Kommandozeile für PJmind – dieselben Befehle wie in der Oberfläche, ohne Fenster.
//! Nach dem Vorbild von `gridcraft-cli` (MIT/Apache-2.0).

use pjmind::engine::{command_specs, Session};
use pjmind::mcp;
use serde_json::{json, Value};
use std::io::{BufRead, Read};
use std::process::ExitCode;

const HELP: &str = "PJmind-Kommandozeile

Verwendung:
  pjmind-cli commands                         alle Befehle mit Parametern
  pjmind-cli show <datei.mm>                  Gliederung ausgeben
  pjmind-cli info <datei.mm>                  Kennzahlen als JSON
  pjmind-cli run <datei.mm> <befehl> [json]   einen Befehl ausführen; Änderungen werden gespeichert
  pjmind-cli batch <datei.mm>                 Befehle zeilenweise von stdin: <befehl> [json]
  pjmind-cli export <datei.mm> <md|opml|txt|mm> [ziel]
  pjmind-cli new <datei.mm> [titel] [vorlage 0-4]
  pjmind-cli mcp [datei.mm]                   MCP-Server über stdio (für KI-Agenten)

Punkte werden mit id, path (\"2/0\") oder find (exakter Text) angesprochen, z. B.:
  pjmind-cli run plan.mm node.addChild '{\"path\":\"1\",\"text\":\"Neue Aufgabe\"}'";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Fehler: {e}");
            ExitCode::FAILURE
        }
    }
}

fn params(s: Option<&String>) -> Result<Value, String> {
    match s {
        None => Ok(json!({})),
        Some(t) => serde_json::from_str(t).map_err(|e| format!("ungültiges JSON: {e}")),
    }
}

fn print(v: &Value) {
    match v.get("content").and_then(Value::as_str) {
        Some(c) if v.as_object().is_some_and(|o| o.len() == 1) => print!("{c}"),
        _ => println!("{}", serde_json::to_string_pretty(v).unwrap_or_default()),
    }
}

fn save_if_changed(s: &mut Session) -> Result<(), String> {
    if s.dirty {
        s.execute_headless("file.save", json!({}))?;
    }
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let file = args.get(1);
    let need_file = || file.ok_or_else(|| "Datei fehlt".to_string());
    match cmd {
        "help" | "-h" | "--help" => println!("{HELP}"),
        "-V" | "--version" => println!("pjmind-cli {}", env!("CARGO_PKG_VERSION")),
        "commands" => {
            for c in command_specs() {
                let sc = c.shortcut.map(|s| format!("  [{s}]")).unwrap_or_default();
                println!("{:<20} {}{}\n{:<20} {}", c.id, c.label, sc, "", c.params);
            }
        }
        "show" => {
            let mut s = Session::open(need_file()?)?;
            print(&s.execute_headless("file.export", json!({"format": "txt"}))?);
        }
        "info" => {
            let mut s = Session::open(need_file()?)?;
            print(&s.execute_headless("inspect.stats", json!({}))?);
        }
        "run" => {
            let mut s = Session::open(need_file()?)?;
            let id = args.get(2).ok_or("Befehl fehlt")?;
            let r = s.execute_headless(id, params(args.get(3))?)?;
            print(&r);
            save_if_changed(&mut s)?;
        }
        "batch" => {
            let mut s = Session::open(need_file()?)?;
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
            }
            save_if_changed(&mut s)?;
            println!("{} Punkte", s.map.count());
        }
        "export" => {
            let mut s = Session::open(need_file()?)?;
            let fmt = args.get(2).ok_or("Format fehlt (md, opml, txt, mm)")?;
            let mut p = json!({"format": fmt});
            if let Some(t) = args.get(3) {
                p["path"] = json!(t);
            }
            print(&s.execute_headless("file.export", p)?);
        }
        "new" => {
            let path = need_file()?;
            let mut s = Session::default();
            let mut p = json!({});
            if let Some(t) = args.get(2) {
                p["title"] = json!(t);
            }
            if let Some(t) = args.get(3) {
                p["template"] = json!(t.parse::<u64>().map_err(|_| "Vorlage 0–4")?);
            }
            s.execute_headless("file.new", p)?;
            s.execute_headless("file.saveAs", json!({"path": path}))?;
            println!("angelegt: {path}");
        }
        "mcp" => {
            let session = match file {
                Some(f) => Session::open(f)?,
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
