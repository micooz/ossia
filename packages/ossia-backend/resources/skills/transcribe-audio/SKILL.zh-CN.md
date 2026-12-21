# 音频转谱

调用 `ossia_model_services`，确认有已就绪的服务支持这段录音和用户要求的任务。如果没有合适的服务，说明限制，并引导用户前往「模型服务 → 音频转谱」。

如果录音是带人声的混音歌曲，且 `audio_separation` 服务（如 `scnet`）已就绪，可先调用 `ossia_utils` 的 `separate-audio` 动作分离出 `vocals` 和 `accompaniment`（或 `drums`、`bass`、`other`）分轨 WAV，再针对所需轨道进行转谱和对照核对（例如人声主旋律优先用 `rosvot`，钢琴独奏优先用 `transkun`，单轨轻量化转写可用 `basic-pitch`）。

从合奏中提取分谱前，确认服务能区分不同乐器并支持声部筛选。例如提取贝斯时，转写整段合奏，再用 Ossia 记谱的 `midiNotation.partSelection` 选择 `bass` 乐器族。只有服务支持且已明确录音的完整编制时，才填写 `audioOptions.instruments`。

对照录音检查草稿和可用的中间 MIDI，核对乐器、速度、节奏和声部，再整理排版。不能从统一的力度值推断重音。报告省略的音符数量、存疑的声部和尚未核实的内容。
