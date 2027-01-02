use ossia_types::{DrawingStroke, ScoreMarks, SelectionAnnotation};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

/// The live view follows the desktop on conflicts. Both originals stay in
/// the device journal until the user explicitly resolves this item.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Conflict {
    Annotation {
        id: Uuid,
        local: Option<SelectionAnnotation>,
        remote: Option<SelectionAnnotation>,
    },
    Drawing {
        id: Uuid,
        page: u32,
        local: Vec<DrawingStroke>,
        remote: Vec<DrawingStroke>,
    },
}

impl Conflict {
    pub fn id(&self) -> Uuid {
        match self {
            Self::Annotation { id, .. } | Self::Drawing { id, .. } => *id,
        }
    }

    // Restore only this item's delta. A later append survives an old erase,
    // and another incompatible change requires a fresh decision.
    pub fn restore(self, marks: &mut ScoreMarks, conflicts: &mut Vec<Conflict>) {
        let mut before = ScoreMarks::default();
        let mut after = ScoreMarks::default();
        match self {
            Self::Annotation { local, remote, .. } => {
                before.annotations.extend(remote);
                after.annotations.extend(local);
            }
            Self::Drawing { local, remote, .. } => {
                before.strokes = remote;
                after.strokes = local;
            }
        }
        *marks = merge(&before, &after, marks, conflicts);
    }
}

fn by_id(notes: &[SelectionAnnotation]) -> HashMap<&str, &SelectionAnnotation> {
    notes.iter().map(|a| (a.id.as_str(), a)).collect()
}

fn pages(strokes: &[DrawingStroke]) -> HashMap<u32, Vec<DrawingStroke>> {
    let mut pages = HashMap::<_, Vec<_>>::new();
    for s in strokes {
        pages.entry(s.page).or_default().push(s.clone());
    }
    pages
}

pub(super) fn merge(
    base: &ScoreMarks,
    local: &ScoreMarks,
    remote: &ScoreMarks,
    conflicts: &mut Vec<Conflict>,
) -> ScoreMarks {
    if base == remote {
        return local.clone();
    }
    if base == local {
        return remote.clone();
    }
    let mut result = ScoreMarks::default();
    let before = by_id(&base.annotations);
    let ours = by_id(&local.annotations);
    let theirs = by_id(&remote.annotations);
    for a in remote.annotations.iter().chain(
        local
            .annotations
            .iter()
            .filter(|a| !theirs.contains_key(a.id.as_str())),
    ) {
        let id = a.id.as_str();
        let b = before.get(id).copied();
        let l = ours.get(id).copied();
        let r = theirs.get(id).copied();
        let chosen = if r == b {
            l
        } else {
            if l != b && l != r {
                conflicts.push(Conflict::Annotation {
                    id: Uuid::new_v4(),
                    local: l.cloned(),
                    remote: r.cloned(),
                });
            }
            r
        };
        result.annotations.extend(chosen.cloned());
    }
    if local.strokes == base.strokes || local.strokes == remote.strokes {
        result.strokes = remote.strokes.clone();
    } else if remote.strokes == base.strokes {
        result.strokes = local.strokes.clone();
    } else {
        // Strokes lack IDs. An untouched prefix proves which strokes were
        // appended after a clear/erase. Never infer identities from proximity.
        let mut before = pages(&base.strokes);
        let mut ours = pages(&local.strokes);
        let mut theirs = pages(&remote.strokes);
        let numbers: BTreeSet<_> = ours.keys().chain(theirs.keys()).copied().collect();
        for page in numbers {
            let b = before.remove(&page).unwrap_or_default();
            let l = ours.remove(&page).unwrap_or_default();
            let r = theirs.remove(&page).unwrap_or_default();
            if l == r {
                result.strokes.extend(r);
            } else if let Some(added) = l.strip_prefix(b.as_slice()) {
                result.strokes.extend(r);
                result.strokes.extend_from_slice(added);
            } else if let Some(added) = r.strip_prefix(b.as_slice()) {
                result.strokes.extend(l);
                result.strokes.extend_from_slice(added);
            } else {
                result.strokes.extend_from_slice(&r);
                conflicts.push(Conflict::Drawing {
                    id: Uuid::new_v4(),
                    page,
                    local: l,
                    remote: r,
                });
            }
        }
    }
    result
}

#[cfg(test)]
#[path = "../../tests/marks/merge.rs"]
mod tests;
