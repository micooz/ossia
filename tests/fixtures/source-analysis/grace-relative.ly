\version "2.26.0"
notes = \relative c'' {
  \time 4/4
  c4 \slashedGrace { g,16 } c4 \grace { g,16 } c4 \acciaccatura { g,16 } c4 |
  \appoggiatura { g,16 } c4 \afterGrace c4 { g,16 } c4 c4 |
}
\score { \new Staff \notes \layout {} \midi {} }
