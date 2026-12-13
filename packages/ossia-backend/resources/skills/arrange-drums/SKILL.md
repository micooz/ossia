---
name: arrange-drums
description: 'Write drum kit grooves and fills, edit selected measures or add drums to an ensemble.'
---

# Write or edit a drum part

Start from the player's level, the pulse and the phrase. For a band, follow the existing pickup, meter changes, tempo map, repeats and breaks. Listen for where the kick can support the bass line. Leave space for the melody and lead a fill into the next downbeat.

Use a named `DrumStaff` with `\drummode`. Write hands stems up and feet stems down when the rhythms differ. Group simultaneous hits such as `<hh sn>`. Check that each voice fills the bar and that a player can reach every stroke with two hands and two feet.

- Set a backbeat with snare (`sn`) and kick (`bd`). Use hi-hat (`hh`) or ride (`cymr`) for the subdivision. Close an open hat (`hho`) with a closed strike (`hhc`) or pedal (`hhp`). Leave a hand free when moving to a crash (`cymc`) or toms.
- Mark an accent with `->`. Parentheses can indicate a ghost note. Give it a softer dynamic and check the audible contrast. For a roll, choose the subdivision at playing tempo and distinguish measured strokes from an unmeasured buzz.
- For a selected hit, confirm the kit piece, measure, voice and any reused music. Change only the requested hits. Preserve other chord members, pedals and pitched parts. Compare the surrounding bars and the downbeat after a fill.
- For transcription, also use the matching import skill. Check kit pieces and onsets against the source. Identify estimates such as sticking, dynamics and hi-hat technique. Inspect the engraved stems and beams and check playback with the band.

## Standalone LilyPond examples

Each block is a complete file. Adapt the tempo and patterns to the music.

### Rock backbeat

```lilypond
\version "2.26.0"
\score {
  \new DrumStaff = "drums" <<
    \new DrumVoice = "hands" \drummode {
      \voiceOne \time 4/4 \tempo 4 = 100
      hh8 hh <hh sn> hh hh hh <hh sn> hh |
    }
    \new DrumVoice = "feet" \drummode {
      \voiceTwo bd4 r bd r |
    }
  >>
  \layout {}
  \midi {}
}
```

### Sixteenth-note funk

```lilypond
\version "2.26.0"
\score {
  \new DrumStaff = "drums" <<
    \new DrumVoice = "hands" \drummode {
      \voiceOne \time 4/4 \tempo 4 = 92
      hh16 hh hh hh sn-> hh hh hh hh hh hh hh sn-> hh hho hhc |
    }
    \new DrumVoice = "feet" \drummode {
      \voiceTwo bd8. bd16 r8 bd8 r16 bd8. r4 |
    }
  >>
  \layout {}
  \midi {}
}
```

### Shuffle

```lilypond
\version "2.26.0"
\score {
  \new DrumStaff = "drums" <<
    \new DrumVoice = "hands" \drummode {
      \voiceOne \time 4/4 \tempo 4 = 108
      \tuplet 3/2 { cymr4 cymr8 } \tuplet 3/2 { <cymr sn>4 cymr8 }
      \tuplet 3/2 { cymr4 cymr8 } \tuplet 3/2 { <cymr sn>4 cymr8 } |
    }
    \new DrumVoice = "feet" \drummode {
      \voiceTwo bd4 hhp bd hhp |
    }
  >>
  \layout {}
  \midi {}
}
```

### Two pulses in 6/8

```lilypond
\version "2.26.0"
\score {
  \new DrumStaff = "drums" <<
    \new DrumVoice = "hands" \drummode {
      \voiceOne \time 6/8 \tempo 4. = 72
      hh8 hh hh <hh sn> hh hh |
    }
    \new DrumVoice = "feet" \drummode {
      \voiceTwo bd4. r4 bd8 |
    }
  >>
  \layout {}
  \midi {}
}
```

### Tom fill into a crash

```lilypond
\version "2.26.0"
\score {
  \new DrumStaff = "drums" <<
    \new DrumVoice = "hands" \drummode {
      \voiceOne \time 4/4 \tempo 4 = 100
      hh8 hh <hh sn> hh tomh16 tomh toml toml tomfl8 tomfl |
      cymc8 hh <hh sn> hh hh hh <hh sn> hh |
    }
    \new DrumVoice = "feet" \drummode {
      \voiceTwo bd4 r bd r | bd4 r bd r |
    }
  >>
  \layout {}
  \midi {}
}
```

### Piano and drums

```lilypond
\version "2.26.0"
\score {
  <<
    \new PianoStaff <<
      \new Staff = "right" { \time 4/4 <c' e' g'>4 r <d' f' a'> r | }
      \new Staff = "left" { \clef bass c,2 g, | }
    >>
    \new DrumStaff = "drums" <<
      \new DrumVoice = "hands" \drummode {
        \voiceOne \time 4/4 \tempo 4 = 96
        hh8 hh <hh sn> hh hh hh <hh sn> hh |
      }
      \new DrumVoice = "feet" \drummode {
        \voiceTwo bd4 r bd r |
      }
    >>
  >>
  \layout {}
  \midi {}
}
```
