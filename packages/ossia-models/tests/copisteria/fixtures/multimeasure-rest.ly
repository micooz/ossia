\version "2.24.0"
\paper { tagline = ##f }
\score {
  \new Staff \relative c' {
    \time 4/4
    c4 d e f |
    \compressMMRests { R1*8 }
    g4 a b c |
  }
  \layout { }
}
