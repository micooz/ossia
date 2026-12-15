# ossia-midi2xml

Pure Rust algorithms for interpreting performance MIDI as written notation.
The crate parses MIDI note and sustain events, decodes beat-model activations,
estimates meter and bar boundaries, quantizes notes on a variable-tempo grid,
and writes MusicXML. Model inference, file storage and LilyPond conversion are
owned by other crates.

## Instruments

The notation path accepts all 128 General MIDI melodic programs. A part
retains its track, channel and program at each attack. Tracks can share a
channel. A program change creates a separate part on the same timeline.
An explicit track program takes priority over a program supplied by a
different track on that channel. Missing programs use GM program zero.

Acoustic grand piano uses two staves. Unambiguous `upper` and `lower`
piano tracks can share a part when their sustain streams agree or only one
has pedal events. Other melodic programs use a single staff. Guitars use
an octave-transposing treble clef. Generic parts use sounding pitch and
a treble or bass clef. The GM program and LilyPond instrument name remain
available even when playback uses a substitute sample bank.

Selection applies to attacks before grouping. Track, channel, program and
instrument family filters preserve the original tempo and meter timeline.
An exclusion overrides a matching inclusion. General MIDI channel 10
carries percussion. Tracks using the same kit share a staff. The selected
reader reports excluded attacks, unknown drum keys and nonstandard kits.
The strict reader rejects lossy imports.

## Timing and notation

Drum notation groups hand and foot attacks independently on a shared
meter and tempo grid. It ignores sustain controllers and note releases,
including the synthetic 10 ms gates in transcribed MIDI. Sixteenths can
refine to 32nds or 64ths. Complete eighth-note triplets and long-short
shuffle pairs use thirds of a quarter. Strong velocity contrasts on the same
drum can suggest accents or snare ghost notes. Uniform velocities provide
no such evidence. MusicXML identifies each stroke by its kit instrument,
one-based MIDI number and unpitched staff position.

For pitched parts the default sixteenth-note grid can refine down to a 128th note to preserve
repeated attacks on the same pitch. For non-piano melodies, short gaps may be
filled in the written durations. Overlapping neighborhoods and longer rests
are preserved.

When inferring meter, the decoder compares its selected pulse with every
second or third pulse and with independently decoded faster tracks. To
favor a slower pulse, the activation comparison requires repeated contrast
in the normal view and an adjacent view, plus performed attacks on the
main beat and its subdivisions.
Faster candidates must preserve the slower pulses and explain additional
downbeats supported by the model. A regular mix of straight and triplet
figures within short phrases favors simple meter. Sustained thirds support
a dotted beat. When two decoders recover intervening attacks with strong
model support, the decoder compares their complete grids before reducing
the pulse rate.

Repeated bass, chord and velocity accents can resolve bar length and
starting phase together with the pulse rate. For ambiguous pulse tracks,
the decoder compares downbeat phases in four-bar windows. A recurring
cycle must agree with the opening. A slower track needs evidence from
intervening attacks or a better fit to played pulses with shared bar
starts. A strong existing cycle protects sparse accompaniments.

Across bars, a local loss of pulses can be repaired when two decoders
agree on the missing beats and the original tempo resumes on both sides.
Longer gaps also need recurring attacks. The repaired path must preserve
support for the bar starts. Around a pause, consistent downbeats on either
side can distinguish a phase slip from a change of meter.

For passages with repeated changes in pulse level, the decoder compares
one, two or three intervals between shared time anchors. A dynamic program
balances tempo continuity against the cost of inserting or dropping pulses.
Inserted beats need attack support. Existing downbeats and strong detected
pulses cannot be removed. The resulting bars compete with the original path.

A change between simple and compound grouping can preserve the eighth-note
duration. The decoder checks sustained binary and ternary attacks on both
sides and requires an agreed downbeat. For a change between two and three
dotted beats per bar, it compares repeated downbeat contrasts and keeps
the preceding phrase fixed. Brief changes remain difficult to distinguish
from local accents.

Sustained changes in accent spacing can support a new meter even when
the texture stays similar. For a brief switch back and forth, the decoder
checks accents inside the passage and tries to rejoin the existing
barlines in the surrounding meter. Ambiguous transitions can remain,
especially when the pulse level and subdivision change together.

For a stable simple meter, the written beat unit also depends on performed
subdivisions. A slow pulse with sustained four-way subdivision favors
half notes. Fast triple groups with binary subdivision favor eighth notes.
The beat timestamps stay fixed as the written tempo and pickup scale with
the unit. A pickup can use the observed preceding pulse when its tempo
differs from the following bar. Weak evidence, local changes of pulse level
and meters with a sixteenth-note denominator remain ambiguous.

