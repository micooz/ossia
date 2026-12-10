//! Assemble page-level MusicXML while retaining each part's measure order.
use anyhow::{bail, Context, Result};
use roxmltree::{Document, Node};

fn parts<'a, 'input>(document: &'a Document<'input>) -> Vec<Node<'a, 'input>> {
    document
        .root_element()
        .children()
        .filter(|node| node.has_tag_name("part"))
        .collect()
}

fn part_names(document: &Document<'_>) -> Vec<String> {
    document
        .root_element()
        .children()
        .find(|node| node.has_tag_name("part-list"))
        .map(|list| {
            list.children()
                .filter(|node| node.has_tag_name("score-part"))
                .map(|part| {
                    part.children()
                        .find(|node| node.has_tag_name("part-name"))
                        .and_then(|node| node.text())
                        .unwrap_or("")
                        .to_owned()
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Merge consecutive page scores without silently dropping unmatched parts.
pub(super) fn merge(pages: &[String]) -> Result<String> {
    if pages.is_empty() {
        bail!("homr produced no pages");
    }
    if pages.len() == 1 {
        return Ok(pages[0].clone());
    }
    let parsed = pages
        .iter()
        .map(|page| Document::parse(page).context("invalid homr MusicXML"))
        .collect::<Result<Vec<_>>>()?;
    let first_parts = parts(&parsed[0]);
    let names = part_names(&parsed[0]);
    if first_parts.is_empty() || first_parts.len() != names.len() {
        bail!("homr page has an invalid part list");
    }
    let mut additions = vec![String::new(); first_parts.len()];
    let mut lengths: Vec<usize> = first_parts
        .iter()
        .map(|part| {
            part.children()
                .filter(|node| node.has_tag_name("measure"))
                .count()
        })
        .collect();
    for (index, document) in parsed.iter().enumerate().skip(1) {
        let current = parts(document);
        if current.len() != first_parts.len() || part_names(document) != names {
            bail!("homr detected incompatible parts on page {}", index + 1);
        }
        for (part_index, part) in current.iter().enumerate() {
            let measures: Vec<_> = part
                .children()
                .filter(|node| node.has_tag_name("measure"))
                .collect();
            for measure in &measures {
                let number = measure
                    .attribute_node("number")
                    .context("homr measure has no number")?;
                let value: usize = number
                    .value()
                    .parse()
                    .context("homr measure number is invalid")?;
                let number_range = number.range_value();
                let range = measure.range();
                let source = &pages[index];
                additions[part_index].push_str(&source[range.start..number_range.start]);
                additions[part_index].push_str(&(lengths[part_index] + value).to_string());
                additions[part_index].push_str(&source[number_range.end..range.end]);
            }
            lengths[part_index] += measures.len();
        }
    }
    let source = &pages[0];
    let mut result = String::new();
    let mut cursor = 0;
    for (part, extra) in first_parts.iter().zip(additions) {
        let range = part.range();
        let close = source[range.clone()]
            .rfind("</part>")
            .context("homr part has no closing tag")?
            + range.start;
        result.push_str(&source[cursor..close]);
        result.push_str(&extra);
        cursor = close;
    }
    result.push_str(&source[cursor..]);
    Ok(result)
}

#[cfg(test)]
#[path = "../../tests/homr/multipage.rs"]
mod tests;
