\version "2.26.0"

% Beethoven, Werke, Serie 25, Nr. 298, Leipzig: Breitkopf & Härtel,
% plate B.298, pp. 354–356. Compared with Nohl's first edition (1867).
\header {
  title = "Für Elise"
  subtitle = "Bagatelle in A minor · WoO 59"
  composer = "Ludwig van Beethoven (1770–1827)"
  copyright =   "Engraved with Ossia · https://ossia.apporz.com"
  tagline = ##f
}
#(set-global-staff-size 18.5)
\paper {
  indent = 0\mm
  top-margin = 12\mm
  bottom-margin = 13\mm
  left-margin = 15\mm
  right-margin = 15\mm
  ragged-last-bottom = ##f
}

right = {
  \clef treble \tempo \markup { \bold "Poco moto" } 8 = 132 \time 3/8 \key a \minor
  \repeat volta 2 {
  \partial 8 e''16\pp dis'' |
  e''16 dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' |
  b'8 r16 e'16 gis' b' |
  c''8 r16 e'16 e'' dis'' |
  e''16 dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' | \break
  b'8 r16 e'16 c'' b' |
  \alternative {
    { a'4 }
    { a'8 r16 b'16 c'' d'' | }
  }
  }
  \repeat volta 2 {
  e''8. g'16 f'' e'' |
  d''8. f'16 e'' d'' |
  c''8. e'16 d'' c'' |
  b'8 r16 e'16 e'' r16 | \break
  r16 e''16 e''' r16 r16 dis''16 |
  e''8 r16 dis''16 e'' dis'' |
  e''16 dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' |
  b'8 r16 e'16 gis' b' |
  c''8 r16 e'16 e'' dis'' |
  e''16 dis'' e'' b' d''! c'' | \break
  a'8 r16 c'16 e' a' |
  b'8 r16 e'16 c'' b' |
  \alternative {
    { a'8 r16 b'16 c'' d'' | }
    { a'8 r16 <e' c''>16 <f' c''> <e' g' c''> | }
  }
  }
  \grace { f'16[ a'] } c''4 f''16. e''32 |
  e''8( d'') bes''16. a''32 |
  a''16( g'' f'' e'' d'' c'') | \break
  bes'8[ a'] \grace { bes'16 } a'32 g' a' bes' |
  c''4 d''16 dis'' |
  e''8. e''16 f'' a' |
  c''4 d''16. b'32 |
  c''32[ g'' a' g''] b'[ g'' c'' g''] d''[ g'' e'' g''] | \break
  e''32[ g'' c''' b''] a''[ g'' f'' e''] d''[ g'' f'' d''] |
  c''32[ g'' a' g''] b'[ g'' c'' g''] d''[ g'' e'' g''] |
  e''32[ g'' c''' b''] a''[ g'' f'' e''] d''[ g'' f'' d''] |
  e''32[ f'' e'' dis''] e''[ b' e'' dis''] e''[ b' e'' dis''] |
  e''8. b'16 e'' dis'' | \pageBreak
  e''8. b'16( e'') dis''16( |
  e''16) dis''16( e'') dis''16( e'') dis''16( |
  e''16) dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' |
  b'8 r16 e'16 gis' b' |
  c''8 r16 e'16 e'' dis'' | \break
  e''16 dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' |
  b'8 r16 e'16 c'' b' |
  a'8 r16 b'16 c'' d'' |
  e''8. g'16 f'' e'' |
  d''8. f'16 e'' d'' | \break
  c''8. e'16 d'' c'' |
  b'8 r16 e'16( e'') r16 |
  r16 e''16( e''') r16 r16 dis''16( |
  e''16) r16 r16 dis''16 e'' dis'' |
  e''16 dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' | \break
  b'8 r16 e'16 gis' b' |
  c''8 r16 e'16 e'' dis'' |
  e''16 dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' |
  b'8 r16 e'16 c'' b' |
  a'8 r8 r8 | \break
  <e' g' bes' cis''>4. |
  <f' a' d''>4 <cis'' e''>16 <d'' f''> |
  <gis' d'' f''>4 <gis' d'' f''>8 |
  <a' c''! e''>4. |
  <f' d''>4 <e' c''>16 <d' b'> |
  <c' fis' a'>4 <c' a'>8 | \break
  <c' a'>8 <e' c''> <d' b'> |
  <c' a'>4. |
  <e' g' bes' cis''>4. |
  <f' a' d''>4 <cis'' e''>16 <d'' f''> |
  <d'' f''>4 <d'' f''>8 |
  <d'' f''>4. | \pageBreak
  <g' ees''>4 <f' d''>16 <ees' c''> |
  <d' f' bes'>4 <d' f' a'>8 |
  <d' f' gis'>4 <d' f' gis'>8 |
  <c' e'! a'>4 r8 |
  <e' b'>8 r8 r8 |
  \tuplet 3/2 8 { a16\pp c' e' a' c'' e'' d'' c'' b' } | \break
  \tuplet 3/2 8 { a'16 c'' e'' a'' c''' e''' d''' c''' b'' } |
  \ottava #1 \tuplet 3/2 8 { a''16 c''' e''' a''' c'''' e'''' d'''' c'''' b''' } |
  \tuplet 3/2 8 { bes'''16 a''' gis''' g'''! \ottava #0 fis''' f'''! e''' dis''' d'''! } |
  \tuplet 3/2 8 { cis'''16 c'''! b'' bes'' a'' gis'' g''! fis'' f''! } | \break
  e''16 dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' |
  b'8 r16 e'16 gis' b' |
  c''8 r16 e'16 e'' dis'' |
  e''16 dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' | \break
  b'8 r16 e'16 c'' b' |
  a'8 r16 b'16 c'' d'' |
  e''8. g'16 f'' e'' |
  d''8. f'16 e'' d'' |
  c''8. e'16 d'' c'' | \break
  b'8 r16 e'16( e'') r16 |
  r16 e''16( e''') r16 r16 dis''16( |
  e''16) r16 r16 dis''16 e'' dis'' |
  e''16 dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' | \break
  b'8 r16 e'16 gis' b' |
  c''8 r16 e'16 e'' dis'' |
  e''16 dis'' e'' b' d''! c'' |
  a'8 r16 c'16 e' a' |
  b'8 r16 e'16 c'' b' |
  a'8 r8 \bar "|."
}

left = {
  \clef bass \time 3/8 \key a \minor
  \repeat volta 2 {
  \partial 8 r8 |
  R4. |
  \once \omit DynamicText a,16\pp\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  a,16\sustainOn e a r16 r8\sustainOff |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  \alternative {
    { a,16 e a r16 }
    { a,16 e a r16 r8 | }
  }
  }
  \repeat volta 2 {
  c16\sustainOn g c' r16 r8\sustainOff |
  g,16\sustainOn g b r16 r8\sustainOff |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16 e e' r16 r16 \clef treble e'16( |
  e''16) r16 r16 dis''16 e'' r16 |
  r16 dis''16 e'' r16 r8 \clef bass |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  a,16\sustainOn e a r16 r8\sustainOff |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  \alternative {
    { a,16 e a r16 r8 | }
    { a,16 e a <bes c'> <a c'> <g bes c'> | }
  }
  }
  f16 a c' a c' a |
  f16 bes d' bes d' bes |
  f16 e' <f g bes> e' <f g bes> e' |
  f16 a c' a c' a |
  f16 a c' a c' a |
  e16 a c' a <d d'> f |
  g16 e' g f' g f' |
  \clef treble <c' e'>8 r16 <f' g'>16 <e' g'> <d' f' g'> |
  <c' e' g'>8 \clef bass <f a>8[ <g b>8] |
  \clef treble c'8 r16 <f' g'>16 <e' g'> <d' f' g'> |
  <c' e'>8 \clef bass <f a>8[ <g b>8] |
  <gis b>8 r8 r8 |
  R4. |
  R4. |
  R4. |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  a,16\sustainOn e a r16 r8\sustainOff |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  a,16 e a r16 r8 |
  c16\sustainOn g c' r16 r8\sustainOff |
  g,16\sustainOn g b r16 r8\sustainOff |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e e' r16 r16 \clef treble e'16( |
  e''16) r16 r16 dis''16( e'') r16\sustainOff |
  r16 dis''16( e'') r16 r8 \clef bass |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  a,16\sustainOn e a r16 r8\sustainOff |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  a,16 a, a, a, a, a, |
  a,16 a, a, a, a, a, |
  a,16 a, a, a, a, a, |
  a,16 a, a, a, a, a, |
  a,16 a, a, a, a, a, |
  <d, a,>16 <d, a,> <d, a,> <d, a,> <d, a,> <d, a,> |
  <dis, a,>16 <dis, a,> <dis, a,> <dis, a,> <dis, a,> <dis, a,> |
  <e, a,>16 <e, a,> <e, a,> <e, a,> <e, gis,> <e, gis,> |
  <a,, a,>16 a, a, a, a, a, |
  a,16 a, a, a, a, a, |
  a,16 a, a, a, a, a, |
  a,16 a, a, a, a, a, |
  bes,16 bes, bes, bes, bes, bes, |
  bes,16 bes, bes, bes, bes, bes, |
  bes,16 bes, bes, bes, bes, bes, |
  b,!16 b, b, b, b, b, |
  c4 r8 |
  <e gis>8 r8 r8 |
  a,,8\sustainOn r8 <a c' e'>8 |
  <a c' e'>8 r8 <a c' e'>8 |
  <a c' e'>8 r8 <a c' e'>8 |
  <a c' e'>8 r8 r8 |
  r4 r8\sustainOff |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  a,16\sustainOn e a r16 r8\sustainOff |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  a,16 e a r16 r8 |
  c16\sustainOn g c' r16 r8\sustainOff |
  g,16\sustainOn g b r16 r8\sustainOff |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e e' r16 r16 \clef treble e'16( |
  e''16) r16 r16 dis''16( e'') r16\sustainOff |
  r16 dis''16( e'') r16 r8 \clef bass |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  a,16\sustainOn e a r16 r8\sustainOff |
  R4. |
  a,16\sustainOn e a r16 r8\sustainOff |
  e,16\sustainOn e gis r16 r8\sustainOff |
  <a,, a,>8 r8 \bar "|."
}

music = \new PianoStaff <<
  \new Staff = "RH" \with { midiInstrument = "acoustic grand" } \right
  \new Staff = "LH" \with { midiInstrument = "acoustic grand" } \left
>>
\score {
  \music
  \layout { }
}
\score {
  \unfoldRepeats \music
  \midi { }
}
