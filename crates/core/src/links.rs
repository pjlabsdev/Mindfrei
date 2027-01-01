//! Ziel eines Links am Punkt: anderer Punkt, Adresse im Netz oder Datei.

use crate::model::{Map, NodeId};
use std::path::{Path, PathBuf};

mod danger;
pub use danger::{is_command_url, is_program};

#[cfg(test)]
mod pages_tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// Punkt der Map mit dieser Kennung (`#id`)
    Topic(String),
    /// Adresse mit Schema, für den Browser bzw. das Mailprogramm
    Url(String),
    /// Datei oder Ordner, für das System
    File(PathBuf),
}

/// Seite und Punkt mit der Kennung `uid`: zuerst auf der Seite `own`, sonst auf der ersten, die sie hat.
/// Auf einer Seite, die bis 0.8.0 kopiert wurde, gibt es dieselbe Kennung noch einmal, dort ist der eigene Punkt gemeint.
pub fn topic_on(pages: &[&Map], own: usize, uid: &str) -> Option<(usize, NodeId)> {
    let on = |p: usize| Some((p, crate::slides::node_of(pages.get(p)?, uid)?));
    on(own).or_else(|| (0..pages.len()).find_map(on))
}

/// Link des Punkts, wenn er aus der Map hinausführt: Manche Formate kennen keine Kennungen von Punkten,
/// dort ginge ein Link auf einen anderen Punkt ins Leere.
pub fn outside(n: &crate::model::Node) -> Option<&str> {
    n.link.as_deref().filter(|l| !l.trim_start().starts_with('#'))
}

/// Seite und Punkt aller Ziele, zu denen ein Link dieser Seiten führt.
pub fn goals(pages: &[&Map]) -> std::collections::HashSet<(usize, NodeId)> {
    let links = pages.iter().enumerate().flat_map(|(i, m)| m.nodes.iter().filter(|n| n.alive).filter_map(move |n| Some((i, n.link.as_deref()?.trim().strip_prefix('#')?))));
    links.filter_map(|(i, uid)| topic_on(pages, i, uid)).collect()
}

/// Endungen, die nach Datei aussehen und keine Adresse im Netz sind („Bericht.pdf“).
const FILE_EXT: &[&str] = &[
    "mm", "xmind", "opml", "md", "txt", "rtf", "pdf", "doc", "docx", "odt", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp", "png", "jpg", "jpeg", "gif", "bmp", "svg", "webp", "tif", "tiff", "heic",
    "zip", "rar", "gz", "tar", "json", "xml", "html", "htm", "mp3", "wav", "mp4", "mov", "avi", "mkv", "dwg", "dxf", "step", "stp", "exe", "dmg", "pages", "numbers", "key",
];

/// Wohin führt der Link `l`? `base` ist der Ordner der Map (für relative Pfade).
/// Adressen gehen auch ohne Schema: `www.beispiel.de`, `beispiel.de/seite`, `name@beispiel.de`.
pub fn resolve(l: &str, base: Option<&Path>) -> Option<LinkTarget> {
    let l = l.trim();
    if l.is_empty() {
        return None;
    }
    if let Some(uid) = l.strip_prefix('#') {
        return Some(LinkTarget::Topic(uid.to_string()));
    }
    let low = l.to_ascii_lowercase();
    if low.starts_with("file:") {
        return Some(LinkTarget::File(file_url_path(&l["file:".len()..])));
    }
    if l.contains("://") || low.starts_with("mailto:") || low.starts_with("tel:") {
        return Some(LinkTarget::Url(l.to_string()));
    }
    let path = file_path(l, base);
    if path.exists() {
        return Some(LinkTarget::File(path));
    }
    if is_mail(l) {
        return Some(LinkTarget::Url(format!("mailto:{l}")));
    }
    if is_web(l) {
        // der eigene Rechner und Geräte im Netz (IP-Adresse) antworten meist ohne Verschlüsselung
        let host = low.split([':', '/', '?', '#']).next().unwrap_or("");
        let scheme = if host == "localhost" || is_ip(host) { "http" } else { "https" };
        return Some(LinkTarget::Url(format!("{scheme}://{l}")));
    }
    Some(LinkTarget::File(path))
}

