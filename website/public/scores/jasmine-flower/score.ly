% ossia:notation=jianpu
\version "2.27.6"
% John Barrow, Travels in China (1804), p. 316, "Moo-Lee-Wha".
% https://www.gutenberg.org/files/28729/28729-h/images/i_mooleewha.png
% Transposed down a fourth for dizi in D.
\header {
  title = "茉莉花"
  subtitle = "Moo-Lee-Wha · 1804 年谱本 · D 调笛子"
  composer = "中国民歌"
  copyright = "Engraved with Ossia · https://ossia.apporz.com"
  tagline = ##f
}
#(set-global-staff-size 21)
\paper {
  #(set-paper-size "a4")
  ragged-last-bottom = ##f
  indent = 0
  top-margin = 18\mm
  bottom-margin = 20\mm
  left-margin = 18\mm
  right-margin = 18\mm
}
dizi = {
  \key d \major
  \time 4/4
  \transpose g d {
    \tempo 4 = 84
    b'4 b'8 d'' e'' g'' g'' e'' | d''4 d''8 e'' d''4 r4 | \break
    b'4 b'8 d'' e'' g'' g'' e'' | d''4 d''8 e'' d''4 r4 | \break
    d''4 d'' d'' b'8 d'' | e''4 e'' d''2 | \break
    b'4 a'8 b' d''4 b'8 a' | g'4 g'8 a' g'2 | \break
    b'4 a'8 g' b'4 a'8. b'16 | d''4 e''8 g'' d''2 | \break
    a'4 b'8 d'' a' b' g' e' | d'2 e'4 g' | \break
    a'4. b'8 g' a' g'8 e'8 | d'2. r4 \bar "|."
  }
}
\score {
  \new Staff = "dizi" \with { midiInstrument = "flute" instrumentTransposition = #(ly:make-pitch 1 0 0) } \dizi
  \layout { }
  \midi { }
}
