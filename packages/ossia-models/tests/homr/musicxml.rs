use super::*;

#[test]
fn initial_clef_shares_attributes_with_divisions() {
    let voice = vec![
        Symbol::new("clef_G2"),
        Symbol::new("rest_4"),
        Symbol::new("clef_F4"),
        Symbol::new("rest_4"),
    ];
    let xml = generate_xml(&[voice], "").unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let measure = doc
        .descendants()
        .find(|n| n.has_tag_name("measure"))
        .unwrap();
    let attrs: Vec<_> = measure
        .children()
        .filter(|n| n.has_tag_name("attributes"))
        .collect();
    assert_eq!(attrs.len(), 2);
    assert!(attrs[0].children().any(|n| n.has_tag_name("divisions")));
    assert!(attrs[0].children().any(|n| n.has_tag_name("clef")));
    assert!(attrs[1].children().any(|n| n.has_tag_name("clef")));
}
