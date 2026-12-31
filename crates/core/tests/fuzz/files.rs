//! Beschädigte Dateien öffnen und Maps mit ungewöhnlichen Texten exportieren.

use super::*;
use mindfrei_core::mm;
use std::collections::BTreeMap;

/// Bytes an einer Stelle ändern, streichen, verdoppeln, abschneiden oder durch Tückisches ersetzen.
fn damage(r: &mut R, data: &mut Vec<u8>) {
    const NASTY: &[&[u8]] = &[b"<", b">", b"&#xFFFF;", b"&", b"\"", b"{", b"[[[[", b"]", b"null", b"-1", b"1e999", b"99999999999999999999", b"\0", b"\xff\xfe", "ä€😀".as_bytes(), b"</node>", b"<node>", b"\n\n", b"%", b"NaN"];
    for _ in 0..1 + r.u(4) {
        if data.is_empty() {
            return;
        }
        let at = r.u(data.len());
        let end = (at + 1 + r.u(60)).min(data.len());
        match r.u(7) {
            0 => data[at] = r.u(256) as u8,
            1 => data[at] ^= 1 << r.u(8),
            2 => drop(data.drain(at..end)),
            3 => {
                let part = data[at..end].to_vec();
                data.splice(at..at, part);
            }
            4 if r.u(4) == 0 => data.truncate(at),
            // eine Zahl oder ein Wort wird tückisch
            5 => {
                let from = (at..data.len()).find(|&i| data[i].is_ascii_digit()).unwrap_or(at);
                let to = (from..data.len()).find(|&i| !data[i].is_ascii_digit()).unwrap_or(from);
                data.splice(from..to, r.of(NASTY).iter().copied());
            }
            _ => drop(data.splice(at..at, r.of(NASTY).iter().copied())),
        }
    }
}

/// In einem Zip-Paket einen Teil beschädigen: Als Ganzes verändert, scheitert es nur an der Prüfsumme.
fn damage_inside(r: &mut R, zipped: &[u8]) -> Option<Vec<u8>> {
    use std::io::{Read, Write};
    let mut from = zip::ZipArchive::new(std::io::Cursor::new(zipped)).ok()?;
    let hit = r.u(from.len());
    let mut to = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..from.len() {
        let mut part = from.by_index(i).ok()?;
        let name = part.name().unwrap().to_string();
        let mut data = Vec::new();
        part.read_to_end(&mut data).ok()?;
        if i == hit {
            damage(r, &mut data);
        }
        to.start_file(name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).ok()?;
        to.write_all(&data).ok()?;
    }
    Some(to.finish().ok()?.into_inner())
}

#[test]
fn damaged_files_do_not_crash() {
    let dir = std::env::temp_dir().join(format!("mindfrei-fuzz-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = commands::settled(0);
    let mut files = Vec::new();
    for ext in ["mm", "opml", "md", "txt", "html", "docx", "xmind", "mmap", "json", "km"] {
        let path = dir.join(format!("heil.{ext}"));
        s.execute("file.export", json!({"path": path, "format": ext})).unwrap_or_else(|e| panic!("{ext}: {e}"));
        files.push((ext.to_string(), std::fs::read(&path).unwrap()));
    }
    // weitere Dateien, etwa PDF aus der App oder Beispiele anderer Programme
    for f in std::env::var("FUZZ_FILES").iter().flat_map(|d| std::fs::read_dir(d).unwrap()) {
        let f = f.unwrap().path();
        files.push((f.extension().unwrap().to_string_lossy().into(), std::fs::read(&f).unwrap()));
    }
    let mut wrong = BTreeMap::<String, String>::new();
    let from = setting("FUZZ_SEED", 1);
    for seed in from..from + setting("FUZZ_COUNT", 12) * 20 {
        for (ext, whole) in &files {
            let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let mut data = whole.clone();
            if data.starts_with(b"PK") && r.u(8) > 0 {
                data = damage_inside(&mut r, &data).unwrap();
            } else {
                damage(&mut r, &mut data);
            }
            let path = dir.join(format!("kaputt.{ext}"));
            std::fs::write(&path, &data).unwrap();
            let began = std::time::Instant::now();
            let read = std::panic::catch_unwind(|| mindfrei_core::import::import_file(&path));
            let mut note = |what: String| {
                wrong.entry(format!("{ext}: {what}")).or_insert_with(|| {
                    if std::env::var("FUZZ_KEEP").is_ok() {
                        let _ = std::fs::write(dir.join(format!("fund-{seed}.{ext}")), &data);
                    }
                    format!("Startwert {seed}, {}", dir.display())
                });
            };
            match read {
                Err(_) => note("Absturz".into()),
                Ok(Ok(map)) => {
                    if let Err(e) = mm::parse(&mm::write(&map)) {
                        note(format!("gelesen, aber gespeichert unlesbar: {}", e.0));
                    }
                }
                Ok(Err(_)) => {}
            }
            if began.elapsed().as_secs_f32() > 3.0 {
                note(format!("langsam, {:.1} s", began.elapsed().as_secs_f32()));
            }
        }
    }
    for (what, how) in &wrong {
        println!("FUND {what}\n     {how}");
    }
    if std::env::var("FUZZ_KEEP").is_err() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}

/// Ist das wohlgeformtes XML ohne Zeichen, die XML 1.0 verbietet?
fn xml_error(text: &str) -> Option<String> {
    use quick_xml::events::Event;
    let mut reader = quick_xml::Reader::from_str(text);
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => break,
            Ok(Event::Start(e) | Event::Empty(e)) => {
                if let Some(e) = e.attributes().find_map(Result::err) {
                    return Some(format!("{e}"));
                }
            }
            Ok(_) => {}
            Err(e) => return Some(e.to_string()),
        }
    }
    let banned = |c: u32| c < 0x20 && !matches!(c, 9 | 10 | 13) || matches!(c, 0xFFFE | 0xFFFF);
    if let Some(c) = text.chars().find(|c| banned(*c as u32)) {
        return Some(format!("verbotenes Zeichen {:#x}", c as u32));
    }
    let coded = text.split("&#").skip(1).filter_map(|t| t.split(';').next()).filter_map(|n| match n.strip_prefix('x') {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => n.parse().ok(),
    });
    coded.into_iter().find(|c| banned(*c)).map(|c| format!("verbotenes Zeichen {c:#x} als Verweis"))
}

