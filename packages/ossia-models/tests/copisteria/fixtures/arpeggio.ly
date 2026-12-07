\version "2.26.0"
\paper { ragged-last = ##f }
\score {
  \new PianoStaff <<
    \new Staff \relative c'' { \time 4/4 \repeat unfold 4 { <c e g>1\arpeggio <d f a>1\arpeggio <e g b>1\arpeggio <f a c>1\arpeggio \break } }
    \new Staff \relative c { \clef bass \repeat unfold 4 { <c g'>1 <d a'>1 <e b'>1 <f c'>1 } }
  >>
  \layout {}
  \midi {}
}
