\version "2.24.0"
\paper { tagline = ##f }
\score {
  \new Staff \relative c' {
    \time 4/4
    \repeat volta 2 { c4 d e f | g4 a b c }
    \alternative {
      { d,4 e f g | a4 b c d \pageBreak }
      { c4 b a g | f4 e d c }
    }
  }
  \layout { }
}
