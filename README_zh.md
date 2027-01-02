<div align="center">
  <img src="docs/readme-assets/cover-zh.png" alt="Ossia：AI 原生乐谱制作软件">
  <p><strong>与 AI 一起制谱，跟着乐谱练习</strong></p>
  <p>
    <a href="https://github.com/micooz/ossia/actions/workflows/check.yml"><img src="https://img.shields.io/github/actions/workflow/status/micooz/ossia/check.yml?branch=main&amp;label=CI&amp;style=flat-square" alt="CI"></a>
    <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.92%2B-b7410e?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust 1.92 或更新版本"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-111111?style=flat-square" alt="许可证：GPL-3.0-or-later"></a>
  </p>
  <p>
    <a href="https://ossia.apporz.com/?utm_source=github&amp;utm_medium=referral&amp;utm_campaign=install&amp;utm_content=readme_zh#download">下载</a> | <a href="#ossia-的功能">功能</a> | <a href="#ossia-的使用案例">案例</a> | <a href="#快速开始">快速开始</a> | <a href="#模型服务">模型服务</a> | <a href="#小贴士">小贴士</a> | <a href="#qa">Q&amp;A</a> | <a href="#开发指引">开发</a> | <a href="#许可证">许可</a><br>
    <a href="README.md">English</a> · 简体中文
  </p>
</div>

Ossia 是一款开源 AI 乐谱制作软件。你可以和你熟悉的 AI Agent 一起创作、改编、练习乐谱。

