\version "2.26.0"
notes = \relative c' {
  \time 4/4
  c4 \slashedGrace { g16 } c4 \tuplet 3/2 { d8 e f } s1*1/4 |
  g2 \grace { f16 e } a2 |
}
\score { \new Staff \notes \layout {} \midi {} }
