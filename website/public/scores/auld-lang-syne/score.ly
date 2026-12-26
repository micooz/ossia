\version "2.27.6"
% Auld Lang Syne as sung by Mr. Darley, G. Willig, Philadelphia (before 1820).
% Library of Congress, LCCN 2014568236. Vocal melody and first verse.
% https://www.loc.gov/item/2014568236/
% Transposed from F to G, with simplified ornaments, doubled note values
% and a new fingerpicked guitar accompaniment.
\header {
  title = "友谊地久天长"
  subtitle = "Auld Lang Syne"
  composer = "Scottish traditional"
  poet = "Words: Robert Burns"
  copyright = "Engraved with Ossia · https://ossia.apporz.com"
  tagline = ##f
}
#(set-global-staff-size 19)
\paper {
  #(set-paper-size "a4")
  indent = 0
  top-margin = 12\mm
  bottom-margin = 14\mm
  left-margin = 14\mm
  right-margin = 14\mm
  ragged-last-bottom = ##f
  system-system-spacing.minimum-distance = #18
}
tune = {
  \key g \major \time 4/4 \partial 4 \tempo 4 = 90
  d'4 | g'4. g'8 g'4 b' | a'4. g'8 a'4 b' |
  g'4. g'8 b'4 d'' | e''2. d''4 | \break
  g'4. g'8 g'4 b' | a'4. g'8 a'4 b' |
  e'4. e'8 d'4( e') | g'2. d''4 | \break
  g''8( e''4.) d''8( b'4.) | b'4. a'8 b'4 d'' |
  g''8( e''4.) d''8( b'4.) | d''2. g''4 | \break
  d''4. g'8 g'4 e' | a'4. g'8 a'4 b' |
  e'4( g') d'( e') | g'2. \bar "|."
}
verse = \lyricmode {
  Should auld ac -- quaint -- ance be for -- got,
  And nev -- er brought to mind?
  Should auld ac -- quaint -- ance be for -- got,
  And days of lang syne?
  For auld lang syne my dear, for auld lang syne,
  We'll tak' a cup o' kind -- ness yet, for auld lang syne.
}
harmonies = \chordmode {
  \partial 4 s4 g1 d:7 g c g d:7 a2:m d:7 g1
  c2 g e:m d:7 c g d1:7 g d:7 a2:m d:7 g2.
}
gee = { g,8\6 d\4 g\3 b\2 }
dee = { d8\4 a\3 c'\2 fis'\1 }
cee = { c8\5 e\4 g\3 e'\1 }
emin = { e,8\6 e\4 g\3 b\2 }
amin = { a,8\5 e\4 a\3 c'\2 }
guitar = {
  \time 4/4 \partial 4 r4
  \gee \gee | \dee \dee | \gee \gee | \cee \cee |
  \gee \gee | \dee \dee | \amin \dee | \gee \gee |
  \cee \gee | \emin \dee | \cee \gee | \dee \dee |
  \gee \gee | \dee \dee | \amin \dee | <g,\6 d\4 g\3 b\2 g'\1>2. \bar "|."
}
\score {
  <<
    \new ChordNames { \set chordChanges = ##t \harmonies }
    \new Staff \with { midiInstrument = "flute" } { \new Voice = "song" { \tune } }
    \new Lyrics \lyricsto "song" { \verse }
    \new TabStaff \with { midiInstrument = "acoustic guitar (steel)" } { \guitar }
  >>
  \layout { }
  \midi { }
}
