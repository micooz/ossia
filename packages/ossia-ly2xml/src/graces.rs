use crate::events::Event;
use crate::notes::Voice;
use crate::{invalid_events, Result};
use std::collections::BTreeSet;

// A before-grace and an after-grace can occur at the same main moment.
// Only the explicit afterGrace marker authorizes a backward attachment.
pub(super) fn attach(
    voice: &mut Voice,
    events: &[&Event],
    source: &str,
    warnings: &mut crate::Warnings<'_>,
) -> Result<()> {
    let after = events
        .iter()
        .filter(|e| e.kind == "after-grace")
        .map(|e| (e.time, e.grace))
        .collect::<BTreeSet<_>>();
    for (time, group) in std::mem::take(&mut voice.graces) {
        let (following, previous): (Vec<_>, Vec<_>) = group
            .into_iter()
            .partition(|(g, _)| !after.contains(&(time, *g)));
        if !following.is_empty() {
            if !voice.notes.contains_key(&time) {
                let event = events
                    .iter()
                    .find(|e| e.time == time && e.grace != 0 && e.kind == "note")
                    .ok_or_else(invalid_events)?;
                // A terminal group at the exact release of the last attack
                // has a known cursor but no following note. Keep its position
                // without inventing a playback percentage or crossing voices.
                if previous.is_empty()
                    && !voice.after_graces.contains_key(&time)
                    && voice.notes.last_key_value().is_some_and(|(&at, n)| {
                        !n.heads.is_empty() && at.checked_add(n.duration) == Some(time)
                    })
                {
                    warnings.report(
                        event,
                        ossia_types::MusicXmlWarningKind::TerminalGrace,
                        "Kept terminal grace notes without a following attack",
                    );
                    voice.after_graces.insert(
                        time,
                        following.into_iter().map(|(g, n)| (time, g, n)).collect(),
                    );
                    continue;
                }
                return Err(event.fail(
                    source,
                    "a grace group without a following note at the same beat",
                ));
            }
            voice.graces.insert(time, following);
        }
        if previous.is_empty() {
            continue;
        }
        let (&at, anchor) = voice.notes.range(..time).next_back().ok_or_else(|| {
            crate::unsupported(source, &[], "an after-grace without a preceding note")
        })?;
        let release = at.checked_add(anchor.duration).ok_or_else(invalid_events)?;
        if time > release || anchor.heads.is_empty() || voice.after_graces.contains_key(&release) {
            return Err(crate::unsupported(
                source,
                &[],
                "an ambiguous after-grace anchor",
            ));
        }
        let total = previous
            .iter()
            .try_fold(0_i64, |sum, (_, n)| sum.checked_add(n.duration))
            .ok_or_else(invalid_events)?;
        let share = 100.0 * (release - time) as f64 / anchor.duration as f64;
        let notes = previous
            .into_iter()
            .map(|(g, mut note)| {
                note.steal_previous = Some(share * note.duration as f64 / total as f64);
                (time, g, note)
            })
            .collect();
        voice.after_graces.insert(release, notes);
    }
    Ok(())
}
