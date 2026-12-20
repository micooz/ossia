# 编写或改编中国传统乐器谱

确认编制、记谱方式（五线谱或简谱）、调式主音与演奏水平。合奏按吹管、弹拨、打击、拉弦自上而下排列，使用标准自包含 LilyPond 语法（室内乐可从 `references/chinese-ensemble.ly` 起步）。

通过 `instrumentName` 与兼容 GM `midiInstrument` 搭配路由 Ossia 专用音色：二胡写 `"二胡"`/`"Erhu"` + `"violin"`/`"fiddle"`，古筝写 `"古筝"`/`"Guzheng"` + `"orchestral harp"`/`"koto"`；其余尚无专属音色包的传统乐器保留真实声部名并选相近 GM 回退（如竹笛用 `"flute"`、唢呐用 `"oboe"`、琵琶/中阮用 `"acoustic guitar (nylon)"`、扬琴用 `"orchestral harp"`）。

输出简谱时在首行加 `% ossia:notation=jianpu`，并用标准自然调式 `\key`（如 `\mixolydian`、`\dorian`）生成 `5 = G`、`2 = D` 等调头。检查实音音域、吹管换气、常用技法记号（`\downbow`/`\upbow`、`\glissando`、`:32`、`\arpeggio`、`\breathe`）及回放平衡。
