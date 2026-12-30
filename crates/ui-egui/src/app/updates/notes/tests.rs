use super::inline::{spans, Span};
use super::*;

fn text(s: &str) -> Span {
    Span { text: s.into(), ..Default::default() }
}

fn link(s: &str, url: &str) -> Span {
    Span { link: Some(url.into()), ..text(s) }
}

fn dot(level: usize, s: &str) -> Block {
    Block::Item(Item { level, mark: Mark::Dot, text: s.into() })
}

#[test]
fn headings_lists_and_paragraphs() {
    let src = "Intro\r\nzweite Zeile\r\n\r\n## Good to know\r\n- eins\r\n  weiter\r\n  - innen\r\n- zwei\r\n\r\nEnde\r\n";
    let want = vec![
        Block::Para("Intro\nzweite Zeile".into()),
        Block::Heading(2, "Good to know".into()),
        dot(0, "eins\nweiter"),
        dot(1, "innen"),
        dot(0, "zwei"),
        Block::Para("Ende".into()),
    ];
    assert_eq!(parse(src), want);
}

#[test]
fn other_blocks() {
    let src = "<!-- Release notes\ngenerated -->\n1. a\n   - b\n2) c\n- [x] d\n- [ ] e\n\n> f\n> g\n\n---\n```rust\n## x\n- y\n```\n#kein Titel\n### T ###";
    let item = |mark, text: &str| Block::Item(Item { level: 0, mark, text: text.into() });
    let want = vec![
        item(Mark::Number(1), "a"),
        dot(1, "b"),
        item(Mark::Number(2), "c"),
        item(Mark::Task(true), "d"),
        item(Mark::Task(false), "e"),
        Block::Quote("f\ng".into()),
        Block::Rule,
        Block::Code("## x\n- y".into()),
        Block::Para("#kein Titel".into()),
        Block::Heading(3, "T".into()),
    ];
    assert_eq!(parse(src), want);
}

#[test]
fn marks_become_styles() {
    let bold = |s: &str| Span { bold: true, ..text(s) };
    assert_eq!(spans("**Font** dialog"), [bold("Font"), text(" dialog")]);
    assert_eq!(spans("a *b* _c_ ~~d~~"), [
        text("a "),
        Span { italic: true, ..text("b") },
        text(" "),
        Span { italic: true, ..text("c") },
        text(" "),
        Span { strike: true, ..text("d") },
    ]);
    assert_eq!(spans("`**x**`"), [Span { code: true, ..text("**x**") }]);
    assert_eq!(spans("***x***"), [Span { italic: true, ..bold("x") }]);
    // keine Auszeichnung: Rechnung, Namen mit Unterstrich, offenes Ende, maskiert
    for s in ["2 * 3 * 4", "read_log_file", "**offen", "a & b < c", "🎉 ü"] {
        assert_eq!(spans(s), [text(s)], "{s}");
    }
    assert_eq!(spans(r"\*x\*"), [text("*x*")]);
    assert_eq!(spans("a<br>b &amp; <sub>c</sub>"), [text("a\nb & c")]);
}

#[test]
fn links_look_like_on_github() {
    let pull = |n: &str| format!("https://github.com/pjlabsdev/Mindfrei/pull/{n}");
    assert_eq!(spans("fix (#252, #254)"), [text("fix ("), link("#252", &pull("252")), text(", "), link("#254", &pull("254")), text(")")]);
    assert_eq!(spans(&format!("by @pjlabsdev in {}.", pull("7"))), [text("by "), link("@pjlabsdev", "https://github.com/pjlabsdev"), text(" in "), link("#7", &pull("7")), text(".")]);
    let compare = "https://github.com/pjlabsdev/Mindfrei/compare/v0.7.1...v0.8.0";
    assert_eq!(spans(&format!("**Full Changelog**: {compare}")), [Span { bold: true, ..text("Full Changelog") }, text(": "), link("v0.7.1...v0.8.0", compare)]);
    assert_eq!(spans("[Seite](https://pjlabs.dev) <https://a.de>"), [link("Seite", "https://pjlabs.dev"), text(" "), link("https://a.de", "https://a.de")]);
    // was nicht ins Netz führt, bleibt Text
    assert_eq!(spans("[x](file:///etc/passwd)"), [text("x")]);
    assert_eq!(spans("#ff0000 a@b.de"), [text("#ff0000 a@b.de")]);
}

#[test]
fn brackets_stay_with_their_link() {
    let groups = |s: &str| -> Vec<Vec<String>> { view::groups(spans(s)).iter().map(|g| g.iter().map(|s| s.text.clone()).collect()).collect() };
    assert_eq!(groups("ein ganzer Satz"), [["ein ganzer Satz"]]);
    assert_eq!(groups("a b (#1, #2) c d"), [vec!["a b "], vec!["(", "#1", ","], vec![" "], vec!["#2", ")"], vec![" c d"]]);
    assert_eq!(groups("**Font** dialog"), [["Font"], [" dialog"]]);
    assert_eq!(groups("**Full Changelog**: x"), [vec!["Full "], vec!["Changelog", ":"], vec![" x"]]);
}

#[test]
fn odd_text_does_no_harm() {
    let parts = ["**", "*", "_", "`", "[", "](", ")", "<", ">", "#1", "@", "ä", "\\", "&amp;", "\n", "- ", "https://", "!", "~~", "🎉", " "];
    let mut n = 1u32;
    for _ in 0..3000 {
        let s: String = (0..12)
            .map(|_| {
                n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                parts[(n >> 16) as usize % parts.len()]
            })
            .collect();
        parse(&s);
        spans(&s);
    }
    spans(&"[".repeat(3000));
    spans(&"**a".repeat(3000));
}
