\version "2.26.0"
\header { title = "Paper Boats" tagline = ##f }
\paper { indent = 0 ragged-last = ##f page-breaking = #ly:one-page-breaking }
\score {
  \new PianoStaff <<
    \new Staff = "right" {
      \clef treble \key c \major \time 3/4
      \tempo 4 = 96
      e'4\mp g'8 a' g'4 | d'4 e'8 f' e'4 | c'4 e'8 g' a'4 | g'2. | \break
      a'4 c''8 b' a'4 | g'4 e'8 d' c'4 | d'4 f'8 e' d'4 | c'2. \bar "|."
    }
    \new Staff = "left" {
      \clef bass \key c \major \time 3/4
      c4\p <e g> <e g> | b, <d g> <d g> | a, <c e> <c e> | e <g c'> <g c'> |
      f <a c'> <a c'> | c <e g> <e g> | g, <b, f> <b, f> | c2. |
    }
  >>
  \layout { }
  \midi { }
}
