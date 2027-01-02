<div align="center">
  <img src="website/assets/cover-en.png" alt="Ossia: AI-native music notation software">
  <p><strong>Create sheet music with AI and practice right on the score.</strong></p>
  <p>
    <a href="https://github.com/micooz/ossia/actions/workflows/check.yml"><img src="https://img.shields.io/github/actions/workflow/status/micooz/ossia/check.yml?branch=main&amp;label=CI&amp;style=flat-square" alt="CI"></a>
    <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.92%2B-b7410e?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust 1.92 or later"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-111111?style=flat-square" alt="License: GPL-3.0-or-later"></a>
  </p>
  <p>
    <a href="https://ossia.apporz.com/?utm_source=github&amp;utm_medium=referral&amp;utm_campaign=install&amp;utm_content=readme_en#download">Download</a> | <a href="#features">Features</a> | <a href="#use-cases">Use cases</a> | <a href="#quick-start">Quick start</a> | <a href="#model-services">Model services</a> | <a href="#tips">Tips</a> | <a href="#qa">Q&amp;A</a> | <a href="#development">Development</a> | <a href="#license">License</a><br>
    English · <a href="README_zh.md">简体中文</a>
  </p>
</div>

Ossia is open-source AI music notation software. Create, arrange, and practice music with the AI agent you already use.