Piano notes default to a split at middle C. With inferred beats, a line of
at least three rhythmically connected attacks can cross that split on one
staff. Successive pitches must be unambiguous mutual nearest neighbors
within a fourth. The path can skip intervening attacks if the key sounds
over them and they stay at least a fifth to the same side of both endpoints.
A nearby alternative breaks the search. The search reaches a half note with
room for timing drift. Gaps longer than a quarter require a key held for
roughly the whole interval. Two stable intervals on either side can support
a doubling or halving of the subdivision. A second pass follows detached
notes between at least three consistent outer attacks spanning two quarters.
It assigns the staff without extending the keys. Conflicting outer attacks
start a new path. Solo lines use their prevailing register.
Quantization, pedal placement and MusicXML use the resulting staff assignment.
For inferred piano notes, a touching single-note continuation within a fourth
takes priority over a free voice that ended earlier.

Piano MIDI with inferred beats chooses a subdivision per quarter note. Adjacent
quarters share a subdivision when attacks across the boundary could collide.
The choice first preserves repeated keys, then separates successive keys on
the same staff when the first was released before the second attack. Ties favor
the coarser grid. Simultaneous notes in the same channel share the subdivision.
The MIDI tempo grid and audio transcription paths retain uniform quantization.

The inferred piano path checks the original key timings for complete groups
of three equal eighths, sixteenths or 32nds in the time of two. Both interior
attacks must favor thirds in aggregate. An isolated group needs closer timing
and release agreement than two consecutive groups. Adjacent groups of the
same size can share a phase and tempo estimate fitted to their six attacks.
The alternatives divide the group into eight units, using all rotations of
2+2+4 and 3+3+2. Each template fits a common phase and linear drift across
the same six attacks. A substantially better straight fit can withhold
support for thirds. An isolated group also checks for a close dotted fit.
The existing binary grid handles rejected groups. Nearby alternating pitches
need a consistent pulse beyond the local group when the pattern continues.
Widely spread chords cannot establish a shared phase. Each group fits within one
measure and a single staff voice. Shared attacks across staves must stay
synchronized. A key held across the group can occupy a separate voice,
including when it starts with the first triplet attack. A shorter overlap
on another key prevents that interpretation. The writer allocates all
three attacks to one voice. MusicXML uses exact 480-division spans, time
modification on every pitch and a single start and stop per group. Mixed lengths, rests
inside tuplets and nested tuplets are outside this inference.

For inferred piano beats, three evenly spaced attacks on one staff can imply
a regular rhythm. Chords qualify when all pitches release together within each
chord and the same voicing repeats or moves in parallel by a half or whole step.
The first two releases can align with the following attacks when the gap or
overlap is at most half the spacing and no more than a sixteenth. Sustained
voices and alternating attacks that fill both gaps across middle C are preserved.
When an independent voice overlaps the beginning of a run, the first two
attacks each need one identifiable moving note to shorten legato overlaps.
The third attack can resolve on a long note. The converter leaves that
release alone and preserves gaps in the moving line. Interleaved paths can
also shorten small overlaps using the spacing within each line.

A repeated or stepwise line can receive staccato marks on two consecutive
attacks. Both physical key presses must end within half the interval without
sustain. Both attacks must stand out in velocity over simultaneous accompaniment
with no intervening subdivisions. The quantized length must equal half the
interval, allowing a full sixteenth when the grid masks a shorter release.
A uniform chord receives one mark. Tied fragments receive none.

For consecutive sixteenths played for at most half their value without sustain,
unmarked notes can keep a 32nd-note release. This requires short presses across
each entire chord. Independent hand channels and unresolved same-pitch collisions
disable both physical release rules.

Inferred durations and articulations affect playback. A deliberate short rest or detached
articulation can resemble an early release. The import report indicates when
note endings were adjusted.

Beat-derived opening bars and pickups are estimates. Leading complete rests
cannot be reliably inferred from a single performance, and meter and rhythm
may differ from the source performance.
For inferred grids, playback preserves silence longer than 30 ms before
score position zero without adding written rests. A pickup occupies its
own written time. An explicit score start overrides the inferred origin.
The engine chooses the adjacent integer BPM that keeps the next pulse
closest to its target time, carrying rounding error across tempo changes.
Ossia records the playback delay in the MusicXML miscellaneous field
`ossia:playback-lead-in-ms`. The built-in converter restores this delay.
Other readers may ignore it.

## Reported losses

The crate reports quantization collisions, shortened overlapping notes and
clamped attacks. The caller reports omitted MIDI velocity and any sustain
events or partial-pedal values that cannot be retained.
