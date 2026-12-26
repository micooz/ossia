\version "2.26.0"
% After Gustav Beckmann (1919), Archiv für Musikwissenschaft I, pp. 271–274.
% The continuo line is played by cello. Editorial tempo for playback.
#(set-global-staff-size 16)
\header {
  title = "Canon in D"
  subtitle = "P. 37 · Three Violins and Basso Continuo"
  composer = "Johann Pachelbel (1653–1706)"
  arranger = "Arranger: Ossia"
  copyright = "Engraved with Ossia · https://ossia.apporz.com"
  tagline = ##f
}
\paper {
  ragged-last = ##f
  top-margin = 13\mm
  bottom-margin = 13\mm
}

primo = {
  \clef treble \key d \major \time 4/4
  \tempo 4 = 68
  R1 | % 1
  R1 | % 2
  fis''4 e'' d'' cis'' | % 3
  b'4 a' b' cis'' | % 4
  d''4 cis'' b' a' | % 5
  g'4 fis' g' e' | % 6
  d'8 fis' a' g' fis' d' fis' e' | % 7
  d'8 b d' a' g' b' a' g' | % 8
  fis'8 d' e' cis'' d'' fis'' a'' a' | % 9
  b'8 g' a' fis' d' d'' d''8.\trill cis''16 | % 10
  d''16 cis'' d'' d' cis' a' e' fis' d' d'' cis'' b' cis'' fis'' a'' b'' | % 11
  g''16 fis'' e'' g'' fis'' e'' d'' cis'' b' a' g' fis' e' g' fis' e' | % 12
  d'16 e' fis' g' a' e' a' g' fis' b' a' g' a' g' fis' e' | % 13
  d'16 b b' cis'' d'' cis'' b' a' g' fis' e' b' a' b' a' g' | % 14
  fis'8 fis'' e''4 r8 d'' fis''4 | % 15
  b''4 a'' b'' cis''' | % 16
  d'''8 d'' cis''4 r8 b' d''4 | % 17
  d''4. d''8 d'' g'' e'' a'' | % 18
  a''16 fis''32 g'' a''16 fis''32 g'' a''32 a' b' cis'' d'' e'' fis'' g'' fis''16 d''32 e'' fis''16 fis'32 g' a'32 b' a' g' a' fis' g' a' | % 19
  g'16 b'32 a' g'16 fis'32 e' fis'32 e' d' e' fis' g' a' b' g'16 b'32 a' b'16 cis''32 d'' a'32 b' cis'' d'' e'' fis'' g'' a'' | % 20
  fis''16 d''32 e'' fis''16 e''32 d'' e''32 cis'' d'' e'' fis'' e'' d'' cis'' d''16 b'32 cis'' d''16 d'32 e' fis'32 g' fis' e' fis' d'' cis'' d'' | % 21
  b'16 d''32 cis'' b'16 a'32 g' a'32 g' fis' g' a' b' cis'' d'' b'16 d''32 cis'' d''16 cis''32 b' cis''32 d'' e'' d'' cis'' d'' b' cis'' | % 22
  d''8 r cis'' r b' r d'' r | % 23
  d'8 r d' r d' r e' r | % 24
  r8 a' r a' r fis' r a' | % 25
  r8 g' r fis' r g' r e'' | % 26
  fis''16 fis' g' fis' e' e'' fis'' e'' d'' fis' d' b' a' a g a | % 27
  b16 b' cis'' b' a' a g a b b' a' b' cis'' cis' b cis' | % 28
  d'16 d'' e'' d'' cis'' cis' d' cis' b b' a' b' cis'' cis' fis' e' | % 29
  d'16 d'' e'' g'' fis'' fis' a' fis'' d'' g'' fis'' g'' e'' a' g' a' | % 30
  fis'16 a' a' a' a' a' a' a' fis' fis' fis' fis' fis' fis' a' a' | % 31
  g'16 g' g' d'' d'' d'' d'' d'' d'' d'' b' b' a' a' e'' cis'' | % 32
  a'16 fis'' fis'' fis'' e'' e'' e'' e'' d'' d'' d'' d'' a'' a'' a'' a'' | % 33
  b''16 b'' b'' b'' a'' a'' a'' a'' b'' b'' b'' b'' cis''' cis'' cis'' cis'' | % 34
  d''16 d'32 e' fis'16 d' cis'16 cis''32 d'' e''16 cis'' b'16 b32 cis' d'16 b cis'16 a'32 g' fis'16 e' | % 35
  d'16 g'32 fis' e'16 g' fis'16 d'32 e' fis'16 a' g'16 b'32 a' g'16 fis' e'16 a'32 g' fis'16 e' | % 36
  fis'16 d''32 cis'' d''16 fis' a'16 a'32 b' cis''16 a' fis'16 d''32 e'' fis''16 d'' fis''16 fis''32 e'' d''16 cis'' | % 37
  b'16 b'32 a' b'16 cis'' d''16 fis''32 e'' d''16 fis'' g''16 d''32 cis'' b'16 b' a'16 e' a' a' | % 38
  a'4. a'8 d'4. a'8 | % 39
  g'4 a' g'8 d' d'8.\trill cis'16 | % 40
  d'8 d'' cis''4 b' a' | % 41
  d'8. e'16 fis'4 b' e'8. e'16 | % 42
  fis'8. fis''16 fis'' g'' fis'' e'' d''8. d''16 d'' e'' d'' cis'' | % 43
  b'4 d'' d''16 c'' b' c'' a'8. a'16 | % 44
  a'8. a''16 a'' b'' a'' g'' fis''8. fis''16 fis'' g'' fis'' e'' | % 45
  d''16 c'' b' c'' a'8. a'16 g'8 d'' cis''8. cis''16 | % 46
  d''8 d''4 cis'' b' a'8~ | % 47
  a'8 g'4 fis'8~ fis'8. e'16 e'4 | % 48
  fis'8 fis''4 e''8 d'' d'''4 c'''!8 | % 49
  b''4 d'''8 a'' b''4 a'' | % 50
  a''4 a'8. g'16 fis'4 fis''8. e''16 | % 51
  d''4. d''8 d''4 cis'' | % 52
  d''8 d' cis' cis'' b' b a a' | % 53
  g'8 g'' fis'' fis' e' b' e' e'' | % 54
  fis''8 fis' e' e'' d'' d' cis' cis'' | % 55
  b'8 b'' a'' a' g'8. e''16 a'8 a' | % 56
  a'4 r4 r2 \bar "|." % 57
}