> Ossia is open source under [GPL-3.0-or-later](LICENSE). Commercial use, sale, and distribution are subject to the license, including requirements when distributing the software to retain copyright and license notices, provide recipients with corresponding source code, and license modified versions under the GPL. See the [license](LICENSE) and the [GNU GPL FAQ](https://www.gnu.org/licenses/gpl-faq.html) for details.

| Score library                                                                        | Working with an agent                                                                       |
| ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------- |
| <img src="docs/readme-assets/library-en.webp" alt="Ossia score library" width="575"> | <img src="docs/readme-assets/agent-session-zh.webp" alt="Agent and score view" width="575"> |

## Features

Ossia connects to popular AI agents with one click (see [Connect an agent](#2-connect-an-agent) for the full list). It also lets you:

- Write solo scores, ensemble scores, and individual parts for a wide range of instruments, and create or arrange numbered notation.
- Import MusicXML, MIDI, PDF, and score images, with optional local OMR for transcription.
- Turn any recording into a draft score with an audio transcription model enabled.
- Export scores or audio as PDF, PNG, SVG, MusicXML, MIDI, and WAV.
- Tap notes to hear them, loop selected measures and staves, adjust playback speed, and practice with a metronome.
- Annotate individual score elements and draw freely.
- Browse scores on touchscreens.
- Share scores on your local network.

## Use cases

Start with an existing score or a simple idea and work with your agent to arrange or create music for study, teaching, or professional notation.

### Create scores

<img src="docs/readme-assets/case-find-score.webp" alt="Creating a Bach score" width="720">

Create a score for Bach's <em>Sheep May Safely Graze</em>, BWV 208.

<img src="docs/readme-assets/case-import-image.webp" alt="Importing and checking an image of a score" width="720">

Import this score image, check it carefully against the original, and correct any errors.

<img src="docs/readme-assets/case-import-pdf.webp" alt="Agent transcribing and checking a PDF score in Ossia" width="720">

Ask an agent to transcribe a PDF score, then check and refine the result against the original.

<img src="docs/readme-assets/case-transcribe-audio.webp" alt="Transcribing audio into a score and refining its tempo and layout" width="720">

Import audio, adjust the tempo, and organize the layout. The transcription still needs to be checked against the original recording.

### Arrange scores

<img src="docs/readme-assets/case-arrange.webp" alt="Arranging a score for piano four hands" width="720">

Arrange <em>Sheep May Safely Graze</em> for piano four hands and save it as a new score.

<img src="docs/readme-assets/case-guitar-tab.webp" alt="Arranging guitar tablature with chord diagrams" width="720">

Arrange <em>Hollow Knight</em> as a new guitar tablature score and add chord diagrams.

<img src="docs/readme-assets/case-jianpu.webp" alt="Bach’s Prelude in C major in numbered notation" width="720">

Convert Bach’s Prelude in C major, BWV 846, to numbered notation as a new score.

### Compose music

<img src="docs/readme-assets/case-compose.webp" alt="Composing a melody with harmony and accompaniment" width="720">

Write a beautiful melody, add harmony, and create an accompaniment part.

<img src="docs/readme-assets/case-original-piano.webp" alt="Creating and refining an original piano piece with an agent" width="720">

Create a 16-bar original piano piece, then refine its melody and dynamics through conversation.

### Study scores

<img src="docs/readme-assets/case-transpose.webp" alt="Analyzing the key and transposing a score" width="720">

What key is <em>Hollow Knight</em> in? Transpose it to A minor.

<img src="docs/readme-assets/case-harmony-analysis.webp" alt="Analyzing and marking harmony in Bach’s Prelude in C major" width="720">

Analyze and mark the harmony in Bach’s Prelude in C major, BWV 846.

> AI can make mistakes. Review the result carefully and refine it through follow-up requests.

### Practice a passage

Turn on loop playback and select measures 2–3. Set playback speed to 75%, switch on the metronome, and follow the blue playhead. Return to the original tempo when you're ready.

<img src="docs/readme-assets/practice-en.png" alt="Looping measures 2–3 of a piano score with the metronome on" width="720">

## Quick start

### System requirements

| Platform            | Operating system                               |
| ------------------- | ---------------------------------------------- |
| Mac (Apple Silicon) | macOS 15 or later                              |
| Mac (Intel)         | macOS 12 or later                              |
| Windows (x64)       | Windows 10 version 1809 (build 17763) or later |

Ossia requires the Microsoft Edge WebView2 Runtime on Windows. If it’s missing, the installer tries to download it. If the download fails, install WebView2 offline before retrying.

Open scores in a current version of Chrome, Edge, Firefox or Safari. Internet Explorer and legacy versions of Microsoft Edge are unsupported.

### 1. Install Ossia

> ⚠️ The installers are unsigned, and the macOS app is not notarized. Your system may ask for approval during installation or when you first open Ossia. Verify the download source before proceeding.

**Install with an AI agent**

If your agent can run commands on your computer, send it this prompt.

```text
Read https://ossia.apporz.com/SETUP.md, install Ossia and verify the connection to this agent.
```

Once the agent verifies the connection, skip to [step 3](#3-create-import-or-edit-a-score) to start working on a score.

**Install manually**

Download the installer for macOS (Apple Silicon or Intel) or Windows x64 from [Releases](https://github.com/micooz/ossia/releases). After installation, follow step 2 to connect your agent.

### 2. Connect an agent

1. Open Ossia and check that the service is running in the upper-right corner. Start it if necessary.
2. Under **Integrations → Agent**, click the button to connect Ossia to a detected agent.

<img src="docs/readme-assets/agent-en.webp" alt="Agent integration panel" width="720">

Ossia can detect and connect these agents directly:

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

Other agents can also connect manually using the MCP configuration and Skill provided in the connection guide, according to the capabilities they support.

### 3. Create, import, or edit a score

Start a new agent conversation and begin your task with `$ossia` or `/ossia`. We recommend using it once in each new conversation. For example:

```text
/ossia Create an eight-measure piano exercise in C major for a beginner.
/ossia Create Bach's Prelude in C major.
/ossia Import this MusicXML score and open it for me to review.
```

> Open the score using the agent's link or from your Ossia library.

<img src="docs/readme-assets/create-score-zh.webp" alt="Creating a score with an agent" width="720">

### 4. View the score

Click a notehead to hear it, or select measures and ask your agent to edit them. You can also play the score, annotate, draw, restore earlier versions, switch scores, export, and adjust score settings.

<img src="docs/readme-assets/score-en.webp" alt="Score page and drawing tools" width="720">

### 5. Export the score

Export MusicXML to keep editing in another notation app, MIDI for performance data, or WAV to save the audio as you hear it during playback. Use PDF for printing and PNG or SVG for images.

<img src="docs/readme-assets/export-en.webp" alt="Score export panel" width="720">

## Model services

Each model or service listed below is optional. In the management window, you can configure and enable multiple services under **Model services** for your agent to use as needed. Supported instruments and processing options vary by service.

> Most image and audio transcription models are not supported on Intel Macs; they currently support only Apple Silicon Macs and Windows x64.
> Intel Macs can still use Audiveris.

### Score transcription

Ossia processes images and PDFs on your device using these models and tools.

- **[Audiveris](https://github.com/Audiveris/audiveris)** recognizes printed staff notation. It is open-source software licensed under [AGPL-3.0-or-later](https://github.com/Audiveris/audiveris/blob/master/LICENSE); optional language data can help recognize lyrics and score text.
- **[Copisteria / copista](https://huggingface.co/kobimusic/copista-28m)** recognizes staff notation locally. The copista model is licensed under Apache-2.0.
- **[homr](https://github.com/liebharc/homr)** recognizes staff notation from images and PDFs locally using ONNX models. Its code is AGPL-3.0, and upstream also offers its weights under CC BY-SA 4.0. The pinned model's training data includes Camera-PrIMuS; see the [version-specific licensing FAQ](https://github.com/liebharc/homr/blob/v0.7.1/LICENSE_FAQ.md) when evaluating commercial use.
- **[Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN)** enlarges and enhances low-resolution images before recognition. Its code is licensed under BSD-3-Clause; the upstream checkpoint does not have a separate license declaration.

Check the result against the original score.

<img src="docs/readme-assets/model-score-en.webp" alt="Score transcription model services" width="720">

### Audio transcription (experimental)

These models support different stages of audio and MIDI transcription:

- **[MuScriptor](https://huggingface.co/MuScriptor/muscriptor-medium)** transcribes multi-instrument audio into MIDI. Its weights are licensed under CC BY-NC 4.0 for non-commercial use and subject to additional terms; its code is MIT-licensed.
- **[Piano Transcription](https://github.com/bytedance/piano_transcription)** transcribes solo piano audio into MIDI. The [checkpoint](https://doi.org/10.5281/zenodo.4034264) is marked CC BY 4.0; its training data includes MAESTRO, licensed CC BY-NC-SA 4.0.
- **[DuET](https://github.com/wei-zeng98/DuET)** converts piano performance MIDI into a readable MusicXML score. Its code is MIT-licensed; its model weights are licensed under CC BY-NC 4.0 for non-commercial use.
- **[Beat This!](https://github.com/CPJKU/beat_this)** detects beats and downbeats in audio to help Ossia's built-in MIDI-to-score algorithm produce more readable notation. It is licensed under MIT.

If the selected service can distinguish instruments in an ensemble, you can keep all recognized parts or extract individual ones. Check instruments, rhythm, and pitches against the recording or MIDI before asking your agent to refine the notation and layout.

<img src="docs/readme-assets/model-audio-en.webp" alt="Audio transcription model services" width="720">

Review each model's license and terms before downloading and using it.

## Tips

### Local data

Ossia stores your score library, imported originals, and version history locally. You can open the data directory from the management window. The default locations are:

- macOS: `~/.ossia` (that is, `/Users/<username>/.ossia`)
- Windows: `%USERPROFILE%\.ossia` (usually `C:\Users\<username>\.ossia`)

### Instrument sounds

Ossia includes a piano sound that works offline. To enable other instrument sounds as needed, open **Library → Sounds** in the desktop window.
Playback and WAV export identify any sounds you need to download or enable. Your part assignments stay in place. MIDI export works without the samples.

### Updates

Under **Settings → About**, you can enable automatic update downloads and choose a download source for updates, model services and instrument sounds.

- **Ossia**: optimized for mainland China.
- **Official**: GitHub hosts Ossia updates and sound packs. Model files come from their original hosts. This is the default.

### Extracting MIDI parts

MIDI imports keep all parts by default and support all 128 melodic GM programs. Ask your agent to select parts by track, channel, GM program, or instrument family. Check the written pitches for transposing instruments. If an instrument lacks dedicated samples, the import report lists the substitute sound.

### Other tips

- Use keyboard shortcuts on the desktop score page to work faster.
- Annotations and drawings sync in real time to other devices viewing the same score.
- You can also export a score through your agent conversation.
- Drag a score between local libraries or from a paired LAN browser into your local Ossia library. The source computer must approve each cross-computer copy.
- Closing the main window normally leaves Ossia running in the system tray. Choose **Quit Ossia** from the tray to stop it completely. The agent integration is unavailable while Ossia is stopped.

## Q&A

### Q: Can Ossia import scores from PDFs or images?

Yes. Under **Model services → Score transcription**, download and enable a local model. Without a model, an agent with vision capabilities may still be able to read the score. Check the result against the original.

### Q: Can Ossia transcribe audio?

Audio transcription is experimental. Enable a compatible service under **Model services → Audio transcription**, then try this request.

> /ossia Turn audio.wav into a score and flag passages I should check against the recording.

### Q: Why didn't my agent produce the result I expected?

Ossia has been tested and optimized for common requests, but an agent may take a longer path or be unable to complete a task in a scenario that has not been tested.

Try a more capable model, or open an issue describing your use case so we can improve it.

## Development

From the repository root:

```sh
# Install dependencies and download the LilyPond engine and documentation.
pnpm run setup

# Start the desktop app.
pnpm dev:desktop
```

- The development app uses the repository's `.ossia` directory, separate from the release app.
- Run `pnpm check`, `cargo test`, and `pnpm test:ui` for the relevant checks.

## Acknowledgments

Ossia is made possible by open-source software and its community. Thanks to these projects and their contributors:

### Software

| Project                                                          | Use                                      | License                                                                                                                                                 |
| ---------------------------------------------------------------- | ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [LilyPond](https://lilypond.org/)                                | Music engraving and format conversion    | The main program is [GPL-3.0-or-later](https://github.com/lilypond/lilypond/blob/master/LICENSE); documentation, fonts, and some files have other terms |
| [Rust](https://www.rust-lang.org/)                               | Core application and backend development | Primarily [MIT and Apache-2.0](https://github.com/rust-lang/rust#license); some components use other licenses                                           |
| [Tauri](https://tauri.app/)                                      | Desktop application framework            | [MIT or Apache-2.0](https://github.com/tauri-apps/tauri/blob/dev/ARCHITECTURE.md#license)                                                               |
| [React](https://react.dev/)                                      | User interface                           | [MIT](https://github.com/facebook/react/blob/main/LICENSE)                                                                                              |
| [Vite](https://vite.dev/)                                        | Frontend build tool                      | [MIT](https://github.com/vitejs/vite/blob/main/LICENSE)                                                                                                 |
| [SQLite](https://sqlite.org/)                                    | Local score library                      | [Public domain](https://sqlite.org/copyright.html)                                                                                                      |
| [resvg](https://github.com/linebender/resvg)                     | SVG rendering                            | MIT or Apache-2.0                                                                                                                                       |
| [libimagequant](https://github.com/ImageOptim/libimagequant)     | PNG image quantization                   | GPL-3.0-or-later                                                                                                                                        |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime)         | Local model inference                    | [MIT](https://github.com/microsoft/onnxruntime/blob/main/LICENSE)                                                                                       |
| [hayro](https://github.com/LaurenzV/hayro)                       | PDF page rendering                       | [MIT or Apache-2.0](https://github.com/LaurenzV/hayro#license)                                                                                          |
| [lopdf](https://github.com/J-F-Liu/lopdf)                        | PDF file processing                      | [MIT](https://github.com/J-F-Liu/lopdf/blob/master/LICENSE)                                                                                             |
| [Tokio](https://tokio.rs/)                                       | Async runtime                            | [MIT](https://github.com/tokio-rs/tokio/blob/master/LICENSE)                                                                                            |
| [Axum](https://github.com/tokio-rs/axum)                         | HTTP server                              | [MIT](https://github.com/tokio-rs/axum/blob/main/LICENSE)                                                                                               |
| [MCP Rust SDK](https://github.com/modelcontextprotocol/rust-sdk) | MCP interface for agents                 | [Apache-2.0](https://github.com/modelcontextprotocol/rust-sdk/blob/main/LICENSE)                                                                        |

- These are major projects, not a complete list.
- The installer includes `THIRD-PARTY-NOTICES.md` and `licenses/` with further dependency and license information.

### Data and audio samples

| Resource                                                                                                             | Use                                                                                          | License                                                                   |
| -------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| [Tesseract tessdata](https://github.com/tesseract-ocr/tessdata)                                                      | Optional English and Simplified Chinese language data for Audiveris                          | [Apache-2.0](https://github.com/tesseract-ocr/tessdata/blob/main/LICENSE) |
| [Salamander Grand Piano V2 & V3](https://freepats.zenvoid.org/Piano/acoustic-grand-piano.html) by Alexander Holm     | Piano samples                                                                                | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)                 |
| [Meta Nylon Guitar](https://github.com/facebookincubator/Meta-open-sound)                                            | Guitar samples                                                                               | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [FreePats Ukulele](https://freepats.zenvoid.org/GuitarFamily/ukulele.html)                                           | Ukulele samples                                                                              | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [Versilian Community Sample Library](https://github.com/sgossner/VCSL)                                               | Timpani, glockenspiel, xylophone, marimba, vibraphone, tubular bells and Dan Tranh (guzheng) | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [A Sampled Celesta](https://gitlab.com/echoparallax/a-sampled-celesta)                                               | Celesta samples                                                                              | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [VSCO 2 Community Edition](https://versilian-studios.com/vsco-community/)                                            | Orchestral strings, harp, woodwinds and brass                                                | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)             |
| [University of Iowa Musical Instrument Samples](https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISCello2012.html) | Solo cello samples                                                                           | [University of Iowa MIS](https://theremin.music.uiowa.edu/MIS.html)       |
| [FreePats MuldjordKit](https://freepats.zenvoid.org/Percussion/acoustic-drum-kit.html#MuldjordKit)                   | Acoustic drum kit samples                                                                    | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)                 |
| [AVL Drumkits Black Pearl](https://www.bandshed.net/avldrumkits/)                                                    | Acoustic drum kit samples                                                                    | [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/)           |
| [Erhu Playing Technique Dataset (ErhuPT)](https://doi.org/10.5281/zenodo.4320991)                                    | Erhu samples                                                                                 | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)                 |

See the [sample manifest](resources/audio/manifest.json) for attribution and processing details.

## License

Ossia is licensed under the [GNU General Public License v3.0 or later](LICENSE).
