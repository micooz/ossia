\version "2.24" 
\header { 
 title = "Conversion features"
  }
\score  {
      << \new Staff  = Voice { \repeat volta 2 { 
             << {
               << \context Voice  = "ossia-voice-1" { \oneVoice \revert Rest.staff-position \revert NoteColumn.horizontal-shift 
                      \once \omit DynamicText <>\p 
                      g' 4  \staccato 
                      \=1( 
                      a' 4  
                      \=1) 
                      r 2  
                       }
\addlyrics { \set ignoreMelismata = ##t 
                       "Hello" 
                       "world" 
                        }
                 >>
             } \new Voice { 
             \clef "treble" 
             \key g \major 
             \time 4/4
             <>\p 
             <>\sustainOn 
             s1*131072/262144 
             <>\sustainOff 
             } >> 
             }  %{ end measure 1 %} 
              }
        >>
  }
\paper { }
\layout {
  \context {
    \RemoveEmptyStaves
    \override VerticalAxisGroup.remove-first = ##t
  }
 }