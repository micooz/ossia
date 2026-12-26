\version "2.26.0"
#(set-global-staff-size 19)
\header {
  title = "Pharloom Bay"
  subtitle = "Hollow Knight: Silksong  ·  Sea of Sorrow"
  composer = "Christopher Larkin"
  arranger = "Arranger: Ossia"
  tagline = "Engraved with Ossia · https://ossia.apporz.com"
}
\paper {
  indent = 0\mm
  short-indent = 0\mm
  top-margin = 15\mm
  bottom-margin = 13\mm
  left-margin = 14\mm
  right-margin = 14\mm
  ragged-last-bottom = ##f
  system-system-spacing.basic-distance = #13
  system-system-spacing.padding = #2.5
}
% https://www.youtube.com/watch?v=QHjX-ikqgNQ  0:00–1:50
upper = {
  \clef treble \key g \minor \time 3/4
  \bar ".|:"
  \tempo "Andante" 4 = 81
  \repeat volta 2 {
    << { \voiceTwo g'2.\p } \new Voice { \voiceOne s8 d'' c'' d'' bes' c'' } >> \oneVoice |
    a'8 bes' c'' f' g' a' |
    << { \voiceTwo g'2. } \new Voice { \voiceOne s8 d'' c'' d'' bes' c'' } >> \oneVoice |
    a'8 bes' c'' f' g' a' |
    g'4( bes' a') |
    g'8( a' bes' c'' bes' a') | \break
    \repeat volta 2 {
      \ottava #1 g''4\mp( f''' d''' |
      c'''4 ees''' d''') |
      g''4( f''' d''' |
      c'''8 d''' ees''' a'' bes'' c''') | \break
      g''4( f''' d''' |
      c'''4 ees''' d''') |
      c'''8( d'''16 c''' bes''8 c''' a'' bes'' |
      g''2.) \ottava #0 | \break
    }
    <>^\markup { \italic "2ª volta dim." }
    << { \voiceTwo g'2.\p } \new Voice { \voiceOne s8 d'' c'' d'' bes' c'' } >> \oneVoice |
    a'8 bes' c'' f' g' a' |
  }
  <>_\markup { \italic "morendo" }
  << { \voiceTwo g'2. } \new Voice { \voiceOne s8 d'' c'' d'' bes' c'' } >> \oneVoice |
  a'8 bes' c'' f' g' a' |
  g'2. | \bar "|."
}

lower = {
  \clef treble \key g \minor \time 3/4
  \repeat volta 2 {
    R2. |
    R2. |
    ees'2.\pp |
    f'2. |
    c'2 f'4 |
    ees'4. f' |
    \repeat volta 2 {
      << { \voiceTwo g'2.\p } \new Voice { \voiceOne s8 d'' c'' d'' bes' c'' } >> \oneVoice |
      a'8 bes' c'' f' g' a' |
      << { \voiceTwo g'2. } \new Voice { \voiceOne s8 d'' c'' d'' bes' c'' } >> \oneVoice |
      a'8 bes' c'' f' g' a' |
      <ees' g'>8 d'' c'' d'' bes' c'' |
      <f' a'>8 bes' c'' f' g' a' |
      <c' g'>4 bes' <c' f'  a'> |
      <ees' g'>8 a' bes' <f' a'> bes' c'' |
    }
    R2. |
    R2. |
  }
  R2. |
  R2. | R2. |
}

pianoMusic = \new PianoStaff <<
    \new Staff = "Right" \with { midiInstrument = "acoustic grand" } \upper
    \new Staff = "Left" \with { midiInstrument = "acoustic grand" } \lower
  >>

\score { \pianoMusic \layout { } }
\score { \unfoldRepeats \pianoMusic \midi { } }

