\version "2.26.0"

\header {
  title = "江南春晓"
  subtitle = "竹笛、古筝、二胡与大提琴四重奏"
  tagline = ##f
}

dizi = {
  \clef treble
  \key d \major
  \time 4/4
  \tempo 4 = 84
  a'4 b'8( d'') e''4 \grace { fis''16 } e''8 d'' |
  b'4 a'8( fis') e'2\breathe |
  d'8 e' fis' a' b'4 a'8 fis' |
  e'8 fis' e' d' d'2 \bar "|."
}

guzheng = {
  \clef treble
  \key d \major
  \time 4/4
  <d' fis' a' d''>4\arpeggio a'8 fis' <e' b' e''>4\arpeggio b'8 a' |
  <b d' fis' b'>4\arpeggio fis'8 d' <e' a' b'>2\arpeggio |
  <d' fis' a'>4\arpeggio d''8 b' <a' d''>4:32 a'8 fis' |
  <e' a' b'>4\arpeggio a'8 e' <d' fis' a' d''>2\arpeggio \bar "|."
}

erhu = {
  \clef treble
  \key d \major
  \time 4/4
  d'4\downbow( e'8 fis') a'4\upbow b'8( a') |
  fis'4\downbow\glissando e'8( d') e'2\upbow |
  fis'4\downbow( a'8 b') d''4\upbow b'8( a') |
  fis'8\downbow( e' fis' a') d'2\upbow \bar "|."
}

cello = {
  \clef bass
  \key d \major
  \time 4/4
  d2 e2 |
  b,2 a,2 |
  d2 b,2 |
  a,2 d2 \bar "|."
}

\score {
  <<
    \new StaffGroup = "winds" <<
      \new Staff = "dizi" \with {
        instrumentName = "竹笛"
        midiInstrument = "flute"
      } \dizi
    >>
    \new StaffGroup = "plucked" <<
      \new Staff = "guzheng" \with {
        instrumentName = "古筝"
        midiInstrument = "orchestral harp"
      } \guzheng
    >>
    \new StaffGroup = "bowed" <<
      \new Staff = "erhu" \with {
        instrumentName = "二胡"
        midiInstrument = "violin"
      } \erhu
      \new Staff = "cello" \with {
        instrumentName = "大提琴"
        midiInstrument = "cello"
      } \cello
    >>
  >>
  \layout { }
  \midi { }
}
