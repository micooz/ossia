\version "2.26.0"
#(set-global-staff-size 16.5)
\header {
 title = "成都"
 subtitle = "吉他弹唱谱  ·  C 调指法"
 composer = "演唱：赵雷"
 arranger = "Arranger: Ossia"
 piece = "1 = D     Capo 2"
 copyright = "Engraved with Ossia · https://ossia.apporz.com"
 tagline = ##f
}
\paper {
 indent = 0
 top-margin = 7\mm
 last-bottom-spacing.minimum-distance = #10
 bottom-margin = 12\mm
 system-system-spacing.basic-distance = #27
 system-system-spacing.minimum-distance = #23
 markup-system-spacing.padding = #3
}
tabPart = {
 \time 6/8
 \tempo 4 = 90
 \transposition d'
 \tabFullNotation
 \stemDown
 \slurUp
 \override TextScript.staff-padding = #3
 \override TextScript.padding = #1.6
 \override Score.MetronomeMark.padding = #2
 \override Beam.positions = #'(-5 . -5)
 \override Stem.length = #6
 \override TabNoteHead.font-size = #1
 \override TextScript.self-alignment-X = #CENTER
 \arpeggioArrowUp
  <c\5 g'\1>4^\markup \center-column { \small \bold "CM7" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;o;o;" } g8\3 <c\5 g'\1>8 e'8\1 g'8\1 |
  <a,\5 a'\1>4^\markup \center-column { \small \bold "Am" \override #'(size . 0.75) \fret-diagram-terse "x;o;2;2;1;o;" } a'8\1 \grace { d'32\2 } e'4\2 d'8\2 |
  <f\4 c'\2>8^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } g16\3( a16\3) c'8\2 d'8\2 e'8\1 d'8\2 |
  <c\5 e'\1>4^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } g8\3 d'8\2( c'8\2) g8\3 |
  <c\5 g'\1>4^\markup \center-column { \small \bold "CM7" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;o;o;" } g8\3 <c\5 g'\1>8 e'8\1 g'8\1 | \break
  <a,\5 a'\1>4^\markup \center-column { \small \bold "Am" \override #'(size . 0.75) \fret-diagram-terse "x;o;2;2;1;o;" } a'8\1 \grace { d'32\2 } e'4\2 d'32\2( e'32\2 d'16\2) |
  <f\4 c'\2>8^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } g16\3( a16\3) c'8\2 d'8\2^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;o;3;" } e'8\1 d'8\2 |
  <c\5 g\3 c'\2>4.^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } <c\5 d\4 g\3 d'\2 g'\1>8\arpeggio^\markup \center-column { \small \bold "Csus2" \override #'(size . 0.75) \fret-diagram-terse "x;3;o;o;3;3;" } e'8\1 d'8\2 |
  <c\5 c'\2>4.^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } g4.\3 |
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 | \break
  e,8\6^\markup \center-column { \small \bold "Em" \override #'(size . 0.75) \fret-diagram-terse "o;2;2;o;o;o;" } e8\4 g8\3 b8\2 g8\3 e8\4 |
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 c'8\2 a8\3 f8\4 |
  g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;o;3;" } g8\3 b8\2 g'8\1 b8\2 g8\3 |
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 |
  e,8\6^\markup \center-column { \small \bold "Em" \override #'(size . 0.75) \fret-diagram-terse "o;2;2;o;o;o;" } e8\4 g8\3 b8\2 g8\3 e8\4 | \break
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 c'8\2 a8\3 f8\4 |
  g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;o;3;" } g8\3 b8\2 g'8\1 b8\2 g8\3 |
  e,8\6^\markup \center-column { \small \bold "Em" \override #'(size . 0.75) \fret-diagram-terse "o;2;2;o;o;o;" } e8\4 g8\3 b8\2 g8\3 e8\4 |
  a,8\5^\markup \center-column { \small \bold "Am" \override #'(size . 0.75) \fret-diagram-terse "x;o;2;2;1;o;" } e8\4 a8\3 c'8\2 a8\3 e8\4 |
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;3;3;" } g8\3 d'8\2 | \pageBreak
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 |
  e,8\6^\markup \center-column { \small \bold "Em" \override #'(size . 0.75) \fret-diagram-terse "o;2;2;o;o;o;" } e8\4 g8\3 b8\2 g8\3 e8\4 |
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 c'8\2 a8\3 f8\4 |
  g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;o;3;" } g8\3 b8\2 g'8\1 b8\2 g8\3 |
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 g'8\1 e'8\1 c'16\2( d'16\2) | \break
  c'4.\2^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } \deadNote <c\5 e\4 g\3 c'\2>4.-. |
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 |
  e,8\6^\markup \center-column { \small \bold "Em" \override #'(size . 0.75) \fret-diagram-terse "o;2;2;o;o;o;" } e8\4 g8\3 b8\2 g8\3 e8\4 |
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 c'8\2 a8\3 f8\4 |
  g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;o;3;" } g8\3 b8\2 g'8\1 b8\2 g8\3 | \break
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 |
  e,8\6^\markup \center-column { \small \bold "Em" \override #'(size . 0.75) \fret-diagram-terse "o;2;2;o;o;o;" } e8\4 g8\3 b8\2 g8\3 e8\4 |
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 c'8\2 a8\3 f8\4 |
  g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;o;3;" } g8\3 b8\2 g'8\1 b8\2 g8\3 |
  e,8\6^\markup \center-column { \small \bold "Em" \override #'(size . 0.75) \fret-diagram-terse "o;2;2;o;o;o;" } e8\4 g8\3 b8\2 g8\3 e8\4 | \break
  a,8\5^\markup \center-column { \small \bold "Am" \override #'(size . 0.75) \fret-diagram-terse "x;o;2;2;1;o;" } e8\4 a8\3 c'8\2 a8\3 e8\4 |
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;3;3;" } g8\3 d'8\2 |
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 |
  e,8\6^\markup \center-column { \small \bold "Em" \override #'(size . 0.75) \fret-diagram-terse "o;2;2;o;o;o;" } e8\4 g8\3 b8\2 g8\3 e8\4 |
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;3;3;" } g8\3 d'8\2 | \pageBreak
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 |
  ais8\3^\markup \center-column { \small \bold "C7" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;3;1;o;" } e8\4 ais8\3 e'8\1 c'8\2 ais8\3 |
  e,8\6^\markup \center-column { \small \bold "Em" \override #'(size . 0.75) \fret-diagram-terse "o;2;2;o;o;o;" } e8\4 g8\3 b8\2 g8\3 e8\4 |
  a,8\5^\markup \center-column { \small \bold "Am" \override #'(size . 0.75) \fret-diagram-terse "x;o;2;2;1;o;" } e8\4 a8\3 c'8\2 a8\3 e8\4 |
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;3;3;" } g8\3 d'8\2 | \break
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 |
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 |
  a,8\5^\markup \center-column { \small \bold "Am" \override #'(size . 0.75) \fret-diagram-terse "x;o;2;2;1;o;" } e8\4 a8\3 c'8\2 a8\3 e8\4 |
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;3;3;" } g8\3 d'8\2 |
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 | \break
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;3;3;" } g8\3 d'8\2 |
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 |
  f8\4^\markup \center-column { \small \bold "FM7" \override #'(size . 0.75) \fret-diagram-terse "x;x;3;2;1;o;" } a8\3 c'8\2 g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;3;3;" } g8\3 d'8\2 |
  c8\5^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } e8\4 g8\3 c'8\2 g8\3 e8\4 |
  d8\4^\markup \center-column { \small \bold "Dm" \override #'(size . 0.75) \fret-diagram-terse "x;x;o;2;3;1;" } a8\3 d'8\2 f'8\1 d'8\2 a8\3 | \break
  d8\4^\markup \center-column { \small \bold "Dm" \override #'(size . 0.75) \fret-diagram-terse "x;x;o;2;3;1;" } a8\3 d'8\2 f'8\1 d'8\2 a8\3 |
  d8\4^\markup \center-column { \small \bold "Dm" \override #'(size . 0.75) \fret-diagram-terse "x;x;o;2;3;1;" } a8\3 d'8\2 d'8\2 a8\3 d8\4 |
  g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;o;3;" } g8\3 b8\2 g'8\1 b8\2 g8\3 |
  g,8\6^\markup \center-column { \small \bold "G" \override #'(size . 0.75) \fret-diagram-terse "3;2;o;o;o;3;" } g8\3 b8\2 g'8\1 b8\2 g8\3 |
  <c\5 e\4 g\3 c'\2 e'\1>2.\arpeggio^\markup \center-column { \small \bold "C" \override #'(size . 0.75) \fret-diagram-terse "x;3;2;o;1;o;" } |
 \bar "|."
}
singPart = {
 \time 6/8
 \key d \major
 \omit Staff.Clef \omit Staff.StaffSymbol \omit Staff.KeySignature \omit Staff.TimeSignature
 \omit Stem \omit Beam \omit Flag \omit Dots \omit Accidental
 \override NoteHead.no-ledgers = ##t
 \override NoteHead.stencil = #ly:text-interface::print
 \override NoteHead.Y-offset = #0
 \override Rest.stencil = #ly:text-interface::print
 \override Rest.Y-offset = #0
 \override Tie.direction = #UP
 \override Tie.extra-offset = #'(0 . 1.95)
 \override Slur.direction = #UP
 \override Staff.BarLine.bar-extent = #'(-1.5 . 1.5)
 \override NoteHead.font-size = #1
 \override Rest.font-size = #1
  \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 |
  \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 |
  \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 |
  \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 |
  \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 |
  \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 |
  \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 |
  \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 |
  \once \override Rest.text = \markup \bold "0 ·" r4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \combine \underline "5" \translate #'(0.55 . -1.35) "·" a8 |
  \once \override NoteHead.text = \markup \bold "1" d'4~ \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold "3" fis'4~ \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \combine \underline "6" \translate #'(0.55 . -1.35) "·" b8 |
  \once \override NoteHead.text = \markup \bold "1" d'4~ \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \combine \underline "6" \translate #'(0.55 . -1.35) "·" b8 |
  \once \override NoteHead.text = \markup \bold \combine "5 ·" \translate #'(0.55 . -1.35) "·" a4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \combine \underline "5" \translate #'(0.55 . -1.35) "·" a8 |
  \once \override NoteHead.text = \markup \bold "1" d'4~ \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold \underline "6" b'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold "5" a'4~ \once \override NoteHead.text = \markup \bold \underline "5" a'8 \grace { \once \override NoteHead.text = \markup \tiny \underline "2" e'32 } \once \override NoteHead.text = \markup \bold \underline "3" fis'8^. |
  \once \override NoteHead.text = \markup \bold "1" d'4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 |
  \once \override NoteHead.text = \markup \bold \underline "3" fis'8( \once \override NoteHead.text = \markup \bold "2 ·" e'4.) \once \override Rest.text = \markup \bold \underline "0" r8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold "5" a'4~ \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8~ \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold \underline "6" b'8 \once \override NoteHead.text = \markup \bold \combine \underline "1" \translate #'(0.55 . 1.4) "·" d''8 \once \override NoteHead.text = \markup \bold "6" b'4~ \once \override NoteHead.text = \markup \bold \underline "6" b'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold "2" e'4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold "3 ·" fis'4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold "5" a'4 \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold "1" d'4~ \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \combine \underline "6" \translate #'(0.55 . -1.35) "·" b8 |
  \once \override NoteHead.text = \markup \bold "2" e'4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8~ \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 |
  \once \override NoteHead.text = \markup \bold "1 –" d'2 \once \override Rest.text = \markup \bold "0" r4 |
  \once \override Rest.text = \markup \bold "0 ·" r4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \combine \underline "5" \translate #'(0.55 . -1.35) "·" a8 |
  \once \override NoteHead.text = \markup \bold "1" d'4~ \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold "3" fis'4~ \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \underline "6" b'8 |
  \once \override NoteHead.text = \markup \bold \combine "1" \translate #'(-0.9 . -1.9) "♯5̣" <\tweak transparent ##t ais d'>4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \combine \underline "6" \translate #'(0.55 . -1.35) "·" b8 |
  \once \override NoteHead.text = \markup \bold \combine "5 ·" \translate #'(0.55 . -1.35) "·" a4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \combine \underline "5" \translate #'(0.55 . -1.35) "·" a8 |
  \once \override NoteHead.text = \markup \bold "1" d'4~ \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold \underline "6" b'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold "5" a'4~ \once \override NoteHead.text = \markup \bold \underline "5" a'8 \grace { \once \override NoteHead.text = \markup \tiny \underline "2" e'32 } \once \override NoteHead.text = \markup \bold \underline "3" fis'8^. |
  \once \override NoteHead.text = \markup \bold "1" d'4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 |
  \once \override NoteHead.text = \markup \bold \underline "3" fis'8( \once \override NoteHead.text = \markup \bold "2 ·" e'4.) \once \override Rest.text = \markup \bold \underline "0" r8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold "5" a'4 \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 |
  \once \override NoteHead.text = \markup \bold "6" b'4 \once \override NoteHead.text = \markup \bold \combine \underline "1" \translate #'(0.55 . 1.4) "·" d''8 \once \override NoteHead.text = \markup \bold \underline "6" b'8~ \once \override NoteHead.text = \markup \bold \underline "6" b'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold "2" e'4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 |
  \once \override NoteHead.text = \markup \bold "3 ·" fis'4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold "5" a'4 \once \override Rest.text = \markup \bold "0 ·" r4. \once \override NoteHead.text = \markup \bold \underline \underline "3" fis'16 \once \override NoteHead.text = \markup \bold \underline \underline "2" e'16 |
  \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold "1" d'4 \once \override NoteHead.text = \markup \bold \underline "2" e'8 |
  \once \override NoteHead.text = \markup \bold "1 – –" d'2. |
  \once \override Rest.text = \markup \bold "0 ·" r4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold "5" a'4 \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 |
  \once \override NoteHead.text = \markup \bold "6" b'4 \once \override NoteHead.text = \markup \bold \underline "6" b'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8~ \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 |
  \once \override NoteHead.text = \markup \bold "1" d'4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 |
  \once \override NoteHead.text = \markup \bold "3 ·" fis'4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold "5" a'4~ \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 |
  \once \override NoteHead.text = \markup \bold "6" b'4 \once \override NoteHead.text = \markup \bold \underline "6" b'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8~ \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 |
  \once \override NoteHead.text = \markup \bold "1" d'4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8~ \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 |
  \once \override NoteHead.text = \markup \bold "1 ·" d'4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \combine \underline \underline "6" \translate #'(0.55 . -1.35) "·" b16 \once \override NoteHead.text = \markup \bold \combine \underline \underline "6" \translate #'(0.55 . -1.35) "·" b16 |
  \once \override NoteHead.text = \markup \bold "1" d'4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 |
  \once \override NoteHead.text = \markup \bold "3 ·" fis'4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \underline \underline "3" fis'16 \once \override NoteHead.text = \markup \bold \underline \underline "5" a'16 |
  \once \override NoteHead.text = \markup \bold "6" b'4 \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "6" b'8 \once \override NoteHead.text = \markup \bold \underline "5" a'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 |
  \once \override NoteHead.text = \markup \bold "3 ·" fis'4. \once \override Rest.text = \markup \bold "0" r4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 |
  \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "1" d'8 \once \override NoteHead.text = \markup \bold \combine \underline "6" \translate #'(0.55 . -1.35) "·" b8 |
  \once \override NoteHead.text = \markup \bold "2" e'4 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold "2" e'4 \once \override NoteHead.text = \markup \bold \underline "1" d'8 |
  \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "2" e'8 \once \override NoteHead.text = \markup \bold \underline "3" fis'8 \once \override NoteHead.text = \markup \bold \combine \underline "6" \translate #'(0.55 . -1.35) "·" b8 |
  \once \override NoteHead.text = \markup \bold "5 – –" a'2.~ |
  \once \override NoteHead.text = \markup \bold "5 – –" a'2. |
  \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 \once \override Rest.text = \markup \bold \underline "0" r8 |
 \bar "|."
}
words = \lyricmode {
 让 我 掉 下 眼 泪 的 不 止 昨 夜 的 酒 让 我 依 依 不 舍 的 不 止 你 的 温 柔 一 路 还 要 走 多 久 你 攥 着 我 的 手 让 我 感 到 为 难 的 是 挣 扎 的 自 由 分 别 总 是 在 九 月 回 忆 是 思 念 的 愁 深 秋 嫩 绿 的 垂 柳 亲 吻 着 我 额 头 在 那 座 阴 雨 的 小 城 里 我 从 未 忘 记 你 成 都 带 不 走 的 只 有 你 和 我 在 成 都 的 街 头 走 一 走 \skip 1 喔 \skip 1 哦 直 到 所 有 的 灯 都 熄 灭 了 也 不 停 留 你 会 挽 着 我 的 衣 袖 我 会 把 手 揣 进 裤 兜 走 到 玉 林 路 的 \skip 1 尽 头 坐 在 小 酒 馆 的 门 口
}
\score {
 <<
 \new TabStaff \with {
   \override VerticalAxisGroup.staff-staff-spacing = #'((basic-distance . 15) (minimum-distance . 13) (padding . 3) (stretchability . 0))
   midiInstrument = "acoustic guitar (steel)" } { \tabPart }
 \new Staff \with { midiInstrument = "flute" }
   << \new Voice = "melody" { \singPart } >>
 \new Lyrics \lyricsto "melody" { \words }
 >>
 \layout { }
 \midi { }
}
