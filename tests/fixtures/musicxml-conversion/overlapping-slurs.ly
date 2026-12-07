\version "2.24" 
\header {
  }
\score  {
      << \new Staff  = Flute { << {
               << \context Voice  = "ossia-voice-1" { \oneVoice \revert Rest.staff-position \revert NoteColumn.horizontal-shift 
                      c' 4  
                      \=1( 
                      \=2( 
                      d' 4  
                      \=3( 
                      e' 4  
                      \=1) 
                      \=4( 
                       }
                 >>
             } \new Voice { 
             \clef "treble" 
             \time 3/4
             } >> 
             \bar "|"  %{ end measure 1 %} 
             << { 
             \context Voice  = "ossia-voice-1" { \oneVoice \revert Rest.staff-position 
                   f' 4  
                   \=2) 
                   \=3) 
                   g' 4  
                   \=4) 
                   r 4  
                    }
             } \new Voice { 
             } >> 
             \bar "|"  %{ end measure 2 %} 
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