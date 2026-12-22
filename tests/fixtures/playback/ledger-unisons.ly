\version "2.26.0"

upper = \relative c'' {
  c1 | b'1 ~ | b4 a g f | \break
  d2 e | f1 | g1 | \break
  d,2 e ~ | e2 f | g1 |
}
lower = \relative c {
  c1 | g'1 | a1 |
  bis,,2 e | dis1 | cis4 cis8 dis e4 fis |
  c''2 e | a,1 | g1 |
}

\score {
  \new PianoStaff <<
    \context Staff = "upper" { \upper }
    \context Staff = "lower" { \clef bass \lower }
  >>
  \layout { }
  \midi { \tempo 4 = 120 }
}
