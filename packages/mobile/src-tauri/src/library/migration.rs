//! Preserve originals and copy only anchors supported by both editions.
use super::*;
use ossia_types::{Locator, RenderGeometry, ScoreMarks, SelectionTarget};
use std::collections::{HashMap, HashSet};

type Measure = (usize, u32, u32, Option<String>);

fn measure(locator: &Locator) -> Measure {
    (
        locator.staff_index,
        locator.measure_start,
        locator.measure_end,
        locator.voice.clone(),
    )
}

// Drop the first geometry before loading the second. A score may have many
// printed occurrences of one source element across different pages.
#[derive(Default)]
struct Anchors {
    elements: HashSet<String>,
    measures: HashMap<Measure, Vec<u32>>,
}

impl Anchors {
    fn read(dir: &Path, hash: &ContentHash) -> Result<Self, Error> {
        let bytes = edition::read_checked(&dir.join("geometry.json"), hash)?;
        let geometry: RenderGeometry =
            serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
        let mut anchors = Self::default();
        for page in geometry.pages {
            for region in page.regions {
                anchors
                    .measures
                    .entry(measure(&region.locator))
                    .or_default()
                    .push(page.page);
            }
            for element in page.elements {
                if let SelectionTarget::Element { element_id } = element.region.target {
                    anchors.elements.insert(element_id);
                }
            }
        }
        Ok(anchors)
    }

    fn matches(
        &self,
        next: &Self,
        target: &SelectionTarget,
        same_source: bool,
        unchanged: &HashSet<u32>,
    ) -> bool {
        match target {
            SelectionTarget::Element { element_id } => {
                same_source
                    && self.elements.contains(element_id)
                    && next.elements.contains(element_id)
            }
            SelectionTarget::Measure { locator } => {
                // An insertion can put different music under the same measure number.
                let key = measure(locator);
                match (self.measures.get(&key), next.measures.get(&key)) {
                    (Some(a), Some(b)) => {
                        same_source || (a == b && a.iter().all(|p| unchanged.contains(p)))
                    }
                    _ => false,
                }
            }
        }
    }
}

impl Library {
    pub(super) fn migrate(&self, old: &Record, next: &Record) -> Result<Option<ScoreMarks>, Error> {
        if self.marks.mark_path(next.key()).try_exists()? {
            return Ok(None);
        }
        let Ok(before) = old.render(&self.root) else {
            // A repair must still be possible when the old manifest is damaged.
            return Ok(None);
        };
        let dir = self.partial(&next.entry.id);
        let after: RenderReference = serde_json::from_slice(&edition::read_checked(
            &dir.join("render.json"),
            &next.manifest,
        )?)
        .map_err(|_| Error::Corrupt)?;
        let unchanged: HashSet<_> = before
            .manifest
            .pages
            .iter()
            .zip(&after.manifest.pages)
            .filter(|(a, b)| a.page == b.page && a.artifact.sha256 == b.artifact.sha256)
            .map(|(a, _)| a.page)
            .collect();
        let mut marks = self.marks.load(old.key())?.transferable();
        marks.strokes.retain(|s| unchanged.contains(&s.page));
        if old.manifest != next.manifest && !marks.annotations.is_empty() {
            let same_source = before.manifest.source_hash == after.manifest.source_hash;
            if !same_source && unchanged.is_empty() {
                return Ok(None);
            }
            if let Ok(previous) =
                Anchors::read(&self.root.join(old.folder.to_string()), &old.geometry)
            {
                let current = Anchors::read(&dir, &next.geometry)?;
                marks.annotations.retain_mut(|note| {
                    if note.targets.is_empty()
                        || !note.targets.iter().all(|target| {
                            previous.matches(&current, target, same_source, &unchanged)
                        })
                    {
                        return false;
                    }
                    if !note.boxes.iter().all(|b| unchanged.contains(&b.page)) {
                        note.boxes.clear();
                    }
                    true
                });
            } else {
                marks.annotations.clear();
            }
        }
        Ok((marks != ScoreMarks::default()).then_some(marks))
    }
}

#[cfg(test)]
#[path = "../../tests/library/migration.rs"]
mod tests;
