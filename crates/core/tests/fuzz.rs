//! Zufallstests mit den Parametern, die jeder Befehl selbst nennt, und mit beschädigten Dateien.
//! `FUZZ_SEED=100 FUZZ_COUNT=200 [FUZZ_FILES=Ordner] cargo test -p mindfrei-core --test fuzz -- --nocapture`

use mindfrei_core::engine::{command_specs, Session};
use mindfrei_core::mm;
use serde_json::{json, Value};
use std::collections::BTreeMap;

struct R(u64);

impl R {
    fn u(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n.max(1)
    }

    fn of<T: Clone>(&mut self, v: &[T]) -> T {
        v[self.u(v.len())].clone()
    }
}

fn setting(name: &str, or: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

/// Namen und Auswahlwerte aus der Beschreibung der Parameter: `dir: up|down` → („dir“, [up, down]).
fn named(params: &str) -> Vec<(String, Vec<String>)> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut found = Vec::new();
    for (i, _) in params.match_indices(':') {
        let before = params[..i].trim_end_matches('?');
        let start = before.rfind(|c: char| !word(c) && c != '|').map_or(0, |p| p + before[p..].chars().next().unwrap().len_utf8());
        let after = params[i + 1..].trim_start();
        let end = after.find(|c: char| !word(c) && !matches!(c, '|' | '-' | '.' | '#')).unwrap_or(after.len());
        let choices: Vec<String> = after[..end].split('|').filter(|c| !c.is_empty()).map(String::from).collect();
        for name in before[start..].split('|').filter(|n| !n.is_empty()) {
            found.push((name.to_string(), choices.clone()));
        }
    }
    for name in ["id", "row", "col", "ids", "index", "to"] {
        if params.contains(name) {
            found.push((name.into(), Vec::new()));
        }
    }
    found
}

/// Der Punkt, für den der Befehl gemeint ist: Tabellenbefehle treffen meist eine Tabelle.
fn point(r: &mut R, id: &str, s: &Session) -> usize {
    let all = s.map.preorder();
    let fits: Vec<usize> = all.iter().copied().filter(|&n| {
        let n = &s.map.nodes[n];
        match id.split('.').next() {
            Some("table") => n.table.is_some(),
            Some("image") => n.image.is_some(),
            _ => id.starts_with("node.comment") && n.has_comments(),
        }
    }).collect();
    if fits.is_empty() || r.u(6) == 0 { r.of(&all) } else { r.of(&fits) }
}

fn value(r: &mut R, name: &str, choices: &[String], s: &Session, deep: usize) -> Value {
    let points = s.map.preorder();
    match name {
        "id" | "parent" | "from" | "to" | "target" if r.u(8) > 0 => return json!(r.of(&points)),
        "icon" if r.u(4) > 0 => return json!(r.of(&["yes", "full-1", "full-2", "flag", "25%", "bookmark"])),
        "tag" | "tags" if r.u(4) > 0 => return json!(r.of(&["wichtig", "neu", "a,b"])),
        "ids" if r.u(6) > 0 => return json!((0..r.u(5)).map(|_| r.of(&points)).collect::<Vec<_>>()),
        "row" | "col" | "rows" | "cols" | "index" if r.u(5) > 0 => return json!(r.u(5)),
        _ => {}
    }
    let kind = choices.first().map_or("", String::as_str);
    if (matches!(kind, "string" | "Text" | "Tag" | "Name") || matches!(name, "text" | "name" | "find" | "replace" | "style" | "query" | "title")) && r.u(3) > 0 {
        return json!(r.of(&["wichtig", "neu", "x", "Punkt 1.1", "Kind", "a\tb\nc\td", "Ozean", "grid", "ä€😀", ""]));
    }
    if (matches!(kind, "n" | "number" | "Zahl" | "px") || kind.starts_with(|c: char| c.is_ascii_digit())) && r.u(3) > 0 {
        return json!(r.of(&[-1, 0, 1, 2, 3, 20, 100, 1200]));
    }
    if choices.len() > 1 && r.u(4) > 0 {
        let c = r.of(choices);
        return c.parse::<f64>().map_or(json!(c), |n| json!(n));
    }
    match r.u(18) {
        0 => Value::Null,
        1 => json!(true),
        2 => json!(false),
        3 => json!(-1),
        4 => json!(r.of(&[0.0, 0.5, 1.0, 12.0, 90.0, 100.0, 5000.0])),
        5 => json!(r.of(&[1e300, -1e300, 1e-300, 4294967296.0, f64::from(f32::MAX)])),
        6 => json!(u64::MAX),
        7 => json!(i64::MIN),
        8 => json!("#ff8800"),
        9 => json!(r.of(&["", " ", "x", "ä€😀", "a\u{301}\u{200d}\u{0}", "a|b;c=d,e:f%g", "\"<&>'", "\t\n\r", "]]>", "-", "0", "-1", "1e400", "NaN"])),
        10 => json!(r.of(&["2026-01-05", "2026-02-31", "0000-00-00", "9999-12-31", "99999-01-01", "-9999-01-01", "2026-01-05T25:61"])),
        11 => json!(r.of(&["=SUM(ABOVE)", "=1/0", "=((((", "\\frac{1}{", "**fett** _k", "# a\n## b", "a\tb\nc\td", "{seite}"])),
        12 => json!("ü".repeat(r.of(&[40, 400, 4000]))),
        13 => json!((0..r.u(4)).map(|_| r.u(6)).collect::<Vec<_>>()),
        14 => json!([[r.u(100), r.u(100)], [-5, 1e30]]),
        15 if deep < 2 => {
            let mut o = serde_json::Map::new();
            for k in ["name", "text", "x", "y", "color", "index", "value", "tags", "from", "to", "width", "set", "pos"] {
                if r.u(3) == 0 {
                    o.insert(k.into(), value(r, k, &[], s, deep + 1));
                }
            }
            Value::Object(o)
        }
        16 if deep < 2 => Value::Array((0..r.u(4)).map(|_| value(r, "", choices, s, deep + 1)).collect()),
        _ => choices.first().map_or(json!(r.u(20)), |c| json!(c)),
    }
}

