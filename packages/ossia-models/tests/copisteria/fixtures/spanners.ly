\version "2.26.0"
\paper { ragged-last = ##f }
\score { \new PianoStaff <<
 \new Staff \relative c'' { \time 4/4 \repeat unfold 4 { \ottava #1 c4 d e f | g a b c | \ottava #0 d, e f g | a b c d \break } }
 \new Staff \relative c { \clef bass \repeat unfold 4 { c1\sustainOn | g | c\sustainOff | g } }
 >> \layout {} \midi {} }
