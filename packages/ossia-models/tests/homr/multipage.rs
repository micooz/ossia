use super::*;

fn page(name: &str, note: &str) -> String {
    format!("<score-partwise><part-list><score-part id=\"P1\"><part-name>{name}</part-name></score-part></part-list><part id=\"P1\"><measure number=\"1\"><note><pitch><step>{note}</step></pitch></note></measure></part></score-partwise>")
}

#[test]
fn merges_and_renumbers_measures_in_order() {
    let merged = merge(&[page("Piano", "C"), page("Piano", "D")]).unwrap();
    let document = Document::parse(&merged).unwrap();
    let measures: Vec<_> = document
        .descendants()
        .filter(|node| node.has_tag_name("measure"))
        .collect();
    assert_eq!(
        measures
            .iter()
            .map(|node| node.attribute("number").unwrap())
            .collect::<Vec<_>>(),
        ["1", "2"]
    );
    assert_eq!(
        measures
            .iter()
            .map(|node| node
                .descendants()
                .find(|n| n.has_tag_name("step"))
                .unwrap()
                .text()
                .unwrap())
            .collect::<Vec<_>>(),
        ["C", "D"]
    );
}

#[test]
fn rejects_different_part_layouts() {
    assert!(merge(&[page("Piano", "C"), page("Violin", "D")]).is_err());
}
