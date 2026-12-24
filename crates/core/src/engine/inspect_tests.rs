//! Alles, was ein Befehl am Punkt, an Beziehungen oder an der Map setzt, ist auch wieder zu lesen.

use super::*;

fn run(s: &mut Session, id: &str, p: Json) -> Json {
    s.execute_headless(id, p).unwrap_or_else(|e| panic!("{id}: {e}"))
}

#[test]
fn every_setting_of_a_topic_can_be_read_back() {
    let mut s = Session::default();
    run(&mut s, "node.addMain", json!({"text": "A"}));
    run(&mut s, "node.addMain", json!({"text": "B"}));
    run(&mut s, "node.addChild", json!({"path": "0", "text": "a"}));
    // (Befehl, Parameter, Schlüssel in inspect.node, erwarteter Wert)
    let steps = [
        ("node.icon", json!({"icon": "flag"}), "icons", json!(["flag"])),
        ("node.tags", json!({"tags": ["x", "y"]}), "tags", json!(["x", "y"])),
        ("node.shape", json!({"shape": "star"}), "shape", json!("star")),
        ("node.border", json!({"color": "#112233", "width": 3, "dash": "dashed"}), "border", json!({"color": "#112233", "width": 3.0, "dash": "dashed"})),
        ("node.fill", json!({"gradient": "vertical"}), "fill", json!({"gradient": "vertical"})),
        ("node.line", json!({"width": 4, "arrow": true}), "line", json!({"width": 4.0, "arrow": true})),
        ("node.shadow", json!({"shadow": true}), "shadow", json!(true)),
        ("node.shadow", json!({"blur": 4}), "shadowLook", json!({"blur": 4.0})),
        ("node.glow", json!({"size": 6}), "glow", json!({"size": 6.0})),
        ("node.size", json!({"width": 200}), "width", json!(200.0)),
        ("node.lineSpacing", json!({"value": 1.5}), "lineSpacing", json!(1.5)),
        ("node.remind", json!({"at": "2026-01-05 10:00"}), "remind", json!("2026-01-05 10:00")),
        ("node.boundary", json!({"color": "#00ff00"}), "boundary", json!("#00ff00")),
        ("node.summary", json!({"text": "Z"}), "summary", json!("Z")),
        ("node.callout", json!({"text": "C"}), "callout", json!("C")),
        ("node.attribute", json!({"name": "k", "value": "v"}), "attributes", json!({"k": "v"})),
        ("node.task", json!({"start": "2026-01-05", "end": "2026-01-09", "owner": "N", "progress": 30}), "task", json!({"start": "2026-01-05", "end": "2026-01-09", "owner": "N", "progress": "30"})),
        ("node.font", json!({"italic": true, "size": 20, "color": "#ff0000", "align": "center"}), "font", Json::Null),
        ("node.comment", json!({"text": "hallo", "author": "N"}), "comments", Json::Null),
        ("node.lock", json!({"locked": true}), "locked", json!(true)),
    ];
    for (cmd, mut p, key, want) in steps {
        let before = run(&mut s, "inspect.node", json!({"path": "0"}));
        assert!(before.get(key).is_none(), "{key} schon vor {cmd} da");
        p["path"] = json!("0");
        p["ids"] = json!(["0"]);
        run(&mut s, cmd, p);
        let got = run(&mut s, "inspect.node", json!({"path": "0"}))[key].clone();
        assert!(if want.is_null() { !got.is_null() } else { got == want }, "{cmd}: {key} = {got}");
    }
    let v = run(&mut s, "inspect.map", json!({}))["children"][0].clone();
    assert_eq!((v["font"]["size"].as_f64(), &v["font"]["italic"], &v["font"]["color"]), (Some(20.0), &json!(true), &json!("#ff0000")));
    assert_eq!((&v["comments"][0]["author"], &v["comments"][0]["text"]), (&json!("N"), &json!("hallo")));
    // ein unberührter Punkt bleibt kurz
    assert_eq!(run(&mut s, "inspect.node", json!({"path": "1"})).as_object().unwrap().len(), 6);
}

#[test]
fn relations_and_style_can_be_read() {
    let mut s = Session::default();
    for t in ["A", "B", "C"] {
        run(&mut s, "node.addMain", json!({"text": t}));
    }
    run(&mut s, "arrow.add", json!({"from": "0", "to": "1", "label": "eins"}));
    run(&mut s, "arrow.add", json!({"from": "1", "to": "2", "label": "zwei"}));
    run(&mut s, "arrow.style", json!({"index": 1, "shape": "elbow", "width": 3}));
    let all = run(&mut s, "inspect.arrows", json!({}));
    let two = all.as_array().unwrap().iter().find(|a| a["label"] == "zwei").unwrap().clone();
    assert_eq!((&two["shape"], &two["from"]["text"], &two["to"]["path"]), (&json!("elbow"), &json!("B"), &json!("2")));
    assert_eq!(run(&mut s, "inspect.node", json!({"path": "0"}))["arrows"].as_array().unwrap().len(), 1);
    // der gelesene index trifft die richtige Beziehung
    run(&mut s, "arrow.remove", json!({"index": two["index"]}));
    assert_eq!(run(&mut s, "inspect.arrows", json!({}))[0]["label"], "eins");

    run(&mut s, "style.design", json!({"name": "Modern"}));
    run(&mut s, "style.set", json!({"layout": "org", "spacing": 1.4, "watermark": "Entwurf"}));
    let st = run(&mut s, "inspect.style", json!({}));
    assert_eq!((&st["design"], &st["layout"], &st["direction"], &st["watermark"]), (&json!("Modern"), &json!("org"), &json!("down"), &json!("Entwurf")));
}

#[test]
fn listed_templates_and_icons_are_accepted() {
    let mut s = Session::default();
    let t = run(&mut s, "inspect.templates", json!({}));
    let last = t.as_array().unwrap().last().unwrap().clone();
    run(&mut s, "file.new", json!({"template": last["template"]}));
    run(&mut s, "node.addMain", json!({"text": "A"}));
    for g in run(&mut s, "inspect.icons", json!({})).as_array().unwrap() {
        for i in g["icons"].as_array().unwrap() {
            run(&mut s, "node.icon", json!({"path": "0", "icon": i["icon"]}));
        }
    }
}
