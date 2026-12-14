# Conversion data review

The [stage policy](../dataset/metadata/training.json) separates corpus
risk from proven overlap of a specific recording. No current real input
has a verified first publication after every active model's training cutoff
and evidence tied to all installed weight hashes.

| Source | Use | Evidence and limits |
| --- | --- | --- |
| [Groove MIDI Dataset](https://magenta.tensorflow.org/datasets/groove) | Drum regression | Four human performances from four drummers, with electronic kit audio. The [drum model card](https://huggingface.co/kobimusic/dettato-drums) describes synthetic kit training. It does not establish independence across the entire installed pipeline. |
| [SMD v2](https://zenodo.org/records/13753319) | Piano regression | Four Disklavier excerpts from six locally pinned pairs. A new dataset release does not date the first availability of an individual recording. |
| [CollabScore](https://github.com/collabscore/dataset) and [Debussy](../cases/real/README.md) | Scan and manuscript regression | Reference encodings accompany historical images. Recognition model training partitions are unverified. |
| [ASAP](https://github.com/fosfrancesco/asap-dataset) | MIDI grid and Beat This! regression | [DuET](https://arxiv.org/html/2610.21467) uses aligned ASAP data during training. DuET comparisons use original performances from the synthetic bank. |
| [URMP](https://labsites.rochester.edu/air/projects/URMP.html) | MIDI and MuScriptor regression | [Dettato](https://github.com/kobimusic/dettato) uses URMP recordings. Its [grouper](https://huggingface.co/kobimusic/dettato-grouper) also lists GuitarSet. Exclude both combinations from common profiles. |
| [PianoVAM and KRAISLER](../dataset/README.md) | Pedal specialist | Recording provenance and licensing require separate review. |

An original study tests controlled musical features. Private variants
share the generator and sound libraries with development. Their scores
cannot estimate performance on independently recorded music.
