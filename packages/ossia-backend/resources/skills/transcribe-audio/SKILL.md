---
name: transcribe-audio
description: 'Use an enabled transcription service to draft a score from a recording and check parts, rhythm and layout.'
---

# Transcribe audio into a score

Call `ossia_model_services` and check that a ready service supports the recording and the requested task. If none qualifies, explain the limitation and direct the user to **Model services → Audio transcription**.

When working from a full mix (such as a song with vocals and accompaniment) and an `audio_separation` service (e.g. `scnet`) is ready, consider running `ossia_utils` with `action: "separate-audio"` first to isolate `vocals` and `accompaniment` (or `drums`, `bass`, `other`) into WAV stems, then transcribe the target stem(s) (for example, `rosvot` for the separated `vocals` melody, `transkun` for solo piano, or `basic-pitch` for lightweight single-track instruments).

To extract a part from an ensemble, check that the service can distinguish instruments and supports part selection. For example, to extract bass, transcribe the full mix and select the `bass` family with `midiNotation.partSelection` in Ossia notation. Supply `audioOptions.instruments` only when supported and the complete instrumentation is known.

Check the draft and any intermediate MIDI against the recording. Verify instrument assignments, tempo, rhythm and voices before refining the layout. Uniform velocities cannot establish accents. Report omitted notes, uncertain parts and anything you could not verify.