#[test]
fn odd_maps_export_to_valid_files() {
    use std::io::Read;
    let dir = std::env::temp_dir().join(format!("mindfrei-fuzz-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let odd = ["\u{0}\u{1}\u{b}\u{1f}", "\u{fffe}\u{ffff}", "]]>", "<b>&amp;</b>", "\"'`", "ä€😀", "a\tb\r\nc", "=1+1", "", " ", "--", "\u{200d}\u{202e}x", "%s\\n", "{seite}", "/\\:*?[]", "&#0;", "x".repeat(300).leak()];
    let mut wrong = BTreeMap::<String, String>::new();
    let from = setting("FUZZ_SEED", 1);
    for seed in from..from + setting("FUZZ_COUNT", 12) {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = commands::settled(seed);
        s.execute("page.add", json!({"title": r.of(&odd), "copy": true})).unwrap();
        for id in s.map.preorder() {
            for _ in 0..r.u(4) {
                let t = r.of(&odd).to_string();
                let n = &mut s.map.nodes[id];
                match r.u(9) {
                    0 | 1 => n.text = t,
                    2 => n.note = t,
                    3 => n.link = Some(t),
                    4 => n.callout = Some(t),
                    5 => n.summary = Some(t),
                    6 => n.set_attr(&t, Some(r.of(&odd))),
                    7 => n.table = Some(vec![vec![t, r.of(&odd).into()], vec!["1".into(), r.of(&odd).into()]]),
                    _ => n.font = Some(t),
                }
            }
        }
        for ext in ["mm", "opml", "html", "docx", "xlsx", "pptx", "xmind", "mmap", "json", "km", "enex", "md", "txt", "csv", "ics"] {
            let path = dir.join(format!("a.{ext}"));
            let _ = std::fs::remove_file(&path);
            let mut note = |what: String| {
                wrong.entry(format!("{ext}: {what:.160}")).or_insert(format!("Startwert {seed}"));
            };
            // diese Programme kennen nur eine Seite
            let pages = if matches!(ext, "km" | "mmap") { "current" } else { "all" };
            if let Err(e) = s.execute("file.export", json!({"path": path, "format": ext, "pages": pages})) {
                note(e);
                continue;
            }
            let data = std::fs::read(&path).unwrap();
            if let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(&data)) {
                for i in 0..z.len() {
                    let mut part = z.by_index(i).unwrap();
                    let name = part.name().unwrap().to_string();
                    if name.ends_with(".xml") || name.ends_with(".rels") {
                        let mut text = String::new();
                        part.read_to_string(&mut text).unwrap();
                        if let Some(e) = xml_error(&text) {
                            note(format!("{name}: {e}"));
                        }
                    }
                }
            } else {
                let text = String::from_utf8(data).unwrap();
                if matches!(ext, "mm" | "opml" | "enex") {
                    if let Some(e) = xml_error(&text) {
                        note(e);
                    }
                }
            }
            if mindfrei_core::import::IMPORT_EXT.contains(&ext) {
                match mindfrei_core::import::import_file(&path) {
                    Err(e) => note(format!("nicht wieder lesbar: {e}")),
                    Ok(back) if matches!(ext, "mm" | "xmind" | "json" | "km" | "mmap") => {
                        let points = |m: &mindfrei_core::model::Map| m.count() + m.pages.iter().map(|p| p.map.count()).sum::<usize>();
                        let (all, read) = (if pages == "all" { points(&s.map) } else { s.map.count() }, points(&back));
                        if read != all {
                            note(format!("beim Lesen {read} statt {all} Punkte"));
                        }
                    }
                    Ok(_) => {}
                }
            }
        }
    }
    for (what, how) in &wrong {
        println!("FUND {what}\n     {how}");
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}
