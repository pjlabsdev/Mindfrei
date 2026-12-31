//! Was am Punkt steht, steht in jedem Dokument: jede Angabe an jeder Stelle der Map gegen jedes Format.

use mindfrei_core::engine::Session;
use serde_json::json;
use std::io::Read;

const PLACES: [&str; 6] = ["Mitte", "Ast", "Unter", "Tief", "Frei", "Seite"];

fn fill(s: &mut Session, id: usize, w: &str, n: usize) {
    let mut run = |c: &str, mut p: serde_json::Value| {
        p["id"] = json!(id);
        s.execute(c, p).unwrap_or_else(|e| panic!("{c}: {e}"));
    };
    run("node.set", json!({"newText": format!("Qtext{w}"), "note": format!("Qnote{w}")}));
    run("node.comment", json!({"text": format!("Qkomm{w}"), "author": format!("Qautor{w}")}));
    run("node.task", json!({"start": "2026-03-02", "end": "2026-03-06", "owner": format!("Qwer{w}"), "progress": 40}));
    run("node.tags", json!({"tags": [format!("Qtag{w}")]}));
    run("node.callout", json!({"text": format!("Qcall{w}")}));
    run("node.attribute", json!({"name": format!("Qname{w}"), "value": format!("Qwert{w}")}));
    run("node.set", json!({"link": format!("https://qlink{}.example/", w.to_lowercase())}));
    let f = s.map.add_child(id, "f");
    s.execute("node.formula", json!({"id": f, "tex": format!("x^{{741{n}}}")})).unwrap();
}

fn content(b: &[u8]) -> String {
    let mut out = String::new();
    if b.starts_with(b"PK") {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
        for i in 0..z.len() {
            let mut f = z.by_index(i).unwrap();
            let mut v = Vec::new();
            f.read_to_end(&mut v).unwrap();
            out.push_str(&String::from_utf8_lossy(&v));
        }
    } else {
        out = String::from_utf8_lossy(b).into_owned();
    }
    let mut plain = String::new();
    let mut tag = false;
    for c in out.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => plain.push(c),
            _ => {}
        }
    }
    out + &plain
}

#[test]
fn every_detail_reaches_every_document() {
    let mut s = Session::default();
    let root = s.map.root;
    let ast = s.map.add_child(root, "a");
    let unter = s.map.add_child(ast, "b");
    let mut tief = unter;
    for _ in 0..5 {
        tief = s.map.add_child(tief, "t");
    }
    let frei = s.execute("node.addFloating", json!({"text": "f", "x": 300, "y": 200})).unwrap()["id"].as_u64().unwrap() as usize;
    for (n, (id, w)) in [root, ast, unter, tief, frei].into_iter().zip(PLACES).enumerate() {
        fill(&mut s, id, w, n);
    }
    for (id, w) in [(ast, "Ast"), (unter, "Unter")] {
        s.execute("node.summary", json!({"id": id, "text": format!("Qsumme{w}")})).unwrap();
    }
    let tab = s.map.add_child(unter, "tab");
    s.execute("node.table", json!({"id": tab, "cells": [["QzelleA", "QzelleB"], ["QzelleC", "4"]]})).unwrap();
    s.execute("arrow.add", json!({"from": ast, "to": tief, "label": "Qlinie"})).unwrap();
    s.execute("page.add", json!({"title": "Qtitel"})).unwrap();
    let r2 = s.map.root;
    fill(&mut s, r2, "Seite", 5);
    let dir = std::env::temp_dir().join(format!("mf-matrix-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut wanted: Vec<String> = Vec::new();
    for (n, w) in PLACES.iter().enumerate() {
        wanted.extend(["text", "note", "komm", "autor", "wer", "tag", "call", "name", "wert"].map(|f| format!("Q{f}{w}")));
        wanted.push(format!("qlink{}", w.to_lowercase()));
        wanted.push(format!("741{n}"));
    }
    wanted.extend(["QsummeAst", "QsummeUnter", "QzelleA", "QzelleC", "Qlinie", "Qtitel"].map(String::from));
    let mut lost = Vec::new();
    // ohne txt, csv und ics: Die nehmen mit Absicht nur den Text bzw. die Termine
    for f in ["md", "opml", "html", "docx", "xlsx", "pptx", "xmind", "mmap", "json", "km", "enex"] {
        let p = dir.join(format!("a.{f}"));
        let single = matches!(f, "mmap" | "km");
        s.execute("file.export", json!({"path": p, "pages": if single { json!([1]) } else { json!("all") }})).unwrap_or_else(|e| panic!("{f}: {e}"));
        let all = content(&std::fs::read(&p).unwrap());
        // KityMinder und OPML kennen keine Beziehungen, beide sind reine Bäume.
        // Der Name einer Seite steht nur in Formaten mit eigenen Blättern, sonst das zentrale Thema.
        let sheets = matches!(f, "xlsx" | "xmind" | "json");
        let known = |w: &str| w == "Qtitel" && !sheets || w == "Qlinie" && matches!(f, "km" | "opml") || single && (w == "7415" || w.to_lowercase().ends_with("seite"));
        lost.extend(wanted.iter().filter(|w| !all.contains(w.as_str()) && !known(w)).map(|w| format!("{f}: {w}")));
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(lost.is_empty(), "{lost:#?}");
}
