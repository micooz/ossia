# 编写或修改架子鼓谱

先确认演奏水平、基本律动和乐句走向。给乐队配鼓时，沿用原谱的弱起、变拍、速度变化、反复和停顿。让底鼓呼应贝斯，给旋律留空间，加花要能接回下一小节的重拍。

用具名的 `DrumStaff` 和 `\drummode`。手脚节奏不同时分两个声部，手部符干向上，脚部向下。同一声部同时击打的鼓件写在一起，如 `<hh sn>`。逐小节核对各声部的时值，按两手两脚实际能否打出来检查每一击。

- 用军鼓（`sn`）和底鼓（`bd`）确立重拍，用踩镲（`hh`）或叮叮镲（`cymr`）细分节奏。开镲（`hho`）后用闭镲击打（`hhc`）或脚踩镲（`hhp`）收音。转到强音镲（`cymc`）或通鼓时要腾出手。
- 用 `->` 标重音。幽灵音可加括号，另写较弱的力度，听辨强弱差异。滚奏要根据实际速度选择细分，区分定量连击和自由滚奏。
- 修改选中鼓点时，先确认鼓件、小节、声部和是否有共用乐句。只改指定击打，保留同时击打的其他鼓件、脚部节奏和旋律声部。对照前后小节，检查加花后的第一拍。
- 扒谱时同时使用对应的导入技能。对照原始材料检查鼓件与起音，标明推测的手序、力度和踩镲技法。检查谱面的符干与连杠，并核对合奏播放。

## 可直接使用的 LilyPond 示例

每段都是独立文件，可按乐曲调整速度和节奏型。

### 摇滚基本节奏

```lilypond
\version "2.26.0"
\score {
  \new DrumStaff = "drums" <<
    \new DrumVoice = "hands" \drummode {
      \voiceOne \time 4/4 \tempo 4 = 100
      hh8 hh <hh sn> hh hh hh <hh sn> hh |
    }
    \new DrumVoice = "feet" \drummode {
      \voiceTwo bd4 r bd r |
    }
  >>
  \layout {}
  \midi {}
}
```

### 十六分音符 Funk

```lilypond
\version "2.26.0"
\score {
  \new DrumStaff = "drums" <<
    \new DrumVoice = "hands" \drummode {
      \voiceOne \time 4/4 \tempo 4 = 92
      hh16 hh hh hh sn-> hh hh hh hh hh hh hh sn-> hh hho hhc |
    }
    \new DrumVoice = "feet" \drummode {
      \voiceTwo bd8. bd16 r8 bd8 r16 bd8. r4 |
    }
  >>
  \layout {}
  \midi {}
}
```

### Shuffle 三连音律动

```lilypond
\version "2.26.0"
\score {
  \new DrumStaff = "drums" <<
    \new DrumVoice = "hands" \drummode {
      \voiceOne \time 4/4 \tempo 4 = 108
      \tuplet 3/2 { cymr4 cymr8 } \tuplet 3/2 { <cymr sn>4 cymr8 }
      \tuplet 3/2 { cymr4 cymr8 } \tuplet 3/2 { <cymr sn>4 cymr8 } |
    }
    \new DrumVoice = "feet" \drummode {
      \voiceTwo bd4 hhp bd hhp |
    }
  >>
  \layout {}
  \midi {}
}
```

### 6/8 拍的两组律动

```lilypond
\version "2.26.0"
\score {
  \new DrumStaff = "drums" <<
    \new DrumVoice = "hands" \drummode {
      \voiceOne \time 6/8 \tempo 4. = 72
      hh8 hh hh <hh sn> hh hh |
    }
    \new DrumVoice = "feet" \drummode {
      \voiceTwo bd4. r4 bd8 |
    }
  >>
  \layout {}
  \midi {}
}
```

### 通鼓加花接强音镲

```lilypond
\version "2.26.0"
\score {
  \new DrumStaff = "drums" <<
    \new DrumVoice = "hands" \drummode {
      \voiceOne \time 4/4 \tempo 4 = 100
      hh8 hh <hh sn> hh tomh16 tomh toml toml tomfl8 tomfl |
      cymc8 hh <hh sn> hh hh hh <hh sn> hh |
    }
    \new DrumVoice = "feet" \drummode {
      \voiceTwo bd4 r bd r | bd4 r bd r |
    }
  >>
  \layout {}
  \midi {}
}
```

### 钢琴与架子鼓合奏

```lilypond
\version "2.26.0"
\score {
  <<
    \new PianoStaff <<
      \new Staff = "right" { \time 4/4 <c' e' g'>4 r <d' f' a'> r | }
      \new Staff = "left" { \clef bass c,2 g, | }
    >>
    \new DrumStaff = "drums" <<
      \new DrumVoice = "hands" \drummode {
        \voiceOne \time 4/4 \tempo 4 = 96
        hh8 hh <hh sn> hh hh hh <hh sn> hh |
      }
      \new DrumVoice = "feet" \drummode {
        \voiceTwo bd4 r bd r |
      }
    >>
  >>
  \layout {}
  \midi {}
}
```
