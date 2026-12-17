use roxmltree::Node;
use std::process::Command;

pub(super) fn named<'a, 'input>(
    node: Node<'a, 'input>,
    name: &'static str,
) -> Vec<Node<'a, 'input>> {
    node.children()
        .filter(|child| child.has_tag_name(name))
        .collect()
}

pub(super) fn value<'a>(node: Node<'a, '_>, name: &str) -> &'a str {
    node.children()
        .find(|child| child.has_tag_name(name))
        .and_then(|child| child.text())
        .unwrap()
}

pub(super) fn validate_schema(xml: &[u8], base: &std::path::Path, label: &str) {
    let Some(schema) = std::env::var_os("OSSIA_TEST_MUSICXML_XSD") else {
        return;
    };
    let path = base.join(format!("{label}.musicxml"));
    std::fs::write(&path, xml).unwrap();
    let output = Command::new("xmllint")
        .args(["--nonet", "--noout", "--schema"])
        .arg(schema)
        .arg(path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{label}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

pub(super) fn validate_measure_timing(root: Node<'_, '_>, label: &str) {
    for part in named(root, "part") {
        let mut divisions = 0;
        let mut meter = (0, 0);
        let measures = named(part, "measure");
        for (index, &measure) in measures.iter().enumerate() {
            let number = measure.attribute("number").unwrap();
            let mut cursor = 0;
            let mut furthest = 0;
            for item in measure.children().filter(Node::is_element) {
                let duration = || {
                    let duration = value(item, "duration").parse::<i64>().unwrap();
                    assert!(duration > 0, "{label}, measure {number}");
                    duration
                };
                match item.tag_name().name() {
                    "attributes" => {
                        if let Some(node) = named(item, "divisions").first() {
                            divisions = node.text().unwrap().parse::<i64>().unwrap();
                        }
                        if let Some(time) = named(item, "time").first() {
                            let beats = named(*time, "beats");
                            let units = named(*time, "beat-type");
                            assert_eq!(beats.len(), units.len());
                            meter = (0, 1);
                            for (group, unit) in beats.into_iter().zip(units) {
                                let count = group
                                    .text()
                                    .unwrap()
                                    .split('+')
                                    .map(|v| v.parse::<i64>().unwrap())
                                    .sum::<i64>();
                                let unit = unit.text().unwrap().parse::<i64>().unwrap();
                                meter = (meter.0 * unit + count * meter.1, meter.1 * unit);
                            }
                        }
                    }
                    "backup" => cursor -= duration(),
                    "forward" => cursor += duration(),
                    "note" if !named(item, "grace").is_empty() => {
                        assert!(
                            named(item, "duration").is_empty(),
                            "{label}, measure {number}"
                        );
                    }
                    "note" if named(item, "chord").is_empty() => cursor += duration(),
                    _ => {}
                }
                assert!(cursor >= 0, "{label}, measure {number}");
                furthest = furthest.max(cursor);
            }
            assert!(
                divisions > 0 && meter.0 > 0 && meter.1 > 0,
                "{label}, measure {number}"
            );
            let full = 4 * divisions * meter.0 / meter.1;
            assert_eq!(cursor, furthest, "{label}, measure {number}");
            let begins_split_measure = measures
                .get(index + 1)
                .and_then(|next| next.attribute("number"))
                .and_then(|next| next.split_once('.'))
                .is_some_and(|(base, _)| base == number);
            if measure.attribute("implicit") == Some("yes") || begins_split_measure {
                assert!((1..=full).contains(&furthest), "{label}, measure {number}");
            } else {
                assert_eq!(furthest, full, "{label}, measure {number}");
            }
        }
    }
}
