\version "2.26.0"
notes = \transpose c d \relative c' {
  \time 4/4
  <c e>4 \slashedGrace { <d f>16 } g4 \afterGrace a4 { <b d>16 } c4 |
}
\score { \new Staff \notes \layout {} \midi {} }
