\version "2.26.0"
notes = \relative c' {
  \time 4/4
  \afterGrace 15/16 c4 { d16 } s1*3/4 |
  f1 |
}
\score { \new Staff \notes \layout {} \midi {} }
