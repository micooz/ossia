\version "2.27.6"
#(set-global-staff-size 18)
\header {
  title = "地铁繁花"
  subtitle = \markup \normal-text \italic "Underground Blossom · Crib Station"

  % 右侧署名仅用于排版。
  copyright = "Engraved with Ossia · https://ossia.apporz.com"
  tagline = ##f
}
\paper {
  #(set-paper-size "a4")
  top-margin = 13\mm
  bottom-margin = 13\mm
  left-margin = 15\mm
  right-margin = 15\mm
  ragged-last-bottom = ##f
  bookTitleMarkup = \markup
    \override #'(header:composer . "演奏：洣而PIANO")
    \override #'(header:arranger . "制谱：Ossia")
    \bookTitleMarkup
}

upper = {
  \clef treble
  \key a \minor
  \time 3/4

  % m. 1
  \tempo "Valse, rubato" 4 = 168
  \set Score.tempoWholesPerMinute = #8571/400
  a'8(\mf_\markup { \small \italic "con ped." } \set Score.tempoWholesPerMinute = #18072/400 g' a' b' c'' d'' |
  \set Score.tempoWholesPerMinute = #19565/400
  e''8 d'' c'' b' a' g' |
  \set Score.tempoWholesPerMinute = #17476/400
  a'2.\p |
  \set Score.tempoWholesPerMinute = #15789/400
  g'2~ g'8 f') |
  \set Score.tempoWholesPerMinute = #18367/400
  e'2.( |
  \set Score.tempoWholesPerMinute = #14634/400
  d'2~ d'8 g' |
  \set Score.tempoWholesPerMinute = #15929/400
  f'4\pp f' d') |
  \set Score.tempoWholesPerMinute = #14173/400
  R2. | \break

  % m. 9
  \set Score.tempoWholesPerMinute = #18750/400
  a'8(\mp g' a' b' c'' d'' |
  \set Score.tempoWholesPerMinute = #19780/400
  e''8 d'' c'' b' a' g' |
  \set Score.tempoWholesPerMinute = #17822/400
  a'2. |
  \set Score.tempoWholesPerMinute = #18750/400
  g'2~ g'8 f') |
  \set Score.tempoWholesPerMinute = #13953/400
  e'2.(\mf |
  \set Score.tempoWholesPerMinute = #17476/400
  d'2~ d'8 c' |
  \set Score.tempoWholesPerMinute = #16667/400
  b2. |
  \set Score.tempoWholesPerMinute = #16216/400
  c'2^\markup { \small \italic "rit." } b4 \bar "||" \break

  % m. 17
  \set Score.tempoWholesPerMinute = #16071/400
  a2.\mp) |
  \set Score.tempoWholesPerMinute = #18000/400
  a'2.(^\markup { \small \italic "a tempo" }\p |
  \set Score.tempoWholesPerMinute = #16822/400
  b'2.~ |
  \set Score.tempoWholesPerMinute = #16822/400
  b'2. |
  \set Score.tempoWholesPerMinute = #17822/400
  c''2.~\mp |
  \set Score.tempoWholesPerMinute = #17476/400
  c''2. |
  \set Score.tempoWholesPerMinute = #17143/400
  d''2.~\mf |
  \set Score.tempoWholesPerMinute = #16822/400
  d''4 c''4~ c''8.) d''16( | \break

  % m. 25
  \set Score.tempoWholesPerMinute = #17647/400
  e''2.~ |
  \set Score.tempoWholesPerMinute = #18557/400
  e''4 g'' e'' |
  \set Score.tempoWholesPerMinute = #17822/400
  d''2.\mp |
  \set Score.tempoWholesPerMinute = #16364/400
  c''2 b'4) |
  \set Score.tempoWholesPerMinute = #17308/400
  c''2(~ c''8 d''16 c'' |
  \set Score.tempoWholesPerMinute = #14062/400
  b'2~^\markup { \small \italic "rit." } b'8 c'' |
  \set Score.tempoWholesPerMinute = #14876/400
  a'2.\mp |
  \set Score.tempoWholesPerMinute = #12857/400
  g'2.\p) \bar "||" \break

  % m. 33
  \set Score.tempoWholesPerMinute = #18557/400
  a'8(^\markup { \small \italic "a tempo" }\mf g' a' b' c'' d'' |
  \set Score.tempoWholesPerMinute = #18750/400
  e''8 d'' c'' b' a' g' |
  \set Score.tempoWholesPerMinute = #18557/400
  fis'8\sustainOn g' fis' e' d' c' |
  \set Score.tempoWholesPerMinute = #17308/400
  bes8\sustainOff\sustainOn c' bes a\< g f\!) |
  \set Score.tempoWholesPerMinute = #13043/400
  \set Staff.midiMaximumVolume = #0.5 r4\sustainOff \set Score.tempoWholesPerMinute = #17143/400 <e' g'>4(\p \set Score.tempoWholesPerMinute = #19355/400 <e' g'> |
  \set Score.tempoWholesPerMinute = #15517/400
  r4 <e' g'> <e' g'> |
  \set Score.tempoWholesPerMinute = #16364/400
  r4 <e' g'> <e' g'> |
  \set Score.tempoWholesPerMinute = #17647/400
  \set Staff.midiMaximumVolume = #0.98 r4 g'\mp f') | \pageBreak

  % m. 41
  \set Score.tempoWholesPerMinute = #11538/400
  a'8(\mf \set Score.tempoWholesPerMinute = #19737/400 b' c'' d'' e'' f'' |
  \set Score.tempoWholesPerMinute = #19565/400
  e''8 d'' c'' b' a' g' |
  \set Score.tempoWholesPerMinute = #19355/400
  fis'8\sustainOn g' fis' e' d' c' |
  \set Score.tempoWholesPerMinute = #18557/400
  bes8\sustainOff\sustainOn c' bes a\< g f\!) |
  \set Score.tempoWholesPerMinute = #15789/400
  \clef bass e2.\sustainOff(\mf |
  \set Score.tempoWholesPerMinute = #16216/400
  d2~ d8. f16 |
  \set Score.tempoWholesPerMinute = #16822/400
  e2. |
  \set Score.tempoWholesPerMinute = #15789/400
  g2.\f^\markup { \small \italic "rit." }) \bar "||" \break

  % m. 49
  \set Score.tempoWholesPerMinute = #13953/400
  \clef treble a'2~^\markup { \small \italic "a tempo" }\p( a'8. b'16 |
  \set Score.tempoWholesPerMinute = #17143/400
  c''2~ c''8. d''16 |
  \set Score.tempoWholesPerMinute = #16822/400
  e''2.~ |
  \set Score.tempoWholesPerMinute = #15126/400
  e''2.) |
  \set Score.tempoWholesPerMinute = #18182/400
  e''2~\mp( e''8. f''16 |
  \set Score.tempoWholesPerMinute = #15254/400
  e''4 d''4~ d''8 c''16 d'' |
  \set Score.tempoWholesPerMinute = #13953/400
  b'2~^\markup { \small \italic "rit." } b'8 a' |
  \set Score.tempoWholesPerMinute = #14286/400
  g'2.) | \break

  % m. 57
  \set Score.tempoWholesPerMinute = #18557/400
  a'8(^\markup { \small \italic "a tempo" }\mf g' a' b' c'' d'' |
  \set Score.tempoWholesPerMinute = #18947/400
  e''8 d'' c'' b' a' g' |
  \set Score.tempoWholesPerMinute = #12500/400
  fis'8\sustainOn \set Score.tempoWholesPerMinute = #20270/400 g' fis' e' d' c' |
  \set Score.tempoWholesPerMinute = #18000/400
  bes8\sustainOff\sustainOn c' bes a\< g f\!) |
  \set Score.tempoWholesPerMinute = #13636/400
  \set Staff.midiMaximumVolume = #0.5 r4\sustainOff \set Score.tempoWholesPerMinute = #19355/400 <e' g'>4(\p \set Score.tempoWholesPerMinute = #20690/400 <e' g'> |
  \set Score.tempoWholesPerMinute = #16667/400
  r4 <e' g'> <e' g'> |
  \set Score.tempoWholesPerMinute = #15789/400
  r4 <e' g'> <e' g'> |
  \set Score.tempoWholesPerMinute = #17143/400
  \set Staff.midiMaximumVolume = #0.98 r4 g'\mp f') \bar "||" \break

  % m. 65
  \set Score.tempoWholesPerMinute = #15000/400
  a'2.(\mp~ |
  \set Score.tempoWholesPerMinute = #14400/400
  a'2. |
  \set Score.tempoWholesPerMinute = #16514/400
  b'2.~ |
  \set Score.tempoWholesPerMinute = #17143/400
  b'2. |
  \set Score.tempoWholesPerMinute = #16667/400
  c''2.~\mp |
  \set Score.tempoWholesPerMinute = #17143/400
  c''2. |
  \set Score.tempoWholesPerMinute = #16071/400
  d''2.\mf |
  \set Score.tempoWholesPerMinute = #15929/400
  c''2~ c''8.) d''16( | \break

  % m. 73
  \set Score.tempoWholesPerMinute = #18000/400
  e''2.~ |
  \set Score.tempoWholesPerMinute = #18000/400
  e''4 g''4. e''8 |
  \set Score.tempoWholesPerMinute = #16981/400
  d''2.\mp |
  \set Score.tempoWholesPerMinute = #15517/400
  c''2~ c''8 b') |
  \set Score.tempoWholesPerMinute = #18000/400
  c''2(~ c''8 d''16 c'' |
  \set Score.tempoWholesPerMinute = #15000/400
  b'2^\markup { \small \italic "rit." } c''4 |
  \set Score.tempoWholesPerMinute = #13333/400
  a'2.\mp |
  \set Score.tempoWholesPerMinute = #7469/400
  g'2.\p--) |

  % m. 81
  \set Score.tempoWholesPerMinute = #8824/400
  g'''2.\ff \bar "|."
}

lower = {
  \clef treble
  \key a \minor
  \time 3/4

  % m. 1
  a4\p\sustainOn <c' e'> c' |
  a4\sustainOff\sustainOn <c' e'> <c' e'> |
  bes4\sustainOff\sustainOn <d' f'> <d' f'> |
  bes4\sustainOff\sustainOn <d' f'> d' |
  a4\sustainOff\sustainOn c' c' |
  a4\sustainOff\sustainOn \set Score.tempoWholesPerMinute = #17647/400 <c' e'> \set Score.tempoWholesPerMinute = #22222/400 <c' e'> |
  bes4\sustainOff r2 |
  bes4\mp <d' f'> <d' f'> |

  % m. 9
  a4\p\sustainOn <c' e'> <c' e'> |
  a4\sustainOff\sustainOn <c' e'> <c' e'> |
  bes4\sustainOff\sustainOn <d' f'> <d' f'> |
  bes4\sustainOff\sustainOn <d' f'> <d' f'> |
  \set Staff.midiMaximumVolume = #0.74 \clef bass f4\mp\sustainOff\sustainOn \set Score.tempoWholesPerMinute = #20000/400 <a c'> \set Score.tempoWholesPerMinute = #20000/400 <a c'> |
  f4\sustainOff\sustainOn <a c'> <a c'> |
  d4\sustainOff\sustainOn <f a> <f a> |
  r4\sustainOff \set Score.tempoWholesPerMinute = #13636/400 <f a> \set Score.tempoWholesPerMinute = #9836/400 <f a> |

  % m. 17
  a,4\sustainOn <c e> <c e> |
  \set Staff.midiMaximumVolume = #0.56 \clef treble a4\p\sustainOff\sustainOn <c' e'> <c' e'> |
  gis4\sustainOff\sustainOn <c' e'> <c' e'> |
  gis4\sustainOff\sustainOn <b e'> <b e'> |
  \set Staff.midiMaximumVolume = #0.74 \clef bass f4\mp\sustainOff\sustainOn <a c'> <a c'> |
  f4-\accent \sustainOff\sustainOn <a c'> <a c'> |
  \set Staff.midiMaximumVolume = #0.56 \clef treble gis4\p\sustainOff\sustainOn <d' f'> <d' f'> |
  gis4-\accent \sustainOff\sustainOn <d' f'> <d' f'> |

  % m. 25
  a4\sustainOff\sustainOn <c' e'> <c' e'> |
  a4-\accent \sustainOff\sustainOn <c' e'> <c' e'> |
  gis4\sustainOff\sustainOn <c' e'> <c' e'> |
  gis4\sustainOff\sustainOn <b e'> <b e'> |
  \set Staff.midiMaximumVolume = #0.74 \clef bass f4\sustainOff\sustainOn <a c'> <a c'> |
  f4\sustainOff\sustainOn <a c'> a |
  \set Staff.midiMaximumVolume = #0.85 g,4\mp\sustainOff\sustainOn d g |
  b2. |

  % m. 33
  \set Staff.midiMaximumVolume = #0.56 \clef treble a4\p\sustainOff\sustainOn <c' e'> c' |
  a4\sustainOff\sustainOn <c' e'>2 |
  \set Staff.midiMaximumVolume = #0.65 \clef bass d4\sustainOff fis fis |
  bes,4 fis fis |
  \set Staff.midiMaximumVolume = #0.99 <e b>2.\mf |
  a2. |
  <e a>2. |
  \set Staff.midiMaximumVolume = #0.76 \clef treble a4-\accent \mp\sustainOn \set Score.tempoWholesPerMinute = #13953/400 e' \set Score.tempoWholesPerMinute = #12245/400 e' |

  % m. 41
  \set Staff.midiMaximumVolume = #0.56 a4\p\sustainOff\sustainOn <c' e'> <c' e'> |
  a4\sustainOff\sustainOn <c' e'> <c' e'> |
  \set Staff.midiMaximumVolume = #0.65 \clef bass d4\sustainOff fis fis |
  bes,4 <d fis> <d fis> |
  \set Staff.midiMaximumVolume = #0.655 f,4\mp\sustainOn <a, c> <a, c> |
  f,4\sustainOff\sustainOn <a, c> <a, c> |
  g,4\sustainOff\sustainOn b, b, |
  r4\sustainOff\sustainOn \set Score.tempoWholesPerMinute = #11765/400 <g, b,> \set Score.tempoWholesPerMinute = #7407/400 <g, b,> |

  % m. 49
  \set Staff.midiMaximumVolume = #0.56 \clef treble a4\p\sustainOff\sustainOn \set Score.tempoWholesPerMinute = #17143/400 <c' e'> \set Score.tempoWholesPerMinute = #23077/400 <c' e'> |
  a4\sustainOff\sustainOn c' <c' e'> |
  gis4\sustainOff\sustainOn <c' e'> <c' e'> |
  gis4-\accent \sustainOff\sustainOn <c' f'> <c' f'> |
  a4\sustainOff\sustainOn <c' e'> <c' e'> |
  a4\sustainOff\sustainOn <c' e'> <c' e'> |
  a4\sustainOff\sustainOn <c' e'> <c' e'> |
  a4\sustainOff\sustainOn \set Score.tempoWholesPerMinute = #13333/400 <c' e'> \set Score.tempoWholesPerMinute = #18750/400 <c' e'> |

  % m. 57
  a4\sustainOff\sustainOn <c' e'> <c' e'> |
  a4\sustainOff\sustainOn c' c' |
  \set Staff.midiMaximumVolume = #0.65 \clef bass d4\sustainOff fis fis |
  d4 fis2 |
  \set Staff.midiMaximumVolume = #0.99 <e b>2.\mf |
  a2. |
  <e gis>2. |
  \set Staff.midiMaximumVolume = #0.76 \clef treble gis4-\accent \mp\sustainOn \set Score.tempoWholesPerMinute = #15000/400 <c' e'> \set Score.tempoWholesPerMinute = #12000/400 <c' e'> |

  % m. 65
  \set Staff.midiMaximumVolume = #0.56 a4\p\sustainOff\sustainOn <c' e'> <c' e'> |
  a4-\accent \sustainOff\sustainOn <c' e'> <c' e'> |
  gis4\sustainOff\sustainOn <c' e'> <c' e'> |
  gis4-\accent \sustainOff\sustainOn <c' e'> <c' e'> |
  \set Staff.midiMaximumVolume = #0.74 \clef bass f4\mp\sustainOff\sustainOn <a c'> <a c'> |
  f4-\accent \sustainOff\sustainOn <a c'> <a c'> |
  \set Staff.midiMaximumVolume = #0.56 \clef treble gis4\p\sustainOff\sustainOn <d' f'> <d' f'> |
  gis4\sustainOff\sustainOn <d' f'> <d' f'> |

  % m. 73
  a4\sustainOff\sustainOn <c' e'> <c' e'> |
  a4-\accent \sustainOff\sustainOn <c' e'> <c' e'> |
  gis4\sustainOff\sustainOn <c' e'> <c' e'> |
  gis4\sustainOff\sustainOn <b f'> <b f'> |
  \set Staff.midiMaximumVolume = #0.74 \clef bass f4\sustainOff\sustainOn <a c'> <a c'> |
  f4\sustainOff\sustainOn \set Score.tempoWholesPerMinute = #13953/400 <a c'> \set Score.tempoWholesPerMinute = #10345/400 <a c'> |
  \set Staff.midiMaximumVolume = #0.85 g,4\mp\sustainOff\sustainOn \set Score.tempoWholesPerMinute = #13636/400 d \set Score.tempoWholesPerMinute = #9231/400 g |
  <b d'>2. |

  % m. 81
  R2.\sustainOff |
}

\score {
  \new PianoStaff <<
    \new Staff = "RH" \with { midiInstrument = "acoustic grand" midiMinimumVolume = #0.12 midiMaximumVolume = #1.0 } { \upper }
    \new Staff = "LH" \with { midiInstrument = "acoustic grand" midiMinimumVolume = #0.03 midiMaximumVolume = #0.56 } { \lower }
  >>
  \layout { indent = 0 \context { \Staff \omit SustainPedal \omit PianoPedalBracket } }
  \midi { }
}
