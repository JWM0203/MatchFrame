**macOS (Apple Silicon):** See the [DMG build and test instructions](docs/macos.md). The upstream EXE and ZIP below are Windows builds.

<div align="center">

<img src="assets/icon.png" width="76" alt="MatchFrame">

# MatchFrame

**Pick three players. Watch the passing lane close.**

Player tracking · Moving lines and triangles · Freeze-frame drawings · Tactics board · Match clips

<a href="https://github.com/JWM0203/MatchFrame/releases/latest"><img src="https://img.shields.io/github/v/release/JWM0203/MatchFrame?style=flat-square&color=168970" alt="Latest version"></a>
<a href="https://github.com/JWM0203/MatchFrame/stargazers"><img src="https://img.shields.io/github/stars/JWM0203/MatchFrame?style=flat-square&logo=github&color=186f8d" alt="Stars"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-168970?style=flat-square" alt="Source license"></a>
<a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/Rust-Windows%20x64-243333?style=flat-square&logo=rust" alt="Rust desktop app"></a>

### [Download the Windows installer (.exe, 132 MB)](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-0.3.0-windows-x64-setup.exe)

[简体中文](README.zh-CN.md) · [Coach’s guide](docs/guide.md) · [Portable ZIP](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-0.3.0-windows-x64.zip) · [Send feedback](https://github.com/JWM0203/MatchFrame/issues/new/choose)

[![Three players tracked in the native Windows app. Click to download the walkthrough.](docs/media/live-en.gif)](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-en-landscape.mp4)

[48-second film · Landscape](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-en-landscape.mp4) · [Portrait](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-en-portrait.mp4) · [Sample MP4 exported by MatchFrame](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-triangle.mp4)

</div>

MatchFrame is an offline football video review tool for coaches, analysts and players. Drop in a match, mark a passage of play and show your team when the passing option opened up. Detection, drawing and export run on your PC. No account or server required. English, Simplified Chinese and Traditional Chinese are available.

## Your first clip

1. Run the EXE. The installer is in Simplified Chinese. Select **安装** (Install), then **完成** (Finish). Models and runtime are included. The gear in the top-right corner of the start screen opens **常规 → 界面语言 → English → Save**. You can also start with a blank tactics board.
2. Drop in your recording. Pause with `Space`, choose **Live** on the left, press `P` and pick three players. To mark them manually, press `C` and click at each player’s feet.
3. Click **Triangle** and let the play run. Click **Stop** to keep the track. Drag the ends of the green bar above the timeline to trim it.
4. Set the range with `I` and `O`. Choose **Export → Review MP4**. To show the build-up, set the in point a few seconds before the first pass.

Windows 11 x64 with the system media components is recommended. The installer is unsigned. You can verify the [SHA-256 checksums](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/SHA256SUMS.txt). For the portable version, extract the entire ZIP before opening `MatchFrame.exe`. See [setup and media formats](docs/guide.md#install-and-switch-to-english).

## Five ways to explain a move

| Where does the runner go? | When does a gap open? |
| --- | --- |
| ![One player tracked](docs/media/single-en.webp) | ![Two players linked](docs/media/line-en.webp) |
| **Track one player.** Follow an off-ball run from the first step. | **Link players.** Select them in order and watch the space between them change. |
| ![Moving triangle](docs/media/triangle-en.webp) | ![Passing and running arrows](docs/media/static-en.webp) |
| **Track a triangle.** Follow three players as the support angles shift. | **Draw on a freeze-frame.** Add passing arrows, runs, viewing angles, zones and notes. |

[![Tactics board with player runs](docs/media/board-final-en.webp)](docs/guide.md#use-the-tactics-board)

**Try another run on the board.** Start with a formation or bring detected players over from a frame. Move the pieces in the run plan and play the sequence to compare options.

## Turn a full match into a team talk

- **Find the moment.** Scan a match for goal and shot candidates, then check the timing and label. Scoreboard delays, replays and occlusions can lead to false positives and missed events. [Review candidates](docs/guide.md#review-goals-and-shots)
- **Organize clips.** Tag actions with `1`–`4`, adjust the lead-in and tail, filter by team or action, then order the clips for a presentation. [Tag and trim](docs/guide.md#tag-and-trim-clips)
- **Share the result.** Review MP4 includes overlays. Category export creates separate clean clips by event. You can also save stills, tactics diagrams, a CSV event log or an editable project backup. [Export options](docs/guide.md#export-and-share)

## What to check before sharing

Medium is the default player detector. Try Nano for a faster first pass. RF-DETR proposes people in a frame. Local image matching then follows the selected players. Spivak and scoreboard changes provide separate event cues. The coach identifies the players, jersey numbers and teams.

Automatic tracking ends on a detected camera cut, loss of a target, the end of the recording or a manual stop. Fixed durations are available. Check the markers after crossing runs, occlusions and fast pans, and correct or reselect as needed. The film uses selected passages of real play and manually organized example clips. [Tracking and corrections](docs/guide.md#track-players)

## Contributors

[@lyt895895-lgtm](https://github.com/lyt895895-lgtm) contributed the [Apple Silicon port](https://github.com/JWM0203/MatchFrame/pull/1), including the macOS media backend, standalone DMG packaging, and tracking improvements for variable frame rates and sudden changes of direction.

## Help improve MatchFrame

[Share an observation](https://github.com/JWM0203/MatchFrame/issues/new/choose) about coaching with the app. What were you trying to show, which control did you use and what did you expect? Leave out personal details and private footage. A full match upload is unnecessary.

[Build and test](CONTRIBUTING.md) · [Apache 2.0](LICENSE) · [Models, runtime and media credits](THIRD-PARTY.md) · [All releases](https://github.com/JWM0203/MatchFrame/releases)

## Support the author

If MatchFrame helped you prepare a team talk, feedback and voluntary contributions are welcome.

| Alipay | WeChat Pay |
| :---: | :---: |
| <img src="assets/support/author-support-qr.jpg" alt="Support via Alipay" width="180"> | <img src="assets/support/author-support-wechat-qr.jpg" alt="Support via WeChat Pay" width="180"> |
