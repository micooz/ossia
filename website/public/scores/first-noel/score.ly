\version "2.26.0"
% The First Nowell, Christmas Carols (1922), melody transposed C to G
% https://www.gutenberg.org/files/72492/72492-h/images/firstnowell.jpg
\header {
  title = "第一个圣诞"
  subtitle = "The First Noel"
  composer = "Traditional"
  arranger = "Arranger: Ossia"
  copyright = "Engraved with Ossia · https://ossia.apporz.com"
  tagline = ##f
}
#(set-global-staff-size 20)
\paper {
  #(set-paper-size "a4")
  indent = 0\mm
  top-margin = 13\mm
  bottom-margin = 13\mm
  left-margin = 16\mm
  right-margin = 16\mm
  ragged-last = ##f
  ragged-last-bottom = ##f
  markup-system-spacing.basic-distance = #12
}
melody = {
  \tempo "Cantabile" 4 = 94
  b8\2\mf a\3 |
  g4.\3 a8\3 b\2 c'\2 | d'2\2 e'8\1 fis'\1 | g'4\1 fis'\1 e'\1 | \break  d'2\2 e'8\1 fis'\1 |
  g'4\1 fis'\1 e'\1 | d'4\2 e'\1 fis'\1 | \break  g'4\1 d'\2 c'\2 | b4\2 r4 a8\3 g\3 |
  g4.\3 a8\3 b\2 c'\2 | \break  d'2\2 e'8\1 fis'\1 | g'4\1 fis'\1 e'\1 | d'2\2 e'8\1 fis'\1 | \pageBreak 
  g'4\1 fis'\1 e'\1 | d'4\2 e'\1 fis'\1 | g'4\1 d'\2 c'\2 | \break  b2\2 b8\2\mf a\3 |
  g4.\3 a8\3 b\2 c'\2 | d'2\2 g'8\1 fis'\1 | \break  e'2\1 e'4\1 | d'2.\2 |
  g'4\1 fis'\1 e'\1 | \break  d'4\2 e'\1 fis'\1 | g'4\1 d'\2 c'\2 | b2\2\fermata \bar "|."
}
accomp = {
  r4 |
  g,8\6\p d\4 b,\5 d\4 g,\6 d\4 | b,8\5 d\4 g\3 d\4 b,\5 d\4 |
  e,8\6 b,\5 g\3 b,\5 c\5 g\3 | g,8\6 d\4 b,\5 g\3 d\4 a\3 |
  e,8\6 b,\5 d\4 a\3 c\5 g\3 | b,8\5 g\3 c\5 g\3 d\4 a\3 |
  e,8\6 b\2 b,\5 g\3 d\4 a\3 | g,8\6 d\4 g\3 d\4 fis,\6 d\4 |
  e,8\6 b,\5 e\4 d\4 c\5 e\4 | g,8\6 d\4 g\3 b,\5 d\4 a\3 |
  <e,\6 b\2>4 <d\4 a\3> <c\5 g\3> | <b,\5 g\3>4 d8\4 g\3 <a,\5 c'\2> <d\4 a\3> |
  c8\5 g\3 b,\5 g\3 a,\5 c'\2 | g,8\6 g\3 c\5 g\3 d\4 a\3 |
  e,8\6 b\2 g,\6 g\3 d\4 a\3 | g,8\6 d\4 g\3 d\4 g,\6 fis,\6 |
  e,8\6 b,\5 e\4 d\4 c\5 e\4 | b,8\5 g\3 d\4 g\3 e,\6 b,\5 |
  c8\5 e\4 g\3 c'\2 a,\5 c'\2 | b,8\5 d\4 g\3 d\4 <d\4 a\3>4 |
  <e,\6 b\2>8 g\3 <d\4 a\3> d\4 <c\5 g\3> e\4 |
  <b,\5 g\3>8 d\4 <c\5 g\3> e\4 <d\4 a\3> d\4 |
  e,8\6 b\2 g,\6 g\3 d\4 a\3 | <g,\6 d\4 g\3>2\fermata
}
tune = {
  \key g \major \time 3/4 \partial 4
  << { \melody } \\ { \accomp } >>
}
\score {
  \new StaffGroup <<
    \new Staff { \clef "treble_8" \tune }
    \new TabStaff { \tune }
  >>
  \layout { \context { \Voice \omit StringNumber } }
}
\score {
  \new Staff \with { midiInstrument = "acoustic guitar (nylon)" } { \tune }
  \midi { }
}
