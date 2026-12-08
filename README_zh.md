<div align="center">
  <img src="website/assets/cover-zh.png" alt="Ossia：AI 原生乐谱制作软件">
  <p><strong>体验极佳的 AI 原生乐谱制作软件</strong></p>
  <p>
    <a href="https://github.com/micooz/ossia/actions/workflows/check.yml"><img src="https://img.shields.io/github/actions/workflow/status/micooz/ossia/check.yml?branch=main&amp;label=CI&amp;style=flat-square" alt="CI"></a>
    <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.92%2B-b7410e?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust 1.92 或更新版本"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-111111?style=flat-square" alt="许可证：GPL-3.0-or-later"></a>
  </p>
  <p>
    <a href="#ossia-的功能">功能</a> | <a href="#ossia-的使用案例">案例</a> | <a href="#快速开始">快速开始</a> | <a href="#模型服务">模型服务</a> | <a href="#小贴士">小贴士</a> | <a href="#qa">Q&amp;A</a> | <a href="#开发指引">开发</a> | <a href="#许可证">许可</a><br>
    <a href="README.md">English</a> · 简体中文
  </p>
</div>

Ossia 是一款体验极佳的 AI 原生乐谱制作软件，它为 AI Agent 提供恰当的工具和指引，你只需要与 Agent 对话即可轻松制作乐谱。

