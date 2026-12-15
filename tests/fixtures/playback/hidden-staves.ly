\version "2.26.0"
upper = {
  \time 4/4 \tempo 4 = 60
  c''1 | \break R1 | \break e''1 | \break R1 |
}
middle = {
  \time 4/4
  R1 | d'1 | R1 | f'1 |
}
lower = {
  \clef bass \time 4/4
  R1 | R1 | g2 a2 | b1 |
}
\score {
  \new StaffGroup <<
    \new Staff \upper
    \new Staff \middle
    \new Staff \lower
  >>
  \layout { \context { \Staff \RemoveEmptyStaves } }
  \midi { }
}
