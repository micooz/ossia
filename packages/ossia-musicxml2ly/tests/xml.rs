use super::*;

#[test]
fn skips_prolog_and_normalizes_line_endings_before_parsing() {
    let root = Xml::parse(concat!(
        "\u{feff}<?xml version='1.0'?>\r\n",
        "<!DOCTYPE score-partwise [<!ELEMENT score-partwise ANY>]>",
        "<!-- exported score --><score-partwise>",
        "<words>dolce\r\ne\rcantabile</words></score-partwise>",
    ))
    .unwrap();
    assert_eq!(root.tag, "score-partwise");
    assert_eq!(root.child_text("words"), "dolce\ne\ncantabile");
}

#[test]
fn decodes_references_once_and_keeps_cdata_and_child_tails_separate() {
    let words = Xml::parse(
        r#"<words font-family="A &amp; B">&#9837;&#x266F; &amp;lt;<![CDATA[<p>&amp;]]><b/> tail</words>"#,
    )
    .unwrap();
    assert_eq!(words.get("font-family"), Some("A & B"));
    assert_eq!(words.text(), Some("♭♯ &lt;<p>&amp;"));
    assert_eq!(words.find("b").unwrap().tail.as_deref(), Some(" tail"));
}

#[test]
fn malformed_attribute_reports_character_column_after_unicode_text() {
    let error = Xml::parse("<score>\r\n乐谱<part id=P1/></score>").unwrap_err();
    let Error::Xml(error) = error else {
        panic!("expected XML error")
    };
    assert_eq!(error.kind, FormatErrorKind::Malformed);
    assert_eq!(
        error.position.as_ref(),
        Some(&Position::line(2).with_column(12))
    );
}

#[test]
fn permits_the_last_nesting_level_but_rejects_its_child() {
    // Start at the boundary to avoid depending on the test thread's stack size.
    let mut reader = Reader {
        text: "<note/>",
        at: 0,
    };
    assert_eq!(reader.element(MAX_DEPTH).unwrap().tag, "note");
    let mut reader = Reader {
        text: "<note><rest/></note>",
        at: 0,
    };
    let error = reader.element(MAX_DEPTH).unwrap_err();
    let Error::Xml(error) = error else {
        panic!("expected XML error")
    };
    assert_eq!(error.kind, FormatErrorKind::TooLarge);
    assert_eq!(
        error.position.as_ref(),
        Some(&Position::line(1).with_column(7))
    );
}

#[test]
fn inline_comments_preserve_text_on_both_sides_and_the_child_tail() {
    let root =
        Xml::parse("<words>con<!-- ignore <b/> --> moto<b/>al<!-- note --> fine</words>").unwrap();
    assert_eq!(root.text(), Some("con moto"));
    assert_eq!(root.children.len(), 1);
    assert_eq!(root.children[0].tail.as_deref(), Some("al fine"));
    assert!(Xml::parse("<words><!-- unfinished</words>").is_err());
}
