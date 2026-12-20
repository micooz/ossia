\version "2.26.0"
\score {
  \new PianoStaff <<
    \new Staff = "upper" {
      \key c \major
      \time 4/4
      R1*2 |
      \compressEmptyMeasures
      R1*4 |
      << { g'4 a' b' c'' } \\ { R1 } >> |
      c''1 \bar "|."
    }
    \new Staff = "lower" {
      \clef bass
      \key c \major
      \time 4/4
      c4 d e f |
      g4 a b c' |
      \compressEmptyMeasures
      R1*4 |
      c1 |
      c1 \bar "|."
    }
  >>
  \layout { }
  \midi { }
}