fn picture() -> String {
    let img = image::RgbImage::from_fn(12, 8, |x, y| image::Rgb([x as u8 * 20, y as u8 * 30, 90]));
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
    mindfrei_core::media::embed_bytes(&buf.into_inner()).unwrap()
}

fn sample() -> Session {
    let mut s = Session::default();
    let root = s.map.root;
    for i in 0..4 {
        let a = s.map.add_child(root, &format!("Ast {i}"));
        for j in 0..3 {
            let b = s.map.add_child(a, &format!("Punkt {i}.{j}"));
            s.map.nodes[b].set_attr("Start", Some(&format!("2026-0{}-1{j}", i + 1)));
            s.map.nodes[b].set_attr("Ende", Some(&format!("2026-0{}-2{j}", i + 1)));
            s.map.add_child(b, "Blatt");
        }
    }
    let (a, b) = (s.map.nodes[root].children[0], s.map.nodes[root].children[2]);
    s.execute("table.create", json!({"id": a, "rows": 3, "cols": 3})).unwrap();
    s.execute("node.comment", json!({"id": b, "text": "Kommentar"})).unwrap();
    let c = s.map.nodes[root].children[1];
    s.map.nodes[c].image = Some(picture().into());
    s.execute("node.tags", json!({"id": c, "tags": ["wichtig", "neu"]})).unwrap();
    s.execute("arrow.add", json!({"from": a, "to": b, "label": "hängt ab"})).unwrap();
    s
}

/// Nicht im Zufallstest: Befehle, die Dateien oder die Einstellungen dieses Rechners anfassen.
fn touches_disk(id: &str, params: &str) -> bool {
    let store = ["file.", "sheet.", "app.", "macro.", "spell.", "grid.setDefault", "color.", "colors.", "font.install", "logs."];
    store.iter().any(|p| id.starts_with(p)) || ["xport", "mport", "save", "ompress"].iter().any(|w| id.contains(w)) || params.contains("atei")
}

#[test]
fn commands_survive_their_own_parameters() {
    let specs: Vec<_> = command_specs().iter().filter(|c| !touches_disk(c.id, c.params)).map(|c| (c.id, named(c.params))).collect();
    let mut wrong = BTreeMap::<String, String>::new();
    // je Befehl: gelaufen und davon mit einer Änderung
    let mut runs = BTreeMap::<&str, (u32, u32)>::new();
    let from = setting("FUZZ_SEED", 1);
    for seed in from..from + setting("FUZZ_COUNT", 12) {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = sample();
        for step in 0..250 {
            let (id, names) = &specs[r.u(specs.len())];
            let mut p = serde_json::Map::new();
            for (name, choices) in names {
                if r.u(3) > 0 || name == "id" {
                    let v = if name == "id" && r.u(8) > 0 { json!(point(&mut r, id, &s)) } else { value(&mut r, name, choices, &s, 0) };
                    p.insert(name.clone(), v);
                }
            }
            let p = Value::Object(p);
            let short = |p: &Value| p.to_string().chars().take(400).collect::<String>();
            let began = std::time::Instant::now();
            let undo = s.revision();
            let before = s.map.clone();
            let ran = s.execute(id, p.clone());
            let mut note = |what: String| {
                wrong.entry(format!("{id}: {what}")).or_insert_with(|| format!("Startwert {seed}: {}", short(&p)));
            };
            if ran.as_ref().is_err_and(|e| e.contains("interner Fehler")) {
                note("interner Fehler".into());
            }
            if ran.is_err() && s.map != before {
                note("Fehler, aber die Map ist geändert".into());
            }
            if began.elapsed().as_secs_f32() > 3.0 {
                note(format!("langsam, {:.1} s", began.elapsed().as_secs_f32()));
            }
            if let Err(e) = &ran {
                if std::env::var("FUZZ_ERRORS").is_ok() {
                    println!("ABGELEHNT {e:.90}");
                }
            }
            let count = runs.entry(id).or_default();
            count.0 += u32::from(ran.is_ok());
            count.1 += u32::from(s.map != before);
            if s.revision() == undo && s.map == before {
                continue;
            }
            let text = mm::write(&s.map);
            match mm::parse(&text) {
                Err(e) => note(format!("Datei unlesbar: {}", e.0)),
                Ok(back) => {
                    let again = mm::write(&back);
                    if again != text {
                        let at = again.lines().zip(text.lines()).find(|(a, b)| a != b);
                        note(format!("nach dem Speichern anders: {:.300} | {:.300}", at.map_or("", |l| l.1), at.map_or("", |l| l.0)));
                        s = sample();
                    }
                }
            }
            if step % 40 == 39 || s.map.nodes.len() > 400 {
                s = sample();
            }
        }
    }
    for (id, (ran, changed)) in &runs {
        println!("{id}: {ran} gelaufen, {changed} mit Änderung");
    }
    for (what, how) in &wrong {
        println!("FUND {what}\n     {how}");
    }
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}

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
        let name = part.name().to_string();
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
    let mut s = sample();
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
