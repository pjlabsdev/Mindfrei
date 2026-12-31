use super::*;

const BIB: &str = r#"
@string{sv = "Springer"}
@book{mueller2020, author = {M{\"u}ller, Hans-Peter and Eva Maier}, title = "Denken {in} B\"aumen", year = 2020, publisher = sv # " Verlag", address = {Wien}, edition = {2}}
@article{lee, author={Lee, Ann and Kim, Bo and Roy, Cy}, title={Maps}, journal={J. Ideas}, volume=12, number=3, pages={1--20}, year={2019}, doi={https://doi.org/10.1000/x1}}
@online{who, author={{World Health Organization}}, title={Data}, url={https://who.int/data}, date={2021-05-01}, urldate={2026-12-26}}
"#;

fn with_sources() -> Session {
    let mut s = Session::new(Map::new("Arbeit"));
    for t in ["A", "B"] {
        s.execute("node.addChild", json!({"path": "", "text": t})).unwrap();
    }
    let r = s.execute("source.import", json!({"text": BIB})).unwrap();
    assert_eq!((r["added"].as_u64(), r["keys"][0].as_str()), (Some(3), Some("mueller2020")));
    s
}

#[test]
fn bibtex_with_accents_words_and_institutions() {
    let l = parse(BIB).unwrap();
    assert_eq!(l[0].authors, ["Müller, Hans-Peter", "Maier, Eva"]);
    assert_eq!((l[0].title.as_str(), l[0].publisher.as_str(), l[0].year.as_str()), ("Denken in Bäumen", "Springer Verlag", "2020"));
    assert_eq!((l[1].pages.as_str(), l[1].doi.as_str()), ("1–20", "10.1000/x1"));
    assert_eq!((l[2].authors[0].as_str(), l[2].kind.as_str(), l[2].accessed.as_str()), ("World Health Organization", "web", "2026-12-26"));
    for bad in ["", "nichts", "@book{", "@book{x, title = {", "[1, 2]", "{\"items\": []}", "@@@", "TY  - BOOK"] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn addresses_keep_their_own_signs() {
    let of = |f: &str| parse(&format!("@misc{{a, title={{T}}, {f}}}")).unwrap().remove(0);
    for (field, url) in [
        ("url = {https://uni.at/~kim/a--b_c?x=1\\&y=2\\%20z}", "https://uni.at/~kim/a--b_c?x=1&y=2%20z"),
        ("howpublished = {\\url{https://uni.at/\\~{}kim}}", "https://uni.at/~kim"),
        ("url = \"https://uni.at/{\\textasciitilde}kim\"", "https://uni.at/~kim"),
    ] {
        assert_eq!(of(field).url, url);
    }
    assert_eq!(of("doi = {DOI: 10.1007/978-3-540\\_1--2}").doi, "10.1007/978-3-540_1--2");
    assert_eq!(of("doi = {https://dx.doi.org/10.1/x}").doi, "10.1/x");
}

#[test]
fn ris_and_csl_json_give_the_same_source() {
    let ris = parse("TY  - JOUR\nAU  - Lee, Ann\nTI  - Maps\nT2  - J. Ideas\nPY  - 2019/03/01\nVL  - 12\nIS  - 3\nSP  - 1\nEP  - 20\nDO  - 10.1000/x1\nER  - \n").unwrap();
    let csl = parse(r#"[{"id": "x", "type": "article-journal", "title": "Maps", "author": [{"family": "Lee", "given": "Ann"}], "container-title": "J. Ideas", "issued": {"date-parts": [[2019, 3]]}, "volume": 12, "issue": "3", "page": "1-20", "DOI": "10.1000/x1"}]"#).unwrap();
    let plain = |s: &Source| Source { key: String::new(), ..s.clone() };
    assert_eq!(plain(&ris[0]), plain(&csl[0]));
}

#[test]
fn citations_and_entries_in_every_style() {
    let mut s = with_sources();
    s.execute("node.cite", json!({"path": "0", "key": "mueller2020", "at": "S. 12"})).unwrap();
    s.execute("node.cite", json!({"path": "1", "keys": ["lee", "mueller2020"]})).unwrap();
    let see = |s: &mut Session, style: &str| {
        s.execute("source.style", json!({"style": style})).unwrap();
        let l = labels(&s.map);
        (l[0].1.clone(), l[1].1.clone(), bibliography(&s.map, false).into_iter().map(|e| e.1).collect::<Vec<_>>())
    };
    let (a, b, list) = see(&mut s, "apa");
    assert_eq!((a.as_str(), b.as_str()), ("(Müller & Maier, 2020, S. 12)", "(Lee et al., 2019; Müller & Maier, 2020)"));
    assert_eq!(list, ["Lee, A., Kim, B., & Roy, C. (2019). Maps. J. Ideas, 12(3), 1–20. https://doi.org/10.1000/x1", "Müller, H.-P., & Maier, E. (2020). Denken in Bäumen (2. Aufl.). Springer Verlag."]);
    let (a, _, list) = see(&mut s, "ieee");
    assert_eq!((a.as_str(), list[0].as_str()), ("[1, S. 12]", "[1] H.-P. Müller und E. Maier, Denken in Bäumen, Wien: Springer Verlag, 2020."));
    let (a, _, list) = see(&mut s, "mla");
    assert_eq!((a.as_str(), list[1].as_str()), ("(Müller und Maier 12)", "Müller, Hans-Peter, und Eva Maier. Denken in Bäumen. Springer Verlag, 2020."));
    let (a, _, list) = see(&mut s, "chicago");
    assert_eq!((a.as_str(), list[0].as_str()), ("(Müller und Maier 2020, 12)", "Lee, Ann, Bo Kim und Cy Roy. 2019. „Maps.“ J. Ideas 12 (3): 1–20. https://doi.org/10.1000/x1."));
    let (a, _, _) = see(&mut s, "harvard");
    assert_eq!(a, "(Müller und Maier 2020, S. 12)");
}

#[test]
fn the_list_keeps_itself_up_to_date() {
    let mut s = with_sources();
    assert!(s.execute("node.cite", json!({"path": "0", "key": "fehlt"})).is_err());
    s.execute("node.cite", json!({"path": "0", "key": "lee"})).unwrap();
    let id = s.execute("source.bibliography", json!({})).unwrap()["id"].as_u64().unwrap() as usize;
    assert_eq!(s.map.nodes[id].children.len(), 1);
    s.execute("node.cite", json!({"path": "1", "key": "who"})).unwrap();
    assert_eq!(s.map.nodes[id].children.len(), 2);
    s.execute("source.remove", json!({"key": "lee"})).unwrap();
    assert_eq!(s.map.nodes[id].children.len(), 1);
    assert!(cites(&s.map, s.resolve_path("0").unwrap()).is_empty());
    let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
    assert_eq!(Library::of(&back), Library::of(&s.map));
    // dieselbe Quelle ein zweites Mal
    let r = s.execute("source.add", json!({"title": "Data", "authors": ["World Health Organization"], "year": "2021"})).unwrap();
    assert_eq!((r["key"].as_str(), r["added"].as_bool()), (Some("who"), Some(false)));
}

#[test]
fn two_works_of_one_year_get_letters() {
    let mut s = Session::new(Map::new("M"));
    for t in ["Zweites", "Erstes"] {
        let k = s.execute("source.add", json!({"title": t, "authors": "Roy, Cy", "year": "2020"})).unwrap()["key"].clone();
        s.execute("node.cite", json!({"path": "", "key": k})).unwrap();
    }
    assert_eq!(labels(&s.map)[0].1, "(Roy, 2020b; Roy, 2020a)");
    let doc = spelled_out(&s.map).unwrap();
    assert_eq!(doc.nodes[doc.root].text, "M (Roy, 2020b; Roy, 2020a)");
}

/// Ein nachgestelltes Zotero: liefert eine Antwort in Stücken bzw. lehnt ab.
#[test]
fn zotero_answers_or_says_what_is_missing() {
    use std::io::{BufRead, BufReader, Write};
    let serve = |answer: &'static str| {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let t = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut lines = BufReader::new(c.try_clone().unwrap()).lines().map_while(std::io::Result::ok);
            let first = lines.next().unwrap();
            while lines.next().is_some_and(|l| !l.is_empty()) {}
            c.write_all(answer.as_bytes()).unwrap();
            first
        });
        (port, t)
    };
    let (port, t) = serve("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n10\r\n{\"items\":[{\"id\":\r\n1c\r\n\"http://z/1\",\"title\":\"Maps\"}\r\n2\r\n]}\r\n0\r\n\r\n");
    let l = zotero::ask(port, "Bäume & Co", 5).unwrap();
    assert_eq!((l.len(), l[0].title.as_str(), l[0].key.as_str()), (1, "Maps", ""));
    assert!(t.join().unwrap().contains("q=B%C3%A4ume%20%26%20Co"));
    let (port, t) = serve("HTTP/1.0 403 Forbidden\r\n\r\nLocal API is not enabled");
    assert!(zotero::ask(port, "", 5).unwrap_err().contains("Einstellungen"));
    t.join().unwrap();
    let (port, t) = serve("HTTP/1.0 200 OK\r\n\r\n{\"items\": []}");
    assert_eq!(zotero::ask(port, "", 5), Ok(vec![]));
    t.join().unwrap();
}

/// Bricht die Verbindung nach der Antwort ab, statt sich zu schließen, ist die Antwort trotzdem da.
#[test]
fn an_answer_counts_even_if_the_connection_breaks_off() {
    struct Breaks(&'static [u8]);
    impl std::io::Read for Breaks {
        fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
            match self.0.read(to)? {
                0 => Err(std::io::ErrorKind::ConnectionReset.into()),
                n => Ok(n),
            }
        }
    }
    assert_eq!(zotero::received(Breaks(b"HTTP/1.0 200 OK")), b"HTTP/1.0 200 OK");
}
