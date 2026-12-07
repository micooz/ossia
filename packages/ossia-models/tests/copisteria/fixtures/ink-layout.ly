\version "2.24.0"
\paper { indent = 0\mm }
\score { \new PianoStaff <<
\new Staff \relative c'' { \clef treble \key c \major \time 4/4 c4 d e f | g2 e | c8 d e f g a b c | d4 c b a \break g4 f e d | c2 r | e4 f g a | b2 c \break c4 b a g | f4 e d c | g'2 e | c1 }
\new Staff \relative c { \clef bass \key c \major \time 4/4 c2 g | c e | f4 g c,2 | g'4 f e d \break c2 g | c r | c4 d e f | g1 \break c,4 d e f | g f e d | g2 g, | c1 }
>> \layout { } \midi { } }