secondo = {
  \clef treble \key d \major \time 4/4
  R1 | % 1
  R1 | % 2
  R1 | % 3
  R1 | % 4
  fis''4 e'' d'' cis'' | % 5
  b'4 a' b' cis'' | % 6
  d''4 cis'' b' a' | % 7
  g'4 fis' g' e' | % 8
  d'8 fis' a' g' fis' d' fis' e' | % 9
  d'8 b d' a' g' b' a' g' | % 10
  fis'8 d' e' cis'' d'' fis'' a'' a' | % 11
  b'8 g' a' fis' d' d'' d''8.\trill cis''16 | % 12
  d''16 cis'' d'' d' cis' a' e' fis' d' d'' cis'' b' cis'' fis'' a'' b'' | % 13
  g''16 fis'' e'' g'' fis'' e'' d'' cis'' b' a' g' fis' e' g' fis' e' | % 14
  d'16 e' fis' g' a' e' a' g' fis' b' a' g' a' g' fis' e' | % 15
  d'16 b b' cis'' d'' cis'' b' a' g' fis' e' b' a' b' a' g' | % 16
  fis'8 fis'' e''4 r8 d'' fis''4 | % 17
  b''4 a'' b'' cis''' | % 18
  d'''8 d'' cis''4 r8 b' d''4 | % 19
  d''4. d''8 d'' g'' e'' a'' | % 20
  a''16 fis''32 g'' a''16 fis''32 g'' a''32 a' b' cis'' d'' e'' fis'' g'' fis''16 d''32 e'' fis''16 fis'32 g' a'32 b' a' g' a' fis' g' a' | % 21
  g'16 b'32 a' g'16 fis'32 e' fis'32 e' d' e' fis' g' a' b' g'16 b'32 a' b'16 cis''32 d'' a'32 b' cis'' d'' e'' fis'' g'' a'' | % 22
  fis''16 d''32 e'' fis''16 e''32 d'' e''32 cis'' d'' e'' fis'' e'' d'' cis'' d''16 b'32 cis'' d''16 d'32 e' fis'32 g' fis' e' fis' d'' cis'' d'' | % 23
  b'16 d''32 cis'' b'16 a'32 g' a'32 g' fis' g' a' b' cis'' d'' b'16 d''32 cis'' d''16 cis''32 b' cis''32 d'' e'' d'' cis'' d'' b' cis'' | % 24
  d''8 r cis'' r b' r d'' r | % 25
  d'8 r d' r d' r e' r | % 26
  r8 a' r a' r fis' r a' | % 27
  r8 g' r fis' r g' r e'' | % 28
  fis''16 fis' g' fis' e' e'' fis'' e'' d'' fis' d' b' a' a g a | % 29
  b16 b' cis'' b' a' a g a b b' a' b' cis'' cis' b cis' | % 30
  d'16 d'' e'' d'' cis'' cis' d' cis' b b' a' b' cis'' cis' fis' e' | % 31
  d'16 d'' e'' g'' fis'' fis' a' fis'' d'' g'' fis'' g'' e'' a' g' a' | % 32
  fis'16 a' a' a' a' a' a' a' fis' fis' fis' fis' fis' fis' a' a' | % 33
  g'16 g' g' d'' d'' d'' d'' d'' d'' d'' b' b' a' a' e'' cis'' | % 34
  a'16 fis'' fis'' fis'' e'' e'' e'' e'' d'' d'' d'' d'' a'' a'' a'' a'' | % 35
  b''16 b'' b'' b'' a'' a'' a'' a'' b'' b'' b'' b'' cis''' cis'' cis'' cis'' | % 36
  d''16 d'32 e' fis'16 d' cis'16 cis''32 d'' e''16 cis'' b'16 b32 cis' d'16 b cis'16 a'32 g' fis'16 e' | % 37
  d'16 g'32 fis' e'16 g' fis'16 d'32 e' fis'16 a' g'16 b'32 a' g'16 fis' e'16 a'32 g' fis'16 e' | % 38
  fis'16 d''32 cis'' d''16 fis' a'16 a'32 b' cis''16 a' fis'16 d''32 e'' fis''16 d'' fis''16 fis''32 e'' d''16 cis'' | % 39
  b'16 b'32 a' b'16 cis'' d''16 fis''32 e'' d''16 fis'' g''16 d''32 cis'' b'16 b' a'16 e' a' a' | % 40
  a'4. a'8 d'4. a'8 | % 41
  g'4 a' g'8 d' d'8.\trill cis'16 | % 42
  d'8 d'' cis''4 b' a' | % 43
  d'8. e'16 fis'4 b' e'8. e'16 | % 44
  fis'8. fis''16 fis'' g'' fis'' e'' d''8. d''16 d'' e'' d'' cis'' | % 45
  b'4 d'' d''16 c'' b' c'' a'8. a'16 | % 46
  a'8. a''16 a'' b'' a'' g'' fis''8. fis''16 fis'' g'' fis'' e'' | % 47
  d''16 c'' b' c'' a'8. a'16 g'8 d'' cis''8. cis''16 | % 48
  d''8 d''4 cis'' b' a'8~ | % 49
  a'8 g'4 fis'8~ fis'8. e'16 e'4 | % 50
  fis'8 fis''4 e''8 d'' d'''4 c'''!8 | % 51
  b''4 d'''8 a'' b''4 a'' | % 52
  a''4 a'8. g'16 fis'4 fis''8. e''16 | % 53
  d''4. d''8 d''4 cis'' | % 54
  d''8 d' cis' cis'' b' b a a' | % 55
  g'8 g'' fis'' fis' e' b' e' e'' | % 56
  fis''4 r4 r2 \bar "|." % 57
}

