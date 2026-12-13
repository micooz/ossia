\version "2.26.0"

% Groove MIDI Dataset v1.0.0, Google LLC, CC BY 4.0
% https://magenta.tensorflow.org/datasets/groove
% https://creativecommons.org/licenses/by/4.0/
% drummer3/session1/13_rock_120_beat_4-4.mid, measures 1–16.
% Ossia transcription: sixteenth-note grid, hands and feet separated.
% Rim and edge strikes share their kit piece. Dynamics are editorial.

\header {
  title = "Rock Groove No. 13"
  tagline = ##f
}

#(set-global-staff-size 23)
\paper {
  #(set-paper-size "a4")
  ragged-last = ##f
  ragged-last-bottom = ##f
}

hands = \drummode {
  \time 4/4
  \tempo 4 = 120
  hh8\mf hh <hh sn> hh hh hh <hh sn> hh |
  hh8 hh <hh sn> hh hh hh <hh sn> hh | \break
  hh8 hh <hh sn> hh hh hh <hh sn> hho |
  hh8 hh <hh sn> hh hh16 sn hh8 <hh sn> hh | \break

  hh8 hh <hh sn> hh hh hh <hh sn> hho |
  hh8 hh <hh sn> hh hh hh <hh sn> hh | \break
  hh8 hh <hh ss> hh hh hh <hh sn> hh |
  hh8 hh <hh sn> hh16 sn r16 ss sn sn sn sn r8 | \break

  cymc8->\f hho <hh ss> hh hh hh <hh sn> hh |
  hh8 hh <hh sn> hh hh16 sn hh8 <hh sn> hh | \break
  hh8 hh <hh sn> hh hh hh <hh sn> hho |
  hh8 hh <hho sn> hho16 sn r16 sn sn sn sn tommh toml8 | \break

  cymc4-> <hho sn>8 hho hho hho <hho sn> hho |
  hho8 hho <hho ss> hho hho16 sn hho8 <hho sn> hho | \break
  hho8 hho <hho sn> hho hho hho <hho sn> hho |
  hho8 hho <hho sn> sn16 sn r16 sn sn tommh tommh toml tomfh8-> |
  \bar "|."
}

feet = \drummode {
  bd16 bd r8 r4 r8 bd r4 |
  bd4 r r8 bd r bd |
  bd4 r r8 bd r bd |
  <bd hhp>4 r r8 r16 bd r8 bd |

  bd4 r bd8 bd r bd |
  <bd hhp>4 r r8 bd r bd |
  bd4 r bd8 bd r bd |
  bd4 r r r |

  bd4 r bd8 bd r bd |
  bd4 r r8 r16 bd r8 bd |
  bd4 r bd8 bd r bd |
  <bd hhp>4 r r r |

  bd4 r r8 bd r bd |
  bd4 r r8 r16 bd r8 bd |
  bd4 r bd8 bd r bd |
  bd4 r r r |
}

\score {
  \new DrumStaff = "drums" \with { instrumentName = "Drums" } <<
    \new DrumVoice = "hands" { \voiceOne \hands }
    \new DrumVoice = "feet" { \voiceTwo \feet }
  >>
  \layout {}
  \midi {}
}
