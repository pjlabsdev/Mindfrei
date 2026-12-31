//! Verbindung zum laufenden Zotero auf diesem Rechner: seine Schnittstelle unter
//! `localhost:23119/api` antwortet wie die im Netz und braucht keine Anmeldung.

use super::{parse, Source};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

const PORT: u16 = 23119;
/// So viel nimmt Mindfrei höchstens entgegen.
const MAX_ANSWER: u64 = 32 * 1024 * 1024;

const NOT_THERE: &str = "Zotero antwortet nicht. Läuft Zotero (ab Version 7) auf diesem Rechner?";
const NOT_ALLOWED: &str = "Zotero lässt andere Programme nicht zu. In Zotero unter Einstellungen › Erweitert erlauben, dass andere Anwendungen auf diesem Rechner mit Zotero kommunizieren";

/// Sucht in „Meine Bibliothek“, zuletzt Geändertes zuerst.
pub fn search(query: &str, limit: usize) -> Result<Vec<Source>, String> {
    ask(PORT, query, limit)
}

pub(super) fn ask(port: u16, query: &str, limit: usize) -> Result<Vec<Source>, String> {
    let q: String = query.trim().bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let q = if q.is_empty() { q } else { format!("&q={q}") };
    let path = format!("/api/users/0/items/top?format=csljson&sort=dateModified&direction=desc&limit={limit}{q}");
    let body = get(port, &path)?;
    // eine leere Bibliothek ist kein Fehler
    if body.chars().filter(|c| !c.is_whitespace()).collect::<String>().ends_with("[]}") || body.trim() == "[]" {
        return Ok(Vec::new());
    }
    let mut list = parse(&body)?;
    list.truncate(limit);
    // Schlüssel von Zotero sind Adressen: eigene sind lesbarer
    list.iter_mut().for_each(|s| s.key.clear());
    Ok(list)
}

fn get(port: u16, path: &str) -> Result<String, String> {
    let to = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    // auf einem ausgelasteten Rechner dauert selbst das; läuft Zotero nicht, lehnt das System von selbst ab
    let mut s = TcpStream::connect_timeout(&to, Duration::from_secs(8)).map_err(|_| NOT_THERE)?;
    let limit = Some(Duration::from_secs(20));
    s.set_read_timeout(limit).and_then(|_| s.set_write_timeout(limit)).map_err(|e| e.to_string())?;
    // HTTP/1.0: Die Antwort kommt am Stück und endet mit der Verbindung
    let request = format!("GET {path} HTTP/1.0\r\nHost: localhost:{port}\r\nZotero-API-Version: 3\r\nConnection: close\r\n\r\n");
    s.write_all(request.as_bytes()).map_err(|_| NOT_THERE)?;
    let all = received(s);
    let end = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or(NOT_THERE)?;
    let head = String::from_utf8_lossy(&all[..end]).to_ascii_lowercase();
    match head.split_whitespace().nth(1) {
        Some("200") => {}
        Some("403") => return Err(NOT_ALLOWED.into()),
        Some("404") => return Err("Dieses Zotero ist zu alt: Es braucht Version 7 oder neuer".into()),
        c => return Err(format!("Zotero meldet einen Fehler ({})", c.unwrap_or("?"))),
    }
    let body = &all[end + 4..];
    let body = if head.contains("transfer-encoding: chunked") { unchunk(body) } else { body.to_vec() };
    String::from_utf8(body).map_err(|_| "Die Antwort von Zotero ist unlesbar".into())
}

/// Alles bis zum Ende der Verbindung. Windows meldet ihr Schließen manchmal als Abbruch: Was bis dahin
/// ankam, gilt trotzdem. Eine halbe Antwort fällt danach beim Lesen auf.
pub(super) fn received(from: impl Read) -> Vec<u8> {
    let mut all = Vec::new();
    let _ = from.take(MAX_ANSWER).read_to_end(&mut all);
    all
}

fn unchunk(mut b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(i) = b.windows(2).position(|w| w == b"\r\n") {
        let n = std::str::from_utf8(&b[..i]).ok().and_then(|h| usize::from_str_radix(h.split(';').next()?.trim(), 16).ok()).unwrap_or(0);
        let Some(part) = b.get(i + 2..(i + 2).saturating_add(n)).filter(|_| n > 0) else { break };
        out.extend_from_slice(part);
        b = b.get(i + 4 + n..).unwrap_or_default();
    }
    out
}
