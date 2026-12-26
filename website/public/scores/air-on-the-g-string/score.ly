\version "2.27.6"
% J. S. Bach, Orchestral Suite No. 3 in D major, BWV 1068, II. Air.
% Bach-Gesellschaft Ausgabe XXXI (1), ed. Alfred Doerffel, 1885, pp. 54-55.
% https://imslp.org/wiki/Special:ImagefromIndex/01468
% New reduction for one guitar, in the original key. The first violin is
% lowered an octave. The bass folds octave leaps and borrows inner voices.
% Standard tuning, strings 6 to 1: E A D G B E. Tempo and dynamics editorial.
\header {
  title = "G 弦上的咏叹调"
  subtitle = "Air · BWV 1068, II"
  composer = "Johann Sebastian Bach"
  arranger = "Solo guitar · Ossia"
  copyright = "Bach-Gesellschaft XXXI (1885), pp. 54–55 · Engraved with Ossia"
  tagline = ##f
}
#(set-global-staff-size 18)
\paper {
  #(set-paper-size "a4")
  indent = 0
  top-margin = 12\mm
  bottom-margin = 17\mm
  left-margin = 14\mm
  right-margin = 14\mm
  ragged-last = ##f
  ragged-last-bottom = ##f
}
upper = {
  \tempo "Cantabile" 4 = 54
  \repeat volta 2 {
    fis'1\1^\mp~ |
    fis'8\1 b'16\1 g'\1 e'\1 d'\2 cis'\2 d'\2 cis'4\2 b8\2( a\3) | \break
    a'2\1~ a'16\1 fis'\2 c'\2 b\2 c'\2 dis'\2 e'\1 c'\2 |
    g'2\1~ g'16\1 e'\1 b\2 a\3 b\2 cis'\2 d'\2 b\2 | \break
    fis'4.\1 gis'16\1( a'\1) d'8\2 d'32\2 e'\1 fis'16\1~ fis'\1 e'\1 e'\1( d'\2) |
    \alternative {
      \volta 1 { cis'16\2 b\2 b32\2 cis'\2 d'16\2~ d'8\2 cis'16\2 b\2 a2\3 | }
      \volta 2 { cis'16\2 b\2 b32\2 cis'\2 d'16\2~ d'8\2 cis'16\2 b\2 a2\3 | }
    }
  } \break
  \repeat volta 2 {
    cis'4\2^\p~ cis'16\2 d'32\2 cis'\2 b\2 cis'\2 a16\3 a'4.\1 c'8\2 |
    b8\2 b'\1~ b'16\1 a'\1 g'\1 fis'\1 g'4\1~ g'32\1 fis'\1 e'\1 d'\2 cis'16\2 b\2 | \pageBreak
    ais16\3 b\2 cis'8\2~ cis'16\2 d'\2 e'8\1 e'16\1 fis'\1 g'8\1~ g'\1 fis'\1 |
    e'16\1 d'\2 cis'\2 b\2 cis'16\2 d'32\2 e'\1 d'8\2 b2\2 | \break
    d'4\2^\mf~ d'16\2 fis'\1 e'\1 d'\2 b'4\1 b'8\1 a'16\1 gis'\1 |
    e'16\1 a'\1 a8\3 b8.\2 cis'32\2 d'\2 cis'8.\2 b16\2 a4\3 | \break
    d'4.\2 fis'16\1( e'\1) e'4.\1 g'16\1( fis'\1) |
    fis'4.\1 a'16\1( g'\1) g'2\1 | \break
    a4\3~ a16\3 cis'\2 e'\1 g'\1 g'\1 e'\1 fis'8\1~ fis'\1 fis'16\1 g'32\1 a'\1 |
    d'4\2~ d'16\2 fis'\1 a'\1 c''\1 b'4.\1 d'8\2 | \break
    cis'16\2^\mp e'\1 g'4\1 b8\2 a\3 e'16\1 fis'32\1 g'\1 g'16\1 fis'8\1 e'16\1 |
    d'32\2 cis'\2 b8\2 cis'16\2 d'8\2 cis'16\2\trill d'\2 d'2\2\fermata |
  }
}
lower = {
  \repeat volta 2 {
    <d\4 a\3>8\p a,\5 cis\5 a,\5 b,\5 d\4 a,\5 fis,\6 |
    g,8\6 d\4 gis,\6 e\4 a,\5 e\4 a,\5 g,\6 |
    fis,8\6 d\4 e,\6 e\4 dis\5 b,\5 b,\5 fis,\6 |
    e,8\6 b,\5 d\4 g,\6 cis\5 a,\5 d\4 a,\5 |
    d8\4 a,\5 cis\5 e\4 b,\5 fis\4 gis,\6 e\4 |
    \alternative {
      \volta 1 { a,8\5 e\4 a,\5 e,\6 fis,\6 g,\6 a,\5 cis\5 | }
      \volta 2 { a,8\5 e\4 a,\5 e,\6 a,2\5 | }
    }
  }
  \repeat volta 2 {
    a,8\5 e\4 g,\6 e\4 fis,4\6 e,8\6 e\4 |
    dis8\4 dis\5 fis\4 b,\5 e,\6 b,\5 e\4 d\4 |
    cis8\5 a,\5 g,\6 b,\5 ais,\5 b,\5 cis\5 ais,\5 |
    b,8\5 g\3 e\4 fis\4 b,\5 e\4 d\4 a,\5 |
    gis,8\6 e\4 fis,\6 d\4 e,4\6 d\4 |
    a,8\5 cis\5 d\4 e\4 a,\5 d\4 c\5 g,\6 |
    fis,8\6 d\4 g\3 g,\6 gis,\6 e\4 a,\5 e\4 |
    ais,8\5 d\4 b,\5 d\4 e,\6 e\4 e\4 d\4 |
    cis8\5 e\4 a,\5 e\4 d\4 d\4 c\5 a,\5 |
    b,8\5 g,\6 a,\5 d\4 g4\4 fis8\4 d\4 |
    e,8\6 e\4 d\4 b,\5 cis\5 a,\5 d\4 g\3 |
    a,8\5 g,\6 a,\5 a,\5 <d\4 a\3>2 |
  }
}
music = {
  \key d \major \time 4/4
  << { \upper } \\ { \lower } >>
}
\score {
  \new StaffGroup <<
    \new Staff { \clef "treble_8" \music }
    \new TabStaff { \music }
  >>
  \layout { \context { \Voice \omit StringNumber } }
}
\score {
  \new Staff \with { midiInstrument = "acoustic guitar (nylon)" } { \unfoldRepeats \music }
  \midi { }
}
