use super::*;

fn session() -> (Session, NodeId) {
    let mut s = Session::default();
    let root = s.map.root;
    for (text, reply) in [("eins", None), ("zwei", None), ("Antwort auf eins", Some(0))] {
        let mut p = json!({"id": root, "text": text, "author": "Kim", "date": "2026-01-02 09:30"});
        if let Some(r) = reply {
            p["replyTo"] = json!(r);
        }
        s.execute("node.comment", p).unwrap();
    }
    (s, root)
}

fn texts(s: &Session, id: NodeId) -> Vec<Vec<String>> {
    s.map.threads(id).into_iter().map(|t| t.entries.into_iter().map(|c| c.text).collect()).collect()
}

#[test]
fn replies_belong_to_their_thread_and_survive_the_file() {
    let (mut s, root) = session();
    assert_eq!(texts(&s, root), [vec!["eins", "Antwort auf eins"], vec!["zwei"]]);
    // auch die Antwort auf eine Antwort steht am Ende desselben Threads
    s.execute("node.comment", json!({"id": root, "text": "mehrere\nZeilen: ja", "replyTo": 1})).unwrap();
    s.execute("node.commentResolve", json!({"id": root, "index": 1})).unwrap();
    let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
    assert_eq!(back.threads(back.root), s.map.threads(root));
    let t = &back.threads(back.root)[0];
    assert!(t.resolved() && t.entries[2].reply && t.entries[2].text == "mehrere\nZeilen: ja");
    // das heutige Datum steht so da, wie es die Oberfläche umrechnen kann
    // ohne Angabe: jetzt, mit Uhrzeit
    let (day, time) = t.entries[2].date.split_once(' ').expect("Datum und Uhrzeit");
    assert!(crate::model::normalize_date(day).as_deref() == Some(day) && time.len() == 5, "{}", t.entries[2].date);
}

#[test]
fn old_comments_and_odd_names_stay_readable() {
    let c = Comment::parse("Ben (03.01.2026): Hallo: du");
    assert_eq!((c.author.as_str(), c.date.as_str(), c.text.as_str(), c.reply, c.resolved), ("Ben", "03.01.2026", "Hallo: du", false, false));
    assert_eq!(Comment::parse("ohne Namen").text, "ohne Namen");
    for (author, read) in [("Kim (Büro)", "Kim (Büro)"), ("↳ Kim", "Kim"), ("Team: Kim", "Team:Kim"), ("Kim:", "Kim"), ("Kim\nLee", "Kim Lee")] {
        let c = Comment { author: author.into(), date: "2026-01-02 (früh)".into(), text: "T (x): y".into(), ..Default::default() };
        let b = Comment::parse(&c.encode());
        assert_eq!((b.author.as_str(), b.date.as_str(), b.text.as_str(), b.reply), (read, "2026-01-02 früh", "T (x): y", false));
    }
}

#[test]
fn a_thread_goes_with_its_replies() {
    let (mut s, root) = session();
    s.execute("node.commentRemove", json!({"id": root, "index": 1})).unwrap();
    assert_eq!(texts(&s, root), [["eins"], ["zwei"]]);
    s.execute("edit.undo", json!({})).unwrap();
    s.execute("node.commentRemove", json!({"id": root, "index": 0})).unwrap();
    assert_eq!(texts(&s, root), [["zwei"]]);
    assert!(s.execute("node.commentRemove", json!({"id": root, "index": 1})).is_err());
}

#[test]
fn a_resolved_thread_is_closed_until_reopened() {
    let (mut s, root) = session();
    s.execute("node.commentSet", json!({"id": root, "index": 1, "text": "neu"})).unwrap();
    assert_eq!(s.map.nodes[root].comments()[1].text, "neu");
    assert_eq!(s.map.nodes[root].comments()[1].date, "2026-01-02 09:30");
    s.execute("node.commentResolve", json!({"id": root, "index": 1})).unwrap();
    assert!(s.map.threads(root)[0].resolved(), "gilt dem Thread, nicht der Antwort");
    s.execute("node.commentResolve", json!({"id": root, "index": 0})).unwrap();
    assert!(s.why_unchanged().unwrap().contains("schon"));
    assert!(s.execute("node.comment", json!({"id": root, "text": "x", "replyTo": 0})).unwrap_err().contains("aufgelöst"));
    assert!(s.execute("node.commentSet", json!({"id": root, "index": 0, "text": "x"})).is_err());
    let list = |s: &mut Session, r: bool| s.execute("inspect.comments", json!({"resolved": r})).unwrap().as_array().unwrap().len();
    assert_eq!((list(&mut s, true), list(&mut s, false)), (2, 1));
    s.execute("node.commentResolve", json!({"id": root, "index": 0, "resolved": false})).unwrap();
    s.execute("node.commentSet", json!({"id": root, "index": 0, "text": "x"})).unwrap();
}

#[test]
fn only_resolved_threads_are_cleared_on_request() {
    let (mut s, root) = session();
    assert_eq!(s.execute("comment.clear", json!({"resolved": true})).unwrap()["removed"], 0);
    s.execute("node.commentResolve", json!({"id": root, "index": 0})).unwrap();
    assert_eq!(s.execute("comment.clear", json!({"resolved": true})).unwrap()["removed"], 2);
    assert_eq!(texts(&s, root), [["zwei"]]);
}
