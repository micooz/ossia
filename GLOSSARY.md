# Ossia

Ossia's domain is the creation, transcription, editing, and review of musical
scores in a local library.

## Language

### Scores and history

**Score**:
A musical work or arrangement managed as a document in the **Library**, with
its own source, title, and history.

**Library**:
The collection of scores, their imported originals, and their version history
managed by Ossia.

**Source**:
The LilyPond representation of a **Score** from which its notation and playback
are produced.

**Workspace**:
The current editable **Source** of a **Score**. It can differ from the source
saved in the current **Version**.

**Version**:
A saved state of a **Score** in its history, associated with an immutable
snapshot of its **Source**.

**Snapshot**:
An immutable copy of **Source** at a particular point in time. A snapshot can
also be captured for a **Check** without becoming a **Version**.

**Restore**:
The operation that makes an earlier **Version** the current basis of a
**Score**, creating a new version in its history.

**Imported original**:
The material supplied when importing a **Score**, retained separately from the
resulting **Source** and its versions.

### Editing and review

**Edit**:
A session of changes to a **Score**'s **Workspace**, based on a **Version**.
An edit can end while leaving unsaved changes in the workspace.

**Preview**:
A visual rendering of a **Snapshot** for inspection. An automatic preview does
not by itself authorize saving an **Edit** as a **Version**.

**Check**:
An explicit evaluation of a captured **Snapshot**, including rendering and
available musical evidence. It can also verify stated expectations or compare
the performance against a reference.

**Evidence**:
Information about the written or performed music of a **Snapshot**, used to
inspect and verify a **Score**. Available evidence can be partial.

**Written music**:
The notes and other musical expressions represented in the **Source**, including
their written spelling and location.

**Performed music**:
The notes and timing produced for playback from a **Snapshot**. It can differ
from **Written music** in its treatment of repeats and ties.

**Selection**:
The shared set of score elements or measures selected for inspection or editing.
A single source element may have multiple printed occurrences.

**Annotation**:
A user's text attached to a target in a **Selection**, typically expressing a
change request. Annotations are cleared when the **Source** changes.

**Drawing**:
Freehand marks on a **Score**, independent of its **Version** history.

### Import and output

**Transcription**:
The interpretation of score images, PDF pages, or audio into musical data that
can be used to create a **Score**. Its result may require review and correction.

**Instrument**:
The sound source a part calls for. Its identity can be more specific than the
available playback samples. For example, a bass part retains its General MIDI
program when the local player uses piano samples.

**Unpitched sound**:
An attack identified by the instrument or playing technique. Its written
position, notehead and MIDI trigger key describe separate properties.
A trigger key and a melodic pitch can have the same number.

**Sample bank**:
Recordings and playback rules used to sound a part. A bank can select samples
by pitch or exact key, choose takes by velocity, and stop related sounds.

**MIDI notation**:
The interpretation of a MIDI performance as **Written music**, including meter,
rhythm, and the assignment of notes to voices and staves. The performance can
come from a MIDI file or an audio **Transcription**.

**Conversion**:
The preparation of a candidate **Source** from supplied material. A candidate
can be reviewed without adding a **Score** to the **Library**.

**Import**:
The creation of a **Score** and its first **Version** in the **Library** from
supplied material. It may involve **Transcription**, **MIDI notation**, and
**Conversion**.

**Import confirmation**:
Acceptance of the reported limitations of a particular import candidate, such
as missing notation or unavailable playback. Confirmation allows **Import** to
proceed but does not establish musical accuracy.

**Export**:
An output of a **Score** in a requested notation, image, or audio format, based
on a saved **Version** or a completed job's **Snapshot**.