> Ossia 基于 [GPL-3.0-or-later](LICENSE) 开源，商业使用、销售、分发时需遵守该协议规则，包括：保留版权及许可声明、向接收者提供对应源代码、分发修改版须继续以 GPL 授权。详细条款请参阅 [许可证](LICENSE)和 [GNU GPL 常见问题](https://www.gnu.org/licenses/gpl-faq.html)。

| 乐谱库                                                                        | 与 Agent 协作                                                                           |
| ----------------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| <img src="docs/readme-assets/library-zh.webp" alt="Ossia 乐谱库" width="575"> | <img src="docs/readme-assets/agent-session-zh.webp" alt="Agent 与乐谱页面" width="575"> |

## Ossia 的功能

Ossia 可以一键接入常见 AI Agent（完整列表见[接入 Agent](#2-接入-agent)），除此之外，它还提供如下功能：

- 支持制作钢琴、吉他、尤克里里、小提琴及多重奏乐谱，也支持制作和改编简谱。
- 支持导入 MusicXML、MIDI、PDF 和图片乐谱，可选用本地或在线 OMR 辅助识别。
- 支持使用本地音频转写模型，将音频转成乐谱。
- 支持导出 PDF、PNG、SVG、MusicXML、MIDI 和 WAV 格式的乐谱或音频文件。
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

在未开启在线识别时，让 Agent 识别 PDF 乐谱，并对照原谱校对调整。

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

## 快速开始

### 1. 安装 Ossia

> ⚠️ 当前安装包尚未签名或公证，macOS 和 Windows 可能阻止安装，确保从可信源下载安装包，按指引解锁安装限制（仅首次安装时需要）。

Ossia 当前提供 macOS（Apple Silicon 或 Intel）和 Windows x64 平台的安装包，可前往 [Releases](https://github.com/micooz/ossia/releases) 页面下载。

### 2. 接入 Agent

1. 启动 Ossia，确认窗口右上角显示「服务运行中」，如果没有则先手动点击启动服务。
2. 在「接入 → Agent」面板中，点击按钮为检测到的 Agent 接入 Ossia。

<img src="docs/readme-assets/agent-zh.webp" alt="Agent 接入面板" width="720">

Ossia 可检测并直接接入以下 Agent：

- Codex
- DeepSeek Harness
- Antigravity
- Antigravity CLI
- Claude Code
- Claude Desktop
- WorkBuddy
- Pi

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

Ossia 乐谱页面提供体验极佳的交互功能，你可以在这里：切换乐谱、回退版本、播放、标注、绘画、导出和设置乐谱。

<img src="docs/readme-assets/score-zh.webp" alt="乐谱页面与绘画工具" width="720">

### 5. 导出乐谱

Ossia 支持多种导出格式，不同导出格式具备不同的参数选项，请根据需要选择。

<img src="docs/readme-assets/export-zh.webp" alt="乐谱导出面板" width="720">

## 模型服务

Ossia 可以使用开源软件和开放权重模型辅助转谱。在管理窗口的「模型服务」中按需下载并启用服务或模型，可以同时配置多个，供 Agent 根据任务使用。

> Intel Mac 不支持大多数图片或音频转谱模型，目前仅支持 Apple Silicon Mac 和 Windows x64。
> Intel Mac 仍可使用本地 Audiveris 或在线 OMR 服务。

### 乐谱识别

导入图片或 PDF 乐谱时，可使用 Audiveris 或 Copisteria 在本地识别乐谱；对于低分辨率图片，还可以使用 Real-ESRGAN 放大和增强图像，辅助识别。也可以配置在线 OMR 服务。识别结果应与原谱对照检查。

<img src="docs/readme-assets/model-score-zh.webp" alt="乐谱识别模型服务" width="720">

### 音频转谱

导入音频时，可使用 MuScriptor 转写多乐器音频，或使用 Piano Transcription 转写钢琴独奏；Beat This! 可以辅助检测节拍，改善 MIDI 转换后的乐谱可读性。转写结果仍需对照原音频检查，并通过 Agent 调整记谱和排版。

<img src="docs/readme-assets/model-audio-zh.webp" alt="音频转谱模型服务" width="720">

模型的许可证和使用条件各不相同，例如 MuScriptor 采用非商业许可；请在下载和使用前查看模型说明。

## 小贴士

### 本地数据

Ossia 将乐谱库、导入原件和版本历史保存在本地，可以从管理窗口打开数据目录。默认位置为：

- macOS：`~/.ossia`（即 `/Users/<用户名>/.ossia`）
- Windows：`%USERPROFILE%\.ossia`（通常为 `C:\Users\<用户名>\.ossia`）

### 如何更新

在「设置 → 关于」中可以设置自动下载更新，并为更新和模型服务选择下载源：

- Ossia 源：为中国大陆优化。
- 官方源：Ossia 更新使用 GitHub，模型文件使用各自的原始托管服务（默认）。

### 其他提示

- 在 PC 乐谱页上使用快捷键能提升操作效率。
- 在乐谱上进行标注或绘画，会实时同步至打开此乐谱的其他设备。
- 乐谱导出也可在 Agent 对话中完成。
- 关闭主窗口后，Ossia 通常会继续在系统托盘中运行。在托盘菜单中选择「退出 Ossia」可完全退出 Ossia，退出后将无法在 Agent 中使用 Ossia。

## Q&A

### Q: Ossia 支持导入 PDF、图片乐谱吗？

支持。你可以在「模型服务 → 乐谱识别」中启用本地服务或下载额外模型。

这些服务或模型是可选的；没有配置时，配合能力较强的模型，Agent 仍可能识别出乐谱。识别结果需要对照原谱检查。

> 如果你想自己部署服务，请参阅 [Ossia API 自部署指南](packages/ossia-api/deploy/README_zh.md)。

### Q: Ossia 支持音频转谱吗？

已实验性支持。可以在「模型服务 → 音频转谱」中配置音频转写模型，后向 Agent 指派音频转谱任务：

> /ossia 把 audio.wav 导入为乐谱。

> 音频转写模型通常会将 WAV 音频转成 MIDI 流，MIDI 谱的观感效果不佳，一般还需要通过 Agent 优化排版。

### Q: 为什么 Agent 完成任务的结果不及预期？

Ossia 针对常见需求进行过测试和 Agent 路径优化，难免遇到未验证过的需求场景导致 Agent 绕远路或无法实现。

此时可换用能力更强的模型，或者提交 Issue 告知你的需求场景，以帮助我们进行优化。

## 开发指引

在根目录运行：

```sh
# 安装依赖并下载 LilyPond 引擎和文档。
pnpm setup

# 启动桌面程序
pnpm dev:desktop
```

- 开发版的数据使用项目中的 `.ossia`，与正式版隔离。
- 可以运行 `pnpm check`、`cargo test` 和 `pnpm test:ui` 执行相应检查。

## 致谢

Ossia 的诞生离不开开源软件和社区，感谢以下开源项目及其贡献者：

### 软件

| 项目                                                             | 用途                 | 许可证                                                                                                                                                                                                                         |
| ---------------------------------------------------------------- | -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [LilyPond](https://lilypond.org/)                                | 乐谱排版与格式转换   | 主程序为 [GPL-3.0-or-later](https://github.com/lilypond/lilypond/blob/master/LICENSE)；文档、字体及部分文件采用其他条款                                                                                                        |
| [Rust](https://www.rust-lang.org/)                               | 核心程序与后端开发   | 主要为 [MIT 和 Apache-2.0](https://github.com/rust-lang/rust#license)；部分组件采用其他许可证                                                                                                                                  |
| [Tauri](https://tauri.app/)                                      | 桌面应用框架         | [MIT 或 Apache-2.0](https://github.com/tauri-apps/tauri/blob/dev/ARCHITECTURE.md#license)                                                                                                                                      |
| [React](https://react.dev/)                                      | 用户界面             | [MIT](https://github.com/facebook/react/blob/main/LICENSE)                                                                                                                                                                     |
| [Vite](https://vite.dev/)                                        | 前端构建工具         | [MIT](https://github.com/vitejs/vite/blob/main/LICENSE)                                                                                                                                                                        |
| [SQLite](https://sqlite.org/)                                    | 本地乐谱库           | [Public domain](https://sqlite.org/copyright.html)                                                                                                                                                                             |
| [resvg](https://github.com/linebender/resvg)                     | SVG 渲染             | MIT 或 Apache-2.0                                                                                                                                                                                                              |
| [libimagequant](https://github.com/ImageOptim/libimagequant)     | PNG 图像量化         | GPL-3.0-or-later                                                                                                                                                                                                               |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime)         | 本地模型推理         | [MIT](https://github.com/microsoft/onnxruntime/blob/main/LICENSE)                                                                                                                                                              |
| [hayro](https://github.com/LaurenzV/hayro)                       | PDF 页面渲染         | [MIT 或 Apache-2.0](https://github.com/LaurenzV/hayro#license)                                                                                                                                                                 |
| [lopdf](https://github.com/J-F-Liu/lopdf)                        | PDF 文件处理         | [MIT](https://github.com/J-F-Liu/lopdf/blob/master/LICENSE)                                                                                                                                                                    |
| [music21-rs](https://github.com/micooz/music21-rs)               | 实验性 MusicXML 转换 | [AGPL-3.0-only](https://github.com/micooz/music21-rs/blob/d3b2d22bce407fb1c4a10cdd8d255b0127aa9309/LICENSE)；包含 [BSD-3-Clause](https://github.com/float3/music21/blob/640186c9d224b1dc7b369b37f81bf8757794971b/LICENSE) 代码 |
| [Tokio](https://tokio.rs/)                                       | 异步运行时           | [MIT](https://github.com/tokio-rs/tokio/blob/master/LICENSE)                                                                                                                                                                   |
| [Axum](https://github.com/tokio-rs/axum)                         | HTTP 服务            | [MIT](https://github.com/tokio-rs/axum/blob/main/LICENSE)                                                                                                                                                                      |
| [MCP Rust SDK](https://github.com/modelcontextprotocol/rust-sdk) | Agent 的 MCP 接口    | [Apache-2.0](https://github.com/modelcontextprotocol/rust-sdk/blob/main/LICENSE)                                                                                                                                               |

- 这里列出的是主要项目，并非完整清单。
- 发行安装包中的 `THIRD-PARTY-NOTICES.md` 和 `licenses/` 包含更多依赖及许可信息。

### 模型

| 项目                                                                                                        | 用途               | 许可证                                                                             |
| ----------------------------------------------------------------------------------------------------------- | ------------------ | ---------------------------------------------------------------------------------- |
| [Audiveris](https://github.com/Audiveris/audiveris)                                                         | 光学乐谱识别       | [AGPL-3.0-or-later](https://github.com/Audiveris/audiveris/blob/master/LICENSE)    |
| [Copisteria / copista](https://huggingface.co/kobimusic/copista-28m)（KobiMusic）                           | 本地光学乐谱识别   | [Apache-2.0](https://huggingface.co/kobimusic/copista-28m)                         |
| [MuScriptor](https://huggingface.co/MuScriptor/muscriptor-medium)（Mirelo 和 Kyutai）                       | 多乐器音频转写     | [CC BY-NC 4.0 及附加使用条件](https://huggingface.co/MuScriptor/muscriptor-medium) |
| [High-resolution Piano Transcription](https://github.com/bytedance/piano_transcription)（Qiuqiang Kong 等） | 钢琴音频转写       | 模型权重：[CC BY 4.0](https://doi.org/10.5281/zenodo.4034264)                      |
| [DuET](https://github.com/wei-zeng98/DuET)                                                                  | 钢琴演奏 MIDI 记谱 | 代码：MIT；模型权重：CC BY-NC 4.0                                                  |
| [Beat This!](https://github.com/CPJKU/beat_this)                                                            | 节拍和强拍检测     | [MIT](https://github.com/CPJKU/beat_this#license)                                  |
| [Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN)                                                       | 图像放大与增强     | 代码：[BSD-3-Clause](https://github.com/xinntao/Real-ESRGAN/blob/master/LICENSE)   |

### 数据与音频采样

| 资源                                                                                                                                                          | 用途                                   | 许可证                                                                    |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------- | ------------------------------------------------------------------------- |
| [Tesseract tessdata](https://github.com/tesseract-ocr/tessdata)                                                                                               | Audiveris 可选的英文和简体中文语言数据 | [Apache-2.0](https://github.com/tesseract-ocr/tessdata/blob/main/LICENSE) |
| [Salamander Grand Piano V2](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html)，作者 Alexander Holm                                                | 钢琴采样                               | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)                 |
| [Meta Nylon Guitar](https://github.com/facebookincubator/Meta-open-sound)                                                                                     | 吉他采样                               | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [FreePats Ukulele](https://freepats.zenvoid.org/GuitarFamily/ukulele.html)                                                                                    | 尤克里里采样                           | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [FluidR3 GM Violin (MIDI.js Soundfonts)](https://github.com/gleitz/midi-js-soundfonts/blob/044fab8e1456bfafc5776e86dfd6bb8697149aef/FluidR3_GM/violin-ogg.js) | 小提琴采样                             | [CC BY 3.0 US](https://creativecommons.org/licenses/by/3.0/us/)           |

音频采样的署名与处理详情见[样本清单](packages/ui/public/audio/manifest.json)。

## 许可证

Ossia 采用 [GNU 通用公共许可证第 3 版或更高版本](LICENSE)。