terzo = {
  \clef treble \key d \major \time 4/4
  R1 | % 1
  R1 | % 2
  R1 | % 3
  R1 | % 4
  R1 | % 5
  R1 | % 6
  fis''4 e'' d'' cis'' | % 7
  b'4 a' b' cis'' | % 8
  d''4 cis'' b' a' | % 9
  g'4 fis' g' e' | % 10
  d'8 fis' a' g' fis' d' fis' e' | % 11
  d'8 b d' a' g' b' a' g' | % 12
  fis'8 d' e' cis'' d'' fis'' a'' a' | % 13
  b'8 g' a' fis' d' d'' d''8.\trill cis''16 | % 14
  d''16 cis'' d'' d' cis' a' e' fis' d' d'' cis'' b' cis'' fis'' a'' b'' | % 15
  g''16 fis'' e'' g'' fis'' e'' d'' cis'' b' a' g' fis' e' g' fis' e' | % 16
  d'16 e' fis' g' a' e' a' g' fis' b' a' g' a' g' fis' e' | % 17
  d'16 b b' cis'' d'' cis'' b' a' g' fis' e' b' a' b' a' g' | % 18
  fis'8 fis'' e''4 r8 d'' fis''4 | % 19
  b''4 a'' b'' cis''' | % 20
  d'''8 d'' cis''4 r8 b' d''4 | % 21
  d''4. d''8 d'' g'' e'' a'' | % 22
  a''16 fis''32 g'' a''16 fis''32 g'' a''32 a' b' cis'' d'' e'' fis'' g'' fis''16 d''32 e'' fis''16 fis'32 g' a'32 b' a' g' a' fis' g' a' | % 23
  g'16 b'32 a' g'16 fis'32 e' fis'32 e' d' e' fis' g' a' b' g'16 b'32 a' b'16 cis''32 d'' a'32 b' cis'' d'' e'' fis'' g'' a'' | % 24
  fis''16 d''32 e'' fis''16 e''32 d'' e''32 cis'' d'' e'' fis'' e'' d'' cis'' d''16 b'32 cis'' d''16 d'32 e' fis'32 g' fis' e' fis' d'' cis'' d'' | % 25
  b'16 d''32 cis'' b'16 a'32 g' a'32 g' fis' g' a' b' cis'' d'' b'16 d''32 cis'' d''16 cis''32 b' cis''32 d'' e'' d'' cis'' d'' b' cis'' | % 26
  d''8 r cis'' r b' r d'' r | % 27
  d'8 r d' r d' r e' r | % 28
  r8 a' r a' r fis' r a' | % 29
  r8 g' r fis' r g' r e'' | % 30
  fis''16 fis' g' fis' e' e'' fis'' e'' d'' fis' d' b' a' a g a | % 31
  b16 b' cis'' b' a' a g a b b' a' b' cis'' cis' b cis' | % 32
  d'16 d'' e'' d'' cis'' cis' d' cis' b b' a' b' cis'' cis' fis' e' | % 33
  d'16 d'' e'' g'' fis'' fis' a' fis'' d'' g'' fis'' g'' e'' a' g' a' | % 34
  fis'16 a' a' a' a' a' a' a' fis' fis' fis' fis' fis' fis' a' a' | % 35
  g'16 g' g' d'' d'' d'' d'' d'' d'' d'' b' b' a' a' e'' cis'' | % 36
  a'16 fis'' fis'' fis'' e'' e'' e'' e'' d'' d'' d'' d'' a'' a'' a'' a'' | % 37
  b''16 b'' b'' b'' a'' a'' a'' a'' b'' b'' b'' b'' cis''' cis'' cis'' cis'' | % 38
  d''16 d'32 e' fis'16 d' cis'16 cis''32 d'' e''16 cis'' b'16 b32 cis' d'16 b cis'16 a'32 g' fis'16 e' | % 39
  d'16 g'32 fis' e'16 g' fis'16 d'32 e' fis'16 a' g'16 b'32 a' g'16 fis' e'16 a'32 g' fis'16 e' | % 40
  fis'16 d''32 cis'' d''16 fis' a'16 a'32 b' cis''16 a' fis'16 d''32 e'' fis''16 d'' fis''16 fis''32 e'' d''16 cis'' | % 41
  b'16 b'32 a' b'16 cis'' d''16 fis''32 e'' d''16 fis'' g''16 d''32 cis'' b'16 b' a'16 e' a' a' | % 42
  a'4. a'8 d'4. a'8 | % 43
  g'4 a' g'8 d' d'8.\trill cis'16 | % 44
  d'8 d'' cis''4 b' a' | % 45
  d'8. e'16 fis'4 b' e'8. e'16 | % 46
  fis'8. fis''16 fis'' g'' fis'' e'' d''8. d''16 d'' e'' d'' cis'' | % 47
  b'4 d'' d''16 c'' b' c'' a'8. a'16 | % 48
  a'8. a''16 a'' b'' a'' g'' fis''8. fis''16 fis'' g'' fis'' e'' | % 49
  d''16 c'' b' c'' a'8. a'16 g'8 d'' cis''8. cis''16 | % 50
  d''8 d''4 cis'' b' a'8~ | % 51
  a'8 g'4 fis'8~ fis'8. e'16 e'4 | % 52
  fis'8 fis''4 e''8 d'' d'''4 c'''!8 | % 53
  b''4 d'''8 a'' b''4 a'' | % 54
  a''4 a'8. g'16 fis'4 fis''8. e''16 | % 55
  d''4. d''8 d''4 cis'' | % 56
  d''4 r4 r2 \bar "|." % 57
}