> Ossia 基于 [GPL-3.0-or-later](LICENSE) 开源，商业使用、销售、分发时需遵守该协议规则，包括：保留版权及许可声明、向接收者提供对应源代码、分发修改版须继续以 GPL 授权。详细条款请参阅 [许可证](LICENSE)和 [GNU GPL 常见问题](https://www.gnu.org/licenses/gpl-faq.html)。

| 乐谱库                                                                        | 与 Agent 协作                                                                           |
| ----------------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| <img src="docs/readme-assets/library-zh.webp" alt="Ossia 乐谱库" width="575"> | <img src="docs/readme-assets/agent-session-zh.webp" alt="Agent 与乐谱页面" width="575"> |

## Ossia 的功能

Ossia 可以一键接入常见 AI Agent（完整列表见[接入 Agent](#2-接入-agent)），除此之外，它还提供如下功能：

- 支持制作多种乐器的独奏谱、合奏总谱和分谱，也支持制作和改编简谱。
- 支持导入 MusicXML、MIDI、PDF 和图片乐谱，可选用本地 OMR 辅助识别。
- 启用音频转谱模型后，可将任意音频转成乐谱草稿（扒谱）。
- 支持导出 PDF、PNG、SVG、MusicXML、MIDI 和 WAV 格式的乐谱或音频文件。
- 在谱面上点音试听，框选小节和谱表循环播放，调节速度或打开节拍器跟练。
- 支持细粒度乐谱元素标注和自由绘画。
- 支持在触控屏幕上浏览乐谱。
- 支持局域网共享乐谱。

## Ossia 的使用案例

Ossia 可以帮你从现有乐谱或简单想法开始，一步步完成乐谱改写或创作，无论是用于学习、教学还是专业制谱，都是极佳的场景。

### 创建乐谱

<img src="docs/readme-assets/case-find-score.webp" alt="创建巴赫乐谱" width="720">

创建乐谱：《羊儿可以安静地吃草》，BWV 208。

<img src="docs/readme-assets/case-import-image.webp" alt="导入图片乐谱并校对" width="720">

导入这张图片乐谱，仔细核对原谱并改正错误。

<img src="docs/readme-assets/case-import-pdf.webp" alt="Agent 在 Ossia 中识别并校对 PDF 乐谱" width="720">

让 Agent 识别 PDF 乐谱，并对照原谱校对调整。

<img src="docs/readme-assets/case-transcribe-audio.webp" alt="将音频转成乐谱并整理速度和排版" width="720">

导入音频，修正速度并整理排版。转写结果仍需对照原音频校对。

### 改编乐谱

<img src="docs/readme-assets/case-arrange.webp" alt="改编钢琴四手连弹乐谱" width="720">

把《羊儿可以安静地吃草》改编成钢琴四手连弹，写入新乐谱。

<img src="docs/readme-assets/case-guitar-tab.webp" alt="改编吉他六线谱并标注和弦图" width="720">

将《空洞骑士》转成吉他六线谱，保存为新乐谱并标注和弦图。

<img src="docs/readme-assets/case-jianpu.webp" alt="将巴赫 C 大调前奏曲改编为简谱" width="720">

把巴赫《C 大调前奏曲》BWV 846 转成简谱，保存为新乐谱。

### 创作乐谱

<img src="docs/readme-assets/case-compose.webp" alt="创作旋律并配上和声与伴奏" width="720">

写一段优美的旋律，为旋律配和声并加入伴奏声部。

<img src="docs/readme-assets/case-original-piano.webp" alt="与 Agent 共同创作并打磨原创钢琴曲" width="720">

创作一首 16 小节的原创钢琴曲，再通过对话打磨旋律与力度。

### 学习乐谱

<img src="docs/readme-assets/case-transpose.webp" alt="分析调性并移调" width="720">

《空洞骑士》是什么调性？移调到 A 小调。

<img src="docs/readme-assets/case-harmony-analysis.webp" alt="分析并标记巴赫 C 大调前奏曲的和声" width="720">

分析并标记巴赫《C 大调前奏曲》BWV 846 的和声。

> AI 可能出错，请仔细甄别，鼓励多轮打磨成果。

### 跟着乐谱练习

打开循环播放，框选第 2–3 小节。把速度调到 75%，打开节拍器，跟着蓝色播放线练习。熟练后再切回原速。

<img src="docs/readme-assets/practice-zh.png" alt="框选钢琴谱的第 2–3 小节，跟着节拍器循环练习" width="720">

## 快速开始

### 系统要求

| 平台                 | 系统版本                       |
| -------------------- | ------------------------------ |
| Mac（Apple Silicon） | macOS 15 或更高版本            |
| Mac（Intel）         | macOS 12 或更高版本            |
| Windows（x64）       | Windows 10 1809（17763）及以上 |

Windows 版需要 Microsoft Edge WebView2 运行时。如果系统中没有，安装程序会尝试联网下载。如下载失败先离线安装 WebView2。

请使用新版 Chrome、Edge、Firefox 或 Safari 打开乐谱。不支持 Internet Explorer 和旧版 Edge 浏览器。

### 1. 安装 Ossia

> ⚠️ 当前安装包尚未使用开发者证书签名，macOS 版也尚未公证。安装或首次启动时，系统可能会提示你确认是否允许运行。请先核实下载来源。

**让 AI Agent 帮你安装**

如果你的 Agent 可以在本机执行命令，把下面这条指令发给它。

```text
阅读 https://ossia.apporz.com/SETUP.md，帮我下载安装 Ossia 并完成接入验证。
```

接入验证通过后，可直接跳到[第 3 步](#3-创建导入编辑乐谱)开始制作乐谱。

**手动安装**

从 [Releases](https://github.com/micooz/ossia/releases) 下载适用于 macOS（Apple Silicon 或 Intel）或 Windows x64 的安装包。安装完成后，按第 2 步接入 Agent。

### 2. 接入 Agent

1. 启动 Ossia，确认窗口右上角显示「服务运行中」，如果没有则先手动点击启动服务。
2. 在「接入 → Agent」面板中，点击按钮为检测到的 Agent 接入 Ossia。

<img src="docs/readme-assets/agent-zh.webp" alt="Agent 接入面板" width="720">

Ossia 可检测并直接接入以下 Agent：

- Codex
- DeepSeek Harness
- WorkBuddy
- Pi
- ZCode
- Qoder CLI / Desktop
- Antigravity CLI / Desktop
- OpenCode CLI / Desktop
- Kimi Code CLI / Desktop
- Claude Code / Desktop

其他 Agent 也可根据自身支持的能力，通过接入指引中的 MCP 配置和 Skill 手动接入。

### 3. 创建、导入、编辑乐谱

回到 Agent 新建一个对话，以 `$ossia` 或 `/ossia` 开头发起任务（建议每个新对话使用一次），例如：

```
/ossia 创建一首适合初学者的 C 大调钢琴练习曲，共 8 小节。
/ossia 创建巴赫 C 大调前奏曲
/ossia 导入这份 MusicXML 乐谱，完成后打开让我检查一下。
```

> 通过 Agent 给出的乐谱链接，或前往 Ossia 乐谱库直接打开乐谱。

<img src="docs/readme-assets/create-score-zh.webp" alt="通过 Agent 创建乐谱" width="720">

### 4. 查看乐谱

在乐谱页面，点击符头可以试听，选中小节后可以请 Agent 修改。你还可以播放乐谱、标注、绘画、回退版本、切换乐谱、导出和调整乐谱设置。

<img src="docs/readme-assets/score-zh.webp" alt="乐谱页面与绘画工具" width="720">

### 5. 导出乐谱

要在其他制谱软件中继续编辑，可导出 MusicXML。需要演奏数据可选 MIDI，保留播放音频可选 WAV。打印乐谱可选 PDF，导出图片可选 PNG 或 SVG。

<img src="docs/readme-assets/export-zh.webp" alt="乐谱导出面板" width="720">

## 模型服务

以下模型或服务均为可选项。你可以在管理窗口的「模型服务」中按需配置和启用多个服务，供 Agent 根据任务使用。可识别的乐器和支持的处理方式取决于所选服务。

> Intel Mac 不支持大多数图片或音频转谱模型，目前仅支持 Apple Silicon Mac 和 Windows x64。
> Intel Mac 仍可使用Audiveris。

### 乐谱识别

Ossia 使用以下模型和工具在本地处理图片或 PDF 乐谱。

- **[Audiveris](https://github.com/Audiveris/audiveris)**：识别印刷体五线谱的开源软件，采用 [AGPL-3.0-or-later](https://github.com/Audiveris/audiveris/blob/master/LICENSE) 许可证；可选语言数据有助于识别歌词和谱面文字。
- **[Copisteria / copista](https://huggingface.co/kobimusic/copista-28m)**：在本地识别五线谱，copista 模型采用 Apache-2.0 许可证。
- **[homr](https://github.com/liebharc/homr)**：使用 ONNX 模型在本地识别图片和 PDF 中的五线谱。代码采用 AGPL-3.0，上游也以 CC BY-SA 4.0 提供模型权重。该版本的训练数据包含 Camera-PrIMuS，评估商业使用时请参阅[对应版本的许可说明](https://github.com/liebharc/homr/blob/v0.7.1/LICENSE_FAQ.md)。
- **[Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN)**：在识别前放大和增强低分辨率图片。代码采用 BSD-3-Clause 许可证，上游模型权重没有单独的许可声明。

请对照原谱检查识别结果。

<img src="docs/readme-assets/model-score-zh.webp" alt="乐谱识别模型服务" width="720">

### 音频转谱（实验性）

以下模型分别用于音频和 MIDI 转谱的不同环节：

- **[MuScriptor](https://huggingface.co/MuScriptor/muscriptor-medium)**：将多乐器音频转写为 MIDI。模型权重采用 CC BY-NC 4.0 非商业许可，并有附加使用条件；代码采用 MIT 许可证。
- **[Piano Transcription](https://github.com/bytedance/piano_transcription)**：将钢琴独奏音频转写为 MIDI。[模型权重](https://doi.org/10.5281/zenodo.4034264)标注为 CC BY 4.0；其训练数据包含采用 CC BY-NC-SA 4.0 许可的 MAESTRO。
- **[DuET](https://github.com/wei-zeng98/DuET)**：将钢琴演奏 MIDI 转写为可读的 MusicXML 乐谱。代码采用 MIT 许可证，模型权重采用 CC BY-NC 4.0 非商业许可。
- **[Beat This!](https://github.com/CPJKU/beat_this)**：检测音频中的拍点和小节首拍，辅助 Ossia 内置的 MIDI 转谱算法生成更易阅读的记谱。采用 MIT 许可证。

如果所选服务能区分合奏中的不同乐器，你可以保留全部已识别的声部，也可以只提取其中的分谱。请对照原录音或 MIDI 核对乐器、节奏和音高，再请 Agent 调整记谱和排版。

<img src="docs/readme-assets/model-audio-zh.webp" alt="音频转谱模型服务" width="720">

请在下载和使用前查看各模型的许可证和使用条件。

## 小贴士

### 本地数据

Ossia 将乐谱库、导入原件和版本历史保存在本地，可以从管理窗口打开数据目录。默认位置为：

- macOS：`~/.ossia`（即 `/Users/<用户名>/.ossia`）
- Windows：`%USERPROFILE%\.ossia`（通常为 `C:\Users\<用户名>\.ossia`）

### 乐器音色

钢琴音色随应用安装，可离线使用。在管理窗口的「资料库 → 音色」中按需开启其他乐器音色。
乐谱播放和 WAV 导出会提示需要下载或启用的音色。原有声部设置会保留，导出 MIDI 无需下载采样。

### 如何更新

在「设置 → 关于」中可以设置自动下载更新，并为更新、模型和音色选择下载源。

- Ossia 源：为中国大陆优化。
- 官方源：Ossia 更新和音色包使用 GitHub，模型文件使用各自的原始托管服务（默认）。

### MIDI 分谱

导入 MIDI 时默认保留全部声部，支持全部 128 个 GM 旋律音色号。你可以请 Agent 按轨道、通道、GM 音色号或乐器族筛选声部。制作移调乐器分谱时，请核对记谱音高。部分乐器没有专用采样，导入报告会说明代奏音色。

### 其他提示

- 在 PC 乐谱页上使用快捷键能提升操作效率。
- 在乐谱上进行标注或绘画，会实时同步至打开此乐谱的其他设备。
- 乐谱导出也可在 Agent 对话中完成。
- 支持同机跨库拖拽复制。跨电脑时，在已授权的浏览器中打开远端乐谱库，将乐谱拖入本机 Ossia，来源电脑逐次确认后即可复制。
- 关闭主窗口后，Ossia 通常会继续在系统托盘中运行。在托盘菜单中选择「退出 Ossia」可完全退出 Ossia，退出后将无法在 Agent 中使用 Ossia。

## Q&A

### Q: Ossia 支持导入 PDF、图片乐谱吗？

支持。你可以在「模型服务 → 乐谱识别」中下载并启用本地模型。未启用模型时，具备图像识别能力的 Agent 也可以尝试读谱。请对照原谱检查结果。

### Q: Ossia 支持音频转谱吗？

音频转谱处于实验阶段。在「模型服务 → 音频转谱」中启用合适的服务后，可以这样请 Agent 帮忙。

> /ossia 把 audio.wav 转成乐谱，标出需要我对照录音确认的地方。

### Q: 为什么 Agent 完成任务的结果不及预期？

Ossia 针对常见需求进行过测试和 Agent 路径优化，难免遇到未验证过的需求场景导致 Agent 绕远路或无法实现。

此时可换用能力更强的模型，或者提交 Issue 告知你的需求场景，以帮助我们进行优化。

## 开发指引

在根目录运行：

```sh
# 安装依赖并下载 LilyPond 引擎和文档。
pnpm run setup

# 启动桌面程序
pnpm dev:desktop
```

- 开发版的数据使用项目中的 `.ossia`，与正式版隔离。
- 可以运行 `pnpm check`、`cargo test` 和 `pnpm test:ui` 执行相应检查。

## 致谢

Ossia 的诞生离不开开源软件和社区，感谢以下开源项目及其贡献者：

### 软件

| 项目                                                             | 用途               | 许可证                                                                                                                  |
| ---------------------------------------------------------------- | ------------------ | ----------------------------------------------------------------------------------------------------------------------- |
| [LilyPond](https://lilypond.org/)                                | 乐谱排版与格式转换 | 主程序为 [GPL-3.0-or-later](https://github.com/lilypond/lilypond/blob/master/LICENSE)；文档、字体及部分文件采用其他条款 |
| [Rust](https://www.rust-lang.org/)                               | 核心程序与后端开发 | 主要为 [MIT 和 Apache-2.0](https://github.com/rust-lang/rust#license)；部分组件采用其他许可证                           |
| [Tauri](https://tauri.app/)                                      | 桌面应用框架       | [MIT 或 Apache-2.0](https://github.com/tauri-apps/tauri/blob/dev/ARCHITECTURE.md#license)                               |
| [React](https://react.dev/)                                      | 用户界面           | [MIT](https://github.com/facebook/react/blob/main/LICENSE)                                                              |
| [Vite](https://vite.dev/)                                        | 前端构建工具       | [MIT](https://github.com/vitejs/vite/blob/main/LICENSE)                                                                 |
| [SQLite](https://sqlite.org/)                                    | 本地乐谱库         | [Public domain](https://sqlite.org/copyright.html)                                                                      |
| [resvg](https://github.com/linebender/resvg)                     | SVG 渲染           | MIT 或 Apache-2.0                                                                                                       |
| [libimagequant](https://github.com/ImageOptim/libimagequant)     | PNG 图像量化       | GPL-3.0-or-later                                                                                                        |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime)         | 本地模型推理       | [MIT](https://github.com/microsoft/onnxruntime/blob/main/LICENSE)                                                       |
| [hayro](https://github.com/LaurenzV/hayro)                       | PDF 页面渲染       | [MIT 或 Apache-2.0](https://github.com/LaurenzV/hayro#license)                                                          |
| [lopdf](https://github.com/J-F-Liu/lopdf)                        | PDF 文件处理       | [MIT](https://github.com/J-F-Liu/lopdf/blob/master/LICENSE)                                                             |
| [Tokio](https://tokio.rs/)                                       | 异步运行时         | [MIT](https://github.com/tokio-rs/tokio/blob/master/LICENSE)                                                            |
| [Axum](https://github.com/tokio-rs/axum)                         | HTTP 服务          | [MIT](https://github.com/tokio-rs/axum/blob/main/LICENSE)                                                               |
| [MCP Rust SDK](https://github.com/modelcontextprotocol/rust-sdk) | Agent 的 MCP 接口  | [Apache-2.0](https://github.com/modelcontextprotocol/rust-sdk/blob/main/LICENSE)                                        |

- 这里列出的是主要项目，并非完整清单。
- 发行安装包中的 `THIRD-PARTY-NOTICES.md` 和 `licenses/` 包含更多依赖及许可信息。

### 数据与音频采样

| 资源                                                                                                                 | 用途                                                           | 许可证                                                                    |
| -------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------- | ------------------------------------------------------------------------- |
| [Tesseract tessdata](https://github.com/tesseract-ocr/tessdata)                                                      | Audiveris 可选的英文和简体中文语言数据                         | [Apache-2.0](https://github.com/tesseract-ocr/tessdata/blob/main/LICENSE) |
| [Salamander Grand Piano V2 & V3](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html)，作者 Alexander Holm  | 钢琴采样                                                       | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)                 |
| [Meta Nylon Guitar](https://github.com/facebookincubator/Meta-open-sound)                                            | 吉他采样                                                       | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [FreePats Ukulele](https://freepats.zenvoid.org/GuitarFamily/ukulele.html)                                           | 尤克里里采样                                                   | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [Versilian Community Sample Library](https://github.com/sgossner/VCSL)                                               | 定音鼓、钟琴、木琴、马林巴琴、颤音琴、管钟和越南筝（古筝）采样 | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [A Sampled Celesta](https://gitlab.com/echoparallax/a-sampled-celesta)                                               | 钢片琴采样                                                     | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [VSCO 2 Community Edition](https://versilian-studios.com/vsco-community/)                                            | 弦乐、竖琴、木管和铜管采样                                     | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [University of Iowa Musical Instrument Samples](https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISCello2012.html) | 独奏大提琴采样                                                 | [University of Iowa MIS](https://theremin.music.uiowa.edu/MIS.html)       |
| [FreePats MuldjordKit](https://freepats.zenvoid.org/Percussion/acoustic-drum-kit.html#MuldjordKit)                   | 原声鼓组采样                                                   | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)                 |
| [AVL Drumkits Black Pearl](https://www.bandshed.net/avldrumkits/)                                                    | 原声鼓组采样                                                   | [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/)           |
| [Erhu Playing Technique Dataset (ErhuPT)](https://doi.org/10.5281/zenodo.4320991)                                    | 二胡采样                                                       | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)                 |

音频采样的署名与处理详情见[样本清单](resources/audio/manifest.json)。

## 许可证

Ossia 采用 [GNU 通用公共许可证第 3 版或更高版本](LICENSE)。
