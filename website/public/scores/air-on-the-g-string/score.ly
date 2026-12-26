\version "2.26.0"
#(set-global-staff-size 19)
\header {
  title = "G弦上的咏叹调"
  subtitle = "Aria Sul G"
  composer = "Johann Sebastian Bach"
  poet = "Performance: Peo Kindgren"
  arranger = "Arranger: Ossia"
  copyright = \markup \small \center-column {
    "Engraved with Ossia · https://ossia.apporz.com"
  }
  tagline = ##f
}
\paper {
  #(set-paper-size "a4")
  indent = 0
  top-margin = 12\mm
  bottom-margin = 12\mm
  left-margin = 13\mm
  right-margin = 13\mm
  ragged-last-bottom = ##f
}
\score {
  \new TabStaff \with {
    stringTunings = #guitar-tuning
    midiInstrument = "acoustic guitar (nylon)"
  } {
    \set TabStaff.tabFullNotation = ##t
    \revert TabStaff.TimeSignature.stencil
    \revert TabStaff.Stem.length
    \revert TabStaff.Stem.no-stem-extend
    \revert TabStaff.Flag.style
    \revert TabStaff.Stem.details
    \revert TabStaff.Stem.stencil
    \revert TabStaff.Flag.stencil
    \override TabStaff.Stem.stencil = #tabvoice::draw-double-stem-for-half-notes
    \override TabStaff.Stem.X-extent = #tabvoice::make-double-stem-width-for-half-notes
    \set TabStaff.autoBeaming = ##t
    \revert TabStaff.NoteColumn.ignore-collision
    \revert TabStaff.Beam.stencil
    \revert TabStaff.StemTremolo.stencil
    \revert TabStaff.Dots.stencil
    \revert TabStaff.Tie.stencil
    \revert TabStaff.RepeatTie.stencil
    \revert TabStaff.LaissezVibrerTie.stencil
    \revert TabStaff.Slur.control-points
    \revert TabStaff.PhrasingSlur.stencil
    \revert TabStaff.TupletBracket.stencil
    \revert TabStaff.TupletNumber.stencil
    \revert TabStaff.DynamicText.stencil
    \revert TabStaff.DynamicTextSpanner.stencil
    \revert TabStaff.DynamicTextSpanner.stencil
    \revert TabStaff.Hairpin.stencil
    \revert TabStaff.Rest.stencil
    \revert TabStaff.MultiMeasureRest.stencil
    \revert TabStaff.MultiMeasureRestNumber.stencil
    \override Beam.damping = #+inf.0
    \revert TabStaff.Arpeggio.stencil
    \revert TabStaff.TextScript.stencil
    \revert Arpeggio.X-extent
    \stemDown
    \numericTimeSignature
    \time 4/4
    \key c \major
    \override Arpeggio.arpeggio-direction = #UP
    \tempo 4 = 58 <c\5 g\3 c'\2 e'\1>4 c4\5 <b,\5 g\3 c'\2 e'\1>4 b,4\5 |
    <a,\5 a\3 c'\2 e'\1>4\arpeggio a,4\5 <g,\6 g\3 c'\2 e'\1>4\arpeggio g,4\6 |
    <f,\6 g\3 c'\2 e'\1>4\arpeggio <f,\6 a'\1>8 f'8\1 <fis,\6 d'\2>8 c'8\2 <fis,\6 b\2>8 c'8\2 |
    <g,\6 g\3 c'\2>8.\arpeggio b32\2 c'32\2 <g,\6 b\2>8 a8\3 <f,\6 g\3>4 f,8\6 g8\3 | \break
    <e,\6 g'\1>4\arpeggio <a,\5 bes\3>8 a8\3 <a,\5 bes\3>4 <d\4 g'\1>8 bes8\3 |
    <cis\5 a\3>8 e'8\1 <cis\5 bes\3>8 a8\3 <a,\5 d'\2>8 cis'8\2 <a,\5 g'\1>8 f'8\1 |
    <d\4 a\3 d'\2 f'\1>4\arpeggio d8\4 c'8\2 <c\5 a\3 c'\2>8 e'8\1 <c\5 f'\1>8 d'8\2 | \break
    <b,\5 g\3>8 d'8\2 <b,\5 a\3>8 g8\3 <g,\6 g\3 c'\2>8\arpeggio b8\2 <g,\6 f'\1>8 e'8\1 |
    <c\5 c'\2 e'\1>4\arpeggio c4\5 b,4\5 <b,\5 b\2 fis'\1>8\arpeggio g'8\1 |
    <a,\5 c'\2>4 <a,\5 c'\3>16 d'16\2 e'8\1 <fis,\6 e'\1>8 d'8\2 fis,8\6 c'8\2 | \break
    <g,\6 b\2>8 a8\3 <c\5 a\3>16 b16\2 c'8\2 <a\3 c'\2>8.\arpeggio b32\2 c'32\2 <d\4 b\2>8 a8\3 |
    \tempo 4 = 50 <g,\6 g\3>8 a,8\5 b,8\5 c8\5 d8\4 f8\4 e8\4 d8\4 |
    \tempo 4 = 58 <c\5 g\3 c'\2 e'\1>4 c4\5 <b,\5 g\3 c'\2 e'\1>4 b,4\5 | \break
    <a,\5 a\3 c'\2 e'\1>4\arpeggio a,4\5 <g,\6 g\3 c'\2 e'\1>4\arpeggio g,4\6 |
    <f,\6 g\3 c'\2 e'\1>4\arpeggio <f,\6 a'\1>8 f'8\1 <fis,\6 d'\2>8 c'8\2 <fis,\6 b\2>8 c'8\2 |
    <g,\6 g\3 c'\2>8.\arpeggio b32\2 c'32\2 <g,\6 b\2>8 a8\3 <f,\6 g\3>4 f,8\6 \tuplet 7/4 { g32\3( a32\3) b32\2( c'32\2 d'32\2) e'32\1( f'32\1) } | \break
    <e,\6 g'\1>4\arpeggio <a,\5 bes\3>8 a8\3 <a,\5 bes\3>4 <d\4 g'\1>8 bes8\3 |
    <cis\5 a\3>8 e'8\1 <cis\5 bes\3>8 a8\3 <a,\5 d'\2>8 cis'8\2 <a,\5 g'\1>8 f'8\1 |
    <d\4 a\3 d'\2 f'\1>4\arpeggio d8\4 c'8\2 <c\5 a\3 c'\2>8 e'8\1 <c\5 f'\1>8 d'8\2 | \break
    <b,\5 g\3>8 d'8\2 <b,\5 a\3>8 g8\3 <g,\6 g\3 c'\2>8\arpeggio b8\2 <g,\6 f'\1>8 e'8\1 |
    <c\5 c'\2 e'\1>4\arpeggio c4\5 b,4\5 <b,\5 b\2 fis'\1>8\arpeggio g'8\1 |
    <a,\5 c'\2>4 <a,\5 c'\3>16 d'16\2 e'8\1 <fis,\6 e'\1>8 d'8\2 fis,8\6 c'8\2 | \break
    <g,\6 b\2>8 a8\3 <c\5 a\3>16 b16\2 c'8\2 <d\4 a\3 c'\2>8.\arpeggio b32\2 c'32\2 <d\4 b\2>8 a8\3 |
    <g,\6 g\3>8 d4\4 d8\4 g,4\6 g,4\6 |
    <g,\6 d\4 g\3 b\2>4\arpeggio g,4\6 f,8\6 c'16\2 b16\2 \tuplet 3/2 { <f,\6 a\3>8 b8\2 g8\3 } | \break \pageBreak
    <e,\6 g'\1>8 a8\3 <d\4 bes\3>8 cis'8\2 d8\4 a8\3 bes8\3 f8\4 |
    <cis\5 e\4 a\3>4\arpeggio <a,\5 a'\1>8\arpeggio e'8\1 <a\3 cis'\2>8 g'8\1 <a,\5 f'\1>8 e'8\1 |
    <d\4 a\3 d'\2 e'\1>8\arpeggio f'8\1 d4\4 <c\5 a\3>16 e'16\1 d'16\2 c'16\2 b8\2 <c\5 a\3>8 | \break
    <b,\5 gis\3>8 a8\3 <b,\5 b\2>8\arpeggio e8\4 <a,\5 f\4>8 c'8\2 <a,\5 d'\2>8 f8\4 |
    <gis,\6 e\4>8 e'8\1 <e,\6 f'\1>8 c'8\2 <gis,\6 b\2>8 a8\3 e'4\1 |
    <a,\5 a\3 d'\2>8\arpeggio c'8\2 <f,\6 b\2>8 a8\3 <a,\5 b\2>8 c'16\2 d'16\2 <d\4 a\3 c'\2>8 b8\2 | \break
    <a,\5 a\3>4 a,4\5 g,4\6 g,4\6 |
    <fis,\6 d\4 a\3 c'\2>4\arpeggio fis,4\6 e,8\6 e'8\1 <g\4 d'\2>8 c'8\3 |
    <d\4 d'\3 fis'\2 a'\1>4\arpeggio d8\4 e8\4 <c\5 fis\4>8 g8\3 <c\5 a\3 g'\1>8\arpeggio fis'8\1 | \break
    <b,\5 e'\1>8 d'8\2 <b,\5 g'\1>8 g8\3 <c\5 e\4 a\3>4\arpeggio g8\3 b16\2( c'16\2) |
    <g,\6 g\3 c'\2>8.\arpeggio b32\2 c'32\2 <g,\6 b\2>8 a8\3 <f,\6 g\3 b\2>8\arpeggio b16\2( c'16\2 <f,\6 d'\2>16 c'16\2 b8\2) | \break
    <a,\5 c'\2>4 <c\5 d\4 a\3>8\arpeggio bes8\3 <f,\6 a\3>8 b8\2 <f,\6 g\3 c'\2 e'\1>8\arpeggio d'8\2 |
    <fis,\6 g\3 d'\2>4\arpeggio <fis,\6 c'\2>8 b8\2 <g,\6 g\3 b\2>8\arpeggio c'8\2 <g,\6 f'\1>8 e'8\1 |
    <gis,\6 b\3 d'\2 e'\1>4\arpeggio <e,\6 cis'\3>8 b8\3 <a,\5 cis'\3>8 d'8\2 <a,\5 g'\1>8 f'8\2 | \break
    <d\4 a\3 d'\2 f'\1>8\arpeggio cis'8\2 <d\4 d'\2>8 d8\4 c8\5 a8\3 <c\5 f\4>8 d8\4 |
    <b,\5 g\3>8 d8\4 <b,\5 f\4>8 g8\3 g,8\6 g8\3 <b,\5 d'\2>8 f'8\1 |
    <c\5 g\3 d'\2 f'\1>8\arpeggio d'8\2 <c\5 g\3 d'\2 e'\1>8\arpeggio g8\3 <bes,\5 g\3 c'\2 e'\1>4\arpeggio bes,8\5 f'16\1 g'16\1 | \break
    <a,\5 c'\2>4 f4\4 <g,\6 g\3>8 e'8\1 <g,\6 g'\1>8 bes'8\1 |
    <f\4 c'\3 bes'\1>4\arpeggio <f\4 c'\3 a'\1>4\arpeggio e4\4 c'4\3^\markup \italic "vib." |
    <d\4 b\2>8 <a\3 d'\2>8 <d\4 f'\1>8 a8\3 c8\5 a8\3 <c\5 f\4>8 d8\4 | \break
    \tempo 4 = 45 b,8\5 c'8\2 <g,\6 c'\2>16 d'16\2 e'8\1 <c\5 d'\2 f'\1>8\arpeggio e'8\1 <f,\6 a\3 e'\1>8 d'8\2 |
    <g,\6 g\3 c'\2>8\arpeggio b8\2 <f,\6 f\4>8 b8\2 <g,\6 g\3 c'\2>8\arpeggio b32\2( c'32\2 b32\2 c'32\2 b32\2 c'32\2 b32\2 c'32\2 b32\2 c'32\2 b32\2 c'32\2 |
    b32\2 c'32\2 b32\2 c'32\2 b4.\2) c'2\2 |
    <c\5 g\3 c'\2>1 \bar "|."
  }
  \layout { \context { \TabVoice \override Beam.positions = #'(-5.7 . -5.7) } }
  \midi {}
}
