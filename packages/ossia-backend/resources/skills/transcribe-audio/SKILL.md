---
name: transcribe-audio
description: 'Use an enabled transcription service to draft a score from a recording and check parts, rhythm and layout.'
---

# Transcribe audio into a score

Call `ossia_model_services` and use `purpose` and `capabilities` to match a ready `audio_transcription` service to the recording and target parts. Query it by `id` to check limitations and licensing. If none qualifies, explain the limitation and direct the user to **Model services → Audio transcription**.

If isolating a part would help, use a ready `audio_separation` service with the `separate-audio` action in `ossia_utils`. Audition the WAV stems and transcribe the ones you need.

To extract a part from an ensemble, check that the service can distinguish instruments and supports part selection. For example, to extract bass, transcribe the full mix and select the `bass` family with `midiNotation.partSelection` in Ossia notation. Supply `audioOptions.instruments` only when supported and the complete instrumentation is known.

Check the draft and any intermediate MIDI against the recording. Verify instrument assignments, tempo, rhythm and voices before refining the layout. Uniform velocities cannot establish accents. Report omitted notes, uncertain parts and anything you could not verify.
