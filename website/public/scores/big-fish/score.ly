% ossia:notation=jianpu
\version "2.26.0"
\header {
  title = "大鱼"
  subtitle = "《大鱼海棠》印象曲 · D 调笛子，筒音作 5"
  composer = "作曲：钱雷"
  poet = "作词：尹约 · 原唱：周深"
  arranger = "Arranger: Ossia"
  copyright = "Engraved with Ossia · https://ossia.apporz.com"
  tagline = ##f
}
#(set-global-staff-size 19)
\paper {
  #(set-paper-size "a4")
  ragged-last-bottom = ##f
  system-system-spacing.basic-distance = #18
  indent = 0
}

dizi = {
  \key d \major
  \time 4/4
   
  \tempo 4 = 70
  fis'8 e' fis' b' fis' e' fis' cis'' |
  fis'8 e' fis' d'' cis''4 a' |
  fis'8 e' fis' b' fis' e' fis' cis'' |
  a'4 d' cis'2 | \break
  fis'8 e' fis' b' fis' e' fis' cis'' |
  fis'8 e' fis' d'' cis''4 a' |
  e'8 fis' b4 e'8 fis' b a | b1 \bar "||" \break
  b8 d' d' e' e' fis' fis' b' | a'4. fis'8 e'2 |
  b8 d' d' e' e' fis' fis'4 | b8.( a16) a2. | \break
  b8 d' d' e' e' fis' fis' b' | a'4. fis'8 e'2 |
  e'8 fis' b4 e'8 fis' b a | b2. b8 d' | \break
  e'4. d'8 b4 b8 d' | e'4. d'8 fis'4 fis'8 a' |
  b'4 b'8 a' fis' e' d'4 | e'8. fis'16~ fis'2 b8 d' | \break
  e'4. d'16( b) b4 b8 d' | e'4 d' fis'2 |
  e'8 fis' b4 e'8 fis' b a | b2. fis'8 a' | \break
  d''4. cis''8 fis'4 fis'8 e' | d'4 d'8 e' fis'4 fis'8 e' |
  d'4 b'8 d'' cis'' b' a' e' | fis'2. fis'8 a' | \break
  d''4. cis''8 fis'4 fis'8 e' | d'4 d'8 e' fis'2 |
  e'8 fis' b4 e'8 fis' b a | b1 \bar "||" \break
  fis'8 e' fis' b' fis' e' fis' cis'' |
  fis'8 e' fis' d'' cis''4 a' |
  fis'8 e' fis' b' fis' e' fis' cis'' |
  a'4 d' cis'2 | \bar "||" \pageBreak
  b8 d' d' e' e' fis' fis' b' | a'4. fis'8 e'2 |
  b8 d' d' e' e' fis' fis'4 | b8.( a16) a2. | \break
  b8 d' d' e' e' fis' fis' b' | a'4. fis'8 e'2 |
  e'8 fis' b4 e'8 fis' b a | b2. b8 d' | \break
  e'4. d'8 b4 b8 d' | e'4. d'8 fis'4 fis'8 a' |
  b'4 b'8 a' fis' e' d'4 | e'8. fis'16~ fis'2 b8 d' | \break
  e'4. d'16( b) b4 b8 d' | e'4 d' fis'2 |
  e'8 fis' b4 e'8 fis' b a | b2. fis'8 a' | \break
  d''4. cis''8 fis'4 fis'8 e' | d'4 d'8 e' fis'4 fis'8 e' |
  d'4 b'8 d'' cis'' b' a' e' | fis'2. fis'8 a' | \break
  d''4. cis''8 fis'4 fis'8 e' | d'4 d'8 e' fis'2 |
  e'8 fis' b4 e'8 fis' b a | b1 \bar "||" \break
  R1 | R1 | R1 | R1 | R1 | R1 | R1 | \bar "||" \break
  \once \omit Staff.TimeSignature \time 2/4
  r4 fis'8( a' | \once \omit Staff.TimeSignature \time 4/4 b'2. a'4 | fis'4) r4 r4 fis'8( a' |
  b'2. cis''4 | d''2.) b'8 fis'' | \break
  e''4 b'8 fis'' e''4 d'' | cis''4 a' fis'2 |
  e''8 fis'' b'4 e''8 fis'' b'4 |
  \tempo 4 = 49 a'4( b'2.) \bar "|."
}
\score {
  \new Staff = "dizi" \with { midiInstrument = "flute" instrumentTransposition = #(ly:make-pitch 1 0 0) } \dizi
  \layout { }
  \midi { }
}
