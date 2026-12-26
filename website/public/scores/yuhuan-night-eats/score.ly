\version "2.26.0"
\header { title = "玉环夜食" arranger = "Arranger: Ossia" copyright = "Engraved with Ossia · https://ossia.apporz.com" tagline = ##f }
#(set-global-staff-size 19)
\paper { indent = 0\mm ragged-last = ##f }
\score {
  \new PianoStaff <<
    \new Staff {
      \clef treble
      \time 3/4
      \key d \minor \tempo 4 = 116 \mark \default a''8.\mp f''16 d''2 |
      r4 f''4 e''4 |
      r8 a'8 cis''8 e''8 g''16 gis''16 a''16 bes''16 |
      bes''4 a''2 | \break
      a''8. f''16 d''2 |
      r4 f''4 e''4 |
      r8 a'8 cis''8 e''8 g''8. cis''16~ |
      cis''4 d''2 | \break
      \mark \default bes'16\p a'8. r4 e''4 |
      e''16 a''8. r2 |
      \ottava #1 r8 a''8 cis'''8 e'''8 g'''16 gis'''16 a'''16 bes'''16 |
      bes'''4 a'''2 \ottava #0 | \break
      bes'16 a'8. r4 e''4 |
      e''16 a''8. r2 |
      \ottava #1 r8 a''8 cis'''8 e'''8 g'''8. cis'''16~ |
      cis'''4 d'''2 \ottava #0 | \break
      \mark \default r8 c''8\mp e''8 g''8 d'''8. c'''16 |
      bes''4 a''2 |
      r4 e''8 g''8 bes''8. a''16 |
      g''4 f''2 | \break
      r8 c''8 e''8 g''8 d'''8. c'''16 |
      bes''4 a''2 |
      r4 fis''8 g''8 bes''8 a''16 e''16 |
      f''4 f'''2 | \pageBreak
      \key f \minor \mark \default c'''8.\mp aes''16 f''2 |
      r4 aes''4 g''4 |
      r8 c''8 e''8 g''8 bes''16 b''16 c'''16 des'''16 |
      des'''4 c'''2 | \break
      c'''8. aes''16 f''2 |
      r4 aes''4 g''4 |
      r8 c''8 e''8 g''8 bes''8. e''16~ |
      e''4 f''2 | \break
      \mark \default des''16\p c''8. r4 g''4 |
      g''16 c'''8. r2 |
      \ottava #1 r8 c'''8 e'''8 g'''8 bes'''16 b'''16 c''''16 des''''16 |
      des''''4 c''''2 \ottava #0 | \break
      des''16 c''8. r4 g''4 |
      g''16 c'''8. r2 |
      \ottava #1 r8 c'''8 e'''8 g'''8 bes'''8. e'''16~ |
      e'''4 f'''2 \ottava #0 | \break
      \mark \default r8 ees''8\mp g''8 bes''8 f'''8. ees'''16 |
      des'''4 c'''2 |
      r4 g''8 bes''8 des'''8. c'''16 |
      bes''4 aes''2 | \break
      r8 ees''8 g''8 bes''8 f'''8. ees'''16 |
      des'''4 c'''2 |
      r4 a''8 bes''8 des'''8 c'''16 g''16 |
      aes''4 \ottava #1 aes'''2 \ottava #0 | \bar "|."
    }
    \new Staff {
      \clef bass
      \set Staff.midiMinimumVolume = #0.12
      \set Staff.midiMaximumVolume = #0.55
      \time 3/4
      \key d \minor d4\pp a4-. a4-. |
      d4 bes4-. bes4-. |
      cis4 a4-. a4-. |
      d4 a4-. a4-. |
      d4 a4-. a4-. |
      d4 bes4-. bes4-. |
      cis4 a4-. a4-. |
      d4 a4-. a4-. |
      d4 a4-. a4-. |
      e4 a4-. a4-. |
      cis4 a4-. a4-. |
      d4 a4-. a4-. |
      d4 a4-. a4-. |
      e4 a4-. a4-. |
      cis4 a4-. a4-. |
      d4 a4-. a4-. |
      c4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      g4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      c4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      g4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      \key f \minor f4 c'4-. c'4-. |
      f4 des'4-. des'4-. |
      e4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      f4 des'4-. des'4-. |
      e4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      g4 c'4-. c'4-. |
      e4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      g4 c'4-. c'4-. |
      e4 c'4-. c'4-. |
      f4 c'4-. c'4-. |
      ees4 ees'4-. ees'4-. |
      aes4 ees'4-. ees'4-. |
      bes4 ees'4-. ees'4-. |
      aes4 ees'4-. ees'4-. |
      ees4 ees'4-. ees'4-. |
      aes4 ees'4-. ees'4-. |
      bes4 ees'4-. ees'4-. |
      aes4 ees'4-. ees'4-. | \bar "|."
    }
  >>
  \layout { }
  \midi { }
}