/// Die ganze Adresse eines Links ins Netz, an eine E-Mail-Adresse oder Telefonnummer, mit Schema.
pub fn address(l: &str) -> Option<String> {
    match resolve(l, None)? {
        LinkTarget::Url(u) => Some(u),
        _ => None,
    }
}

fn file_path(l: &str, base: Option<&Path>) -> PathBuf {
    if let (Some(rest), Some(home)) = (l.strip_prefix("~/"), std::env::var_os("HOME")) {
        return Path::new(&home).join(rest);
    }
    let p = PathBuf::from(l);
    match base {
        Some(b) if p.is_relative() => b.join(p),
        _ => p,
    }
}

/// Pfad aus dem Teil nach `file:` – mit `%20` und Ähnlichem oder unverändert geschrieben.
pub(crate) fn file_url_path(rest: &str) -> PathBuf {
    let rest = match rest.strip_prefix("//") {
        Some(r) if r.starts_with("localhost/") => r["localhost".len()..].to_string(),
        // Netzwerkfreigabe: file://server/freigabe/… (nicht file:///… und nicht file://C:\…)
        Some(r) if r.split_once('/').is_some_and(|(host, _)| !host.is_empty() && !host.contains([':', '\\', '~']) && !host.starts_with('.')) => format!("//{r}"),
        Some(r) => r.to_string(),
        None => rest.to_string(),
    };
    // Windows: file:///C:/Ordner
    let b = rest.as_bytes();
    let rest = if b.len() > 2 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b':' { rest[1..].to_string() } else { rest };
    let plain = PathBuf::from(&rest);
    if plain.exists() {
        return plain;
    }
    percent_decode(&rest).map(PathBuf::from).unwrap_or(plain)
}

/// Dateien aus einer Liste von Adressen, wie sie andere Programme beim Ziehen und Kopieren schicken
/// (`text/uri-list`): eine je Zeile, `#` leitet eine Bemerkung ein. Webadressen sind keine Dateien.
pub fn uri_list(text: &str) -> Vec<PathBuf> {
    text.lines().filter_map(|l| l.trim().strip_prefix("file:")).map(file_url_path).collect()
}

