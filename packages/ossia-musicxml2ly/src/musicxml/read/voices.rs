//! Recover parallel lines when a backup reuses a voice on the same staff.

use super::{Item, MeasureIr, VoiceIr, sorted};

impl MeasureIr {
    // Work after cross-staff routing. Append new lines after the original
    // voices so their names and stem directions remain stable.
    pub(super) fn prepare_voices(&mut self) {
        // Anonymous notes normally stay in the measure. With named voices,
        // even a leading anonymous spacer must run in parallel with them,
        // or LilyPond will append its duration to the whole bar.
        let mut notes = self.items.iter().filter(|i| i.is_note_or_rest()).peekable();
        if notes.peek().is_some() && (!self.voices.is_empty() || needs_partition(notes)) {
            let items = self.items.extract_if(.., |i| i.is_note_or_rest()).collect();
            self.voices.push(VoiceIr {
                id: "1".into(),
                items,
            });
        }

        for index in 0..self.voices.len() {
            let voice = &mut self.voices[index];
            voice.items = sorted(std::mem::take(&mut voice.items));
            if !needs_partition(voice.items.iter()) {
                continue;
            }

            let mut lines = partition(std::mem::take(&mut voice.items));
            voice.items = lines.remove(0);
            let mut number = 0;
            for items in lines {
                let id = loop {
                    number += 1;
                    let id = format!("{}-parallel-{number}", self.voices[index].id);
                    if !self.voices.iter().any(|v| v.id == id) {
                        break id;
                    }
                };
                self.voices.push(VoiceIr { id, items });
            }
        }
    }
}

fn ends_before(previous: &Item, next: &Item) -> bool {
    previous.offset + previous.element.quarter_length() <= next.offset + 1e-9
}

fn needs_partition<'a>(mut items: impl Iterator<Item = &'a Item>) -> bool {
    let Some(mut previous) = items.next() else {
        return false;
    };
    for item in items {
        if !ends_before(previous, item) {
            return true;
        }
        previous = item;
    }
    false
}

// Events arrive in onset order. Open a line only if all existing ones
// are busy. Prefer the immediate source predecessor among free lines
// to keep consecutive notes and their beams together.
fn partition(items: Vec<Item>) -> Vec<Vec<Item>> {
    let mut lines: Vec<Vec<Item>> = Vec::new();
    for item in items {
        let available = lines
            .iter()
            .enumerate()
            .filter_map(|(index, line)| Some((index, line.last()?)))
            .filter(|(_, last)| ends_before(last, &item))
            .min_by_key(|(_, last)| last.seq.checked_add(1) != Some(item.seq));
        if let Some((index, _)) = available {
            lines[index].push(item);
        } else {
            lines.push(vec![item]);
        }
    }
    lines
}