basso = {
  \clef bass \key d \major \time 4/4
  d4 a, b, fis, | % 1
  g,4 d, g, a, | % 2
  d4 a, b, fis, | % 3
  g,4 d, g, a, | % 4
  d4 a, b, fis, | % 5
  g,4 d, g, a, | % 6
  d4 a, b, fis, | % 7
  g,4 d, g, a, | % 8
  d4 a, b, fis, | % 9
  g,4 d, g, a, | % 10
  d4 a, b, fis, | % 11
  g,4 d, g, a, | % 12
  d4 a, b, fis, | % 13
  g,4 d, g, a, | % 14
  d4 a, b, fis, | % 15
  g,4 d, g, a, | % 16
  d4 a, b, fis, | % 17
  g,4 d, g, a, | % 18
  d4 a, b, fis, | % 19
  g,4 d, g, a, | % 20
  d4 a, b, fis, | % 21
  g,4 d, g, a, | % 22
  d4 a, b, fis, | % 23
  g,4 d, g, a, | % 24
  d4 a, b, fis, | % 25
  g,4 d, g, a, | % 26
  d4 a, b, fis, | % 27
  g,4 d, g, a, | % 28
  d4 a, b, fis, | % 29
  g,4 d, g, a, | % 30
  d4 a, b, fis, | % 31
  g,4 d, g, a, | % 32
  d4 a, b, fis, | % 33
  g,4 d, g, a, | % 34
  d4 a, b, fis, | % 35
  g,4 d, g, a, | % 36
  d4 a, b, fis, | % 37
  g,4 d, g, a, | % 38
  d4 a, b, fis, | % 39
  g,4 d, g, a, | % 40
  d4 a, b, fis, | % 41
  g,4 d, g, a, | % 42
  d4 a, b, fis, | % 43
  g,4 d, g, a, | % 44
  d4 a, b, fis, | % 45
  g,4 d, g, a, | % 46
  d4 a, b, fis, | % 47
  g,4 d, g, a, | % 48
  d4 a, b, fis, | % 49
  g,4 d, g, a, | % 50
  d4 a, b, fis, | % 51
  g,4 d, g, a, | % 52
  d4 a, b, fis, | % 53
  g,4 d, g, a, | % 54
  d4 a, b, fis, | % 55
  g,4 d, g, a, | % 56
  d4 r4 r2 \bar "|." % 57
}

\score {
  \new StaffGroup <<
    \new Staff = "ViolinI" \with {
      instrumentName = "Violin I" shortInstrumentName = "Vln. I"
      midiInstrument = "violin"
    } \primo
    \new Staff = "ViolinII" \with {
      instrumentName = "Violin II" shortInstrumentName = "Vln. II"
      midiInstrument = "violin"
    } \secondo
    \new Staff = "ViolinIII" \with {
      instrumentName = "Violin III" shortInstrumentName = "Vln. III"
      midiInstrument = "violin"
    } \terzo
    \new Staff = "Continuo" \with {
      instrumentName = "Continuo" shortInstrumentName = "B.c."
      midiInstrument = "cello"
    } \basso
  >>
  \layout { }
  \midi { }
}
