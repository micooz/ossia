\version "2.26.0"
\score {
  \new Staff {
    \key c \major
    \time 4/4
    \compressEmptyMeasures
    c'4 d' e' f' |
    \time 3/8
    R4. |
    \time 4/4
    R1*4 |
    g'4 a' b' c'' |
    R1*2-\fermata |
    c''1 \bar "|."
  }
  \layout { }
  \midi { }
}