pub(crate) fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()));
        match (b[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// Ist der ganze Text eine Adresse, die beim Einfügen zum Link wird? Nur eindeutige Schreibweisen
/// (`https://…`, `www.…`, `name@beispiel.de`): „Node.js“ und „Plan.md“ bleiben Text.
pub fn pasted_link(t: &str) -> Option<&str> {
    let t = t.trim();
    if t.contains(char::is_whitespace) {
        return None;
    }
    let low = t.to_ascii_lowercase();
    let web = ["https://", "http://"].iter().any(|s| low.strip_prefix(s).is_some_and(|r| r.starts_with(char::is_alphanumeric) || r.starts_with('[')));
    let www = low.starts_with("www.") && is_web(t);
    let mail = low.strip_prefix("mailto:").map_or_else(|| is_mail(t), is_mail);
    (web || www || mail).then_some(t)
}

fn is_mail(l: &str) -> bool {
    l.split_once('@').is_some_and(|(name, host)| !name.is_empty() && !l.contains(['/', '\\', ' ']) && !host.contains('@') && is_host(host))
}

/// Rechnername mit Endung: `beispiel.de`, `www.müller.at`.
fn is_host(h: &str) -> bool {
    let labels: Vec<&str> = h.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-'))
        && labels.last().is_some_and(|t| t.chars().count() >= 2 && t.chars().all(char::is_alphabetic))
}

fn is_ip(h: &str) -> bool {
    h.parse::<std::net::Ipv4Addr>().is_ok()
}

fn is_web(l: &str) -> bool {
    if l.contains([' ', '\\']) {
        return false;
    }
    let host = l.split(['/', '?', '#']).next().unwrap_or("");
    // Anschluss (beispiel.de:8080) abtrennen
    let name = host.split_once(':').filter(|(_, p)| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit())).map_or(host, |(n, _)| n);
    if name.eq_ignore_ascii_case("localhost") || is_ip(name) {
        return true;
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    is_host(name) && (name.to_ascii_lowercase().starts_with("www.") || host.len() < l.len() || !FILE_EXT.contains(&ext.as_str()))
}

/// Die Mindmap zieht aus dem Ordner `from` in den Ordner `to` (`None`: noch unbekannt). Bilder und
/// Links mit relativem Pfad, deren Datei nur dort liegt, bekommen den vollen Pfad. Gibt den Stand
/// davor zurück, wenn es etwas zu ändern gab.
pub(crate) fn rehome(map: &mut Map, from: &Path, to: Option<&Path>) -> Option<Map> {
    let from = if from.as_os_str().is_empty() { std::env::current_dir().ok()? } else { std::path::absolute(from).ok()? };
    let moved = |l: &str| {
        let l = l.trim();
        if l.is_empty() || l.starts_with(['#', '~']) || l.contains("://") || crate::media::is_embedded(l) || crate::media::is_clipart(l) || Path::new(l).is_absolute() {
            return None;
        }
        let path = from.join(l);
        (path.exists() && !to.is_some_and(|d| d.join(l).exists())).then(|| path.display().to_string())
    };
    type Found = Vec<(NodeId, (Option<String>, Option<String>))>;
    let found = |m: &Map| -> Found {
        let one = |id: NodeId| (moved(m.nodes[id].image.as_deref().unwrap_or("")), moved(m.nodes[id].link.as_deref().unwrap_or("")));
        (0..m.nodes.len()).map(|id| (id, one(id))).filter(|(_, f)| *f != (None, None)).collect()
    };
    let lists: Vec<_> = std::iter::once(&*map).chain(map.pages.iter().map(|p| &p.map)).map(found).collect();
    if lists.iter().all(Vec::is_empty) {
        return None;
    }
    let before = map.clone();
    let mut lists = lists.into_iter();
    let set = |m: &mut Map, list: Found| {
        for (id, (image, link)) in list {
            let n = &mut m.nodes[id];
            n.image = image.map(Into::into).or_else(|| n.image.take());
            n.link = link.or_else(|| n.link.take());
        }
    };
    set(map, lists.next().unwrap_or_default());
    for (p, list) in map.pages.iter_mut().zip(lists) {
        set(&mut p.map, list);
    }
    Some(before)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(l: &str) -> Option<String> {
        match resolve(l, None) {
            Some(LinkTarget::Url(u)) => Some(u),
            _ => None,
        }
    }

    #[test]
    fn web_addresses_with_and_without_scheme() {
        assert_eq!(url("https://a.de/x").as_deref(), Some("https://a.de/x"));
        assert_eq!(url(" www.pjlabs.dev ").as_deref(), Some("https://www.pjlabs.dev"));
        assert_eq!(url("pjlabs.dev/seite?a=1").as_deref(), Some("https://pjlabs.dev/seite?a=1"));
        assert_eq!(url("localhost:8080/a").as_deref(), Some("http://localhost:8080/a"));
        assert_eq!(url("localhost.beispiel.de/a").as_deref(), Some("https://localhost.beispiel.de/a"));
        assert_eq!(url("192.168.1.20:8080/status").as_deref(), Some("http://192.168.1.20:8080/status"));
        assert_eq!(url("beispiel.app").as_deref(), Some("https://beispiel.app"));
        assert_eq!(url("info@pjlabs.dev").as_deref(), Some("mailto:info@pjlabs.dev"));
        assert_eq!(url("mailto:info@pjlabs.dev").as_deref(), Some("mailto:info@pjlabs.dev"));
        assert_eq!(resolve("  ", None), None);
    }

    /// Was in der Map ohne Schema angeklickt werden kann, geht auch aus einer exportierten Datei.
    #[test]
    fn exported_links_carry_their_scheme() {
        use crate::export::href;
        for (l, want) in [
            ("www.beispiel.de/a", "https://www.beispiel.de/a"),
            ("name@beispiel.de", "mailto:name@beispiel.de"),
            ("tel:+43 1 234", "tel:+43 1 234"),
            ("https://a.de/", "https://a.de/"),
            ("Bericht.pdf", "Bericht.pdf"),
            ("#abc", "#abc"),
        ] {
            assert_eq!(href(l).as_deref(), Some(want), "{l}");
        }
        assert!(href("javascript:alert(1)").is_none() && href("javascript://a.de/%0aalert(1)").is_none());
        let mut m = Map::new("M");
        for l in ["www.beispiel.de", "name@beispiel.de", "tel:+431234"] {
            let id = m.add_child(m.root, "T");
            m.nodes[id].link = Some(l.into());
        }
        for text in [crate::export::html(&m), crate::export::markdown(&m), crate::export::opml(&m)] {
            for want in ["https://www.beispiel.de", "mailto:name@beispiel.de", "tel:+431234"] {
                assert!(text.contains(want), "{want}: {text}");
            }
        }
    }

    #[test]
    fn topics_and_files() {
        assert_eq!(resolve("#abc", None), Some(LinkTarget::Topic("abc".into())));
        let base = Path::new("/karten");
        assert_eq!(resolve("Bericht.pdf", Some(base)), Some(LinkTarget::File("/karten/Bericht.pdf".into())));
        assert_eq!(resolve("file:///tmp/Mein%20Plan%20100%25.mm", None), Some(LinkTarget::File("/tmp/Mein Plan 100%.mm".into())));
        assert_eq!(resolve("file:///C:/Ordner/a.txt", None), Some(LinkTarget::File("C:/Ordner/a.txt".into())));
        assert_eq!(resolve("file://server/freigabe/a.mm", None), Some(LinkTarget::File("//server/freigabe/a.mm".into())));
        assert_eq!(resolve("file://localhost/tmp/a.mm", None), Some(LinkTarget::File("/tmp/a.mm".into())));
        // eine vorhandene Datei gewinnt gegen eine Adresse
        let dir = std::env::temp_dir().join(format!("mindfrei-links-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notiz.de"), "x").unwrap();
        assert_eq!(resolve("notiz.de", Some(&dir)), Some(LinkTarget::File(dir.join("notiz.de"))));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_list_of_addresses_names_files() {
        let text = "# Auswahl\r\nfile:///tmp/Pl%C3%A4ne%20neu/a%25.png\r\nhttps://example.org/x\r\nfile://localhost/tmp/b.pdf\r\n";
        assert_eq!(uri_list(text), [PathBuf::from("/tmp/Pläne neu/a%.png"), PathBuf::from("/tmp/b.pdf")]);
        assert!(uri_list("").is_empty());
    }

    #[test]
    fn only_clear_addresses_become_links() {
        for t in ["https://a.de/x?y=1", " HTTP://localhost:8080 ", "www.beispiel.de/seite", "name@beispiel.de", "mailto:name@beispiel.de"] {
            assert_eq!(pasted_link(t), Some(t.trim()), "{t}");
        }
        for t in ["", "Node.js", "beispiel.de", "Plan.md", "https://", "siehe https://a.de", "a@b", "www.", "file:///etc/passwd", "javascript:alert(1)"] {
            assert_eq!(pasted_link(t), None, "{t}");
        }
    }
}
