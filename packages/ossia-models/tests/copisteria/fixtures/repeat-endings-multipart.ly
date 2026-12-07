\version "2.24.0"
\paper { tagline = ##f }
upper = \relative c' {
  \time 4/4
  \repeat volta 2 { c4 d e f | g4 a b c }
  \alternative { { d,4 e f g | a4 b c d } { c4 b a g | f4 e d c } }
}
lower = \relative c' {
  \time 4/4
  \repeat volta 2 { c1 | d1 }
  \alternative { { e1 | f1 } { g1 | c,1 } }
}
\score {
  \new StaffGroup <<
    \new Staff \with { instrumentName = "Flute" } \upper
    \new Staff \with { instrumentName = "Oboe" } \lower
  >>
  \layout { }
}
