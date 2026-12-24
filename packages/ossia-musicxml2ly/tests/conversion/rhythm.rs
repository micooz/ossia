use super::*;

#[test]
fn nested_triplets_factor_the_combined_ratio_and_close_both_levels() {
    let mut xml = String::from("<measure><attributes><divisions>9</divisions></attributes>");
    for (actual, normal, marks) in [
        (3, 2, r#"<tuplet type="start" number="1"/>"#),
        (3, 2, ""),
        (
            9,
            4,
            r#"<tuplet type="start" number="2"><tuplet-actual><tuplet-number>3</tuplet-number></tuplet-actual></tuplet>"#,
        ),
        (9, 4, ""),
        (
            9,
            4,
            r#"<tuplet type="stop" number="2"/><tuplet type="stop" number="1"/>"#,
        ),
    ] {
        let (length, kind) = if actual == 3 {
            (6, "quarter")
        } else {
            (2, "eighth")
        };
        xml.push_str(&format!("<note><rest/><duration>{length}</duration><type>{kind}</type>
            <time-modification><actual-notes>{actual}</actual-notes><normal-notes>{normal}</normal-notes></time-modification>
            <notations>{marks}</notations></note>"));
    }
    xml.push_str("<note><rest/><duration>9</duration><type>quarter</type></note></measure>");
    let text = convert_part(&xml);
    assert!(
        text.contains(r"\tuplet 3/2 { r 4 r 4 \tuplet 3/2 { r 8 r 8 r 8 } } r 4"),
        "{text}"
    );
}

#[test]
fn cross_staff_tuplet_keeps_one_voice_and_returns_to_its_home_staff() {
    let xml = include_str!("../fixtures/cross-staff-tuplet.musicxml");
    let text = convert(xml, Options::default()).unwrap();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let (_, triplet) = text.split_once(r"\tuplet 3/2 {").unwrap();
    assert!(triplet.contains(r"\change Staff = PxtStaffx"), "{text}");
    assert!(triplet.contains(r"\change Staff = PxtStaffy"), "{text}");
    assert_eq!(text.matches(r"\tuplet").count(), 1);
    assert!(!text.contains("isolated beam"));
}

#[test]
fn whole_rest_glyphs_do_not_lengthen_short_bars_in_other_voices() {
    let text = convert_part(
        r#"<measure number="1"><attributes><divisions>1</divisions>
        <time><beats>2</beats><beat-type>4</beat-type></time></attributes>
        <note><rest/><duration>1</duration><voice>1</voice><type>quarter</type></note>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice></note>
        <backup><duration>2</duration></backup>
        <note><rest measure="yes"/><duration>2</duration><voice>2</voice><type>whole</type></note>
        <backup><duration>2</duration></backup>
        <note><rest/><duration>2</duration><voice>3</voice><type>whole</type></note>
        </measure>"#,
    );
    assert_eq!(text.matches("r 2 ").count(), 2, "{text}");
    assert_eq!(text.matches("r 4 ").count(), 1, "{text}");
    assert!(!text.contains("r 1 "), "{text}");
}

#[test]
fn marked_pickup_rest_uses_its_actual_duration() {
    let text = convert_part(
        r#"<measure implicit="yes" number="0"><attributes><divisions>1</divisions>
        <time><beats>3</beats><beat-type>4</beat-type></time></attributes>
        <note><rest measure="yes"/><duration>1</duration><type>whole</type></note>
        </measure>"#,
    );
    assert!(text.contains("r 4 "), "{text}");
}

#[test]
fn incoming_cross_staff_notes_protect_only_their_destination_measure() {
    let upper = r#"<backup><duration>3</duration></backup>
        <note><pitch><step>C</step><octave>5</octave></pitch><duration>3</duration><voice>1</voice><type>quarter</type><staff>1</staff>
        <notations><articulations><staccato/></articulations></notations></note>
        <backup><duration>3</duration></backup>
        <note print-object="no"><rest/><duration>3</duration><voice>2</voice><type>quarter</type><staff>1</staff></note>"#;
    let xml = include_str!("../fixtures/cross-staff-tuplet.musicxml");
    let (first, _) = xml.split_once("</measure>").unwrap();
    let xml = format!(
        r#"{first}{upper}</measure>
        <measure number="2">
        <note><pitch><step>C</step><octave>3</octave></pitch><duration>3</duration><voice>5</voice><type>quarter</type><staff>2</staff></note>
        {upper}</measure></part></score-partwise>"#
    );
    let text = convert(&xml, Options::default()).unwrap();
    assert!(text.contains(r"\change Staff"), "{text}");
    let marks: Vec<_> = text
        .lines()
        .filter(|line| line.contains(r"\staccato"))
        .map(|line| line.contains("calc-direction"))
        .collect();
    assert_eq!(marks, [false, true], "{text}");
}
