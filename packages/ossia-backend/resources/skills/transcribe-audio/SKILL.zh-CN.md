# 音频转谱

调用 `ossia_model_services`，根据 `purpose` 和 `capabilities` 选择适合录音和目标声部的已就绪 `audio_transcription` 服务。用服务的 `id` 查询使用限制和许可。若没有合适的服务，说明限制，并引导用户前往「模型服务 → 音频转谱」。

若分离声部有助于转谱或核对，可选用已就绪的 `audio_separation` 服务，调用 `ossia_utils` 的 `separate-audio` 动作。试听分离出的 WAV 文件，再转写所需的音轨。

从合奏中提取分谱前，确认服务能区分不同乐器并支持声部筛选。例如提取贝斯时，转写整段合奏，再用 Ossia 记谱的 `midiNotation.partSelection` 选择 `bass` 乐器族。只有服务支持且已明确录音的完整编制时，才填写 `audioOptions.instruments`。

对照录音检查草稿和可用的中间 MIDI，核对乐器、速度、节奏和声部，再整理排版。不能从统一的力度值推断重音。报告省略的音符数量、存疑的声部和尚未核实的内容。
