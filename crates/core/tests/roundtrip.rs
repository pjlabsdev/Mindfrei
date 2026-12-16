use mindfrei_core::mm;

#[test]
fn freeplane_roundtrip_keeps_everything() {
    let src = r##"<map version="freeplane 1.9.13"><node TEXT="Root"><node TEXT="A &amp; B" POSITION="left" FOLDED="true" LINK="https://example.org"><edge COLOR="#ff0000"/><node TEXT="Kind" BACKGROUND_COLOR="#fbefb3"><font BOLD="true"/><icon BUILTIN="yes"/><richcontent TYPE="NOTE"><html><body><p>Notiz &#228;</p></body></html></richcontent></node></node><node TEXT="C" POSITION="right"/></node></map>"##;
    let a = mm::parse(src).unwrap();
    let b = mm::parse(&mm::write(&a)).unwrap();
    assert_eq!(a.count(), 4);
    for (x, y) in a.preorder().into_iter().zip(b.preorder()) {
        let (n, m) = (&a.nodes[x], &b.nodes[y]);
        assert_eq!((&n.text, &n.note, &n.link, &n.background, &n.color, n.bold, n.folded, &n.icons),
                   (&m.text, &m.note, &m.link, &m.background, &m.color, m.bold, m.folded, &m.icons));
    }
}
