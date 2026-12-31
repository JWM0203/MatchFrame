<div align="center">

<img src="assets/icon.png" width="76" alt="MatchFrame">

# MatchFrame

**Pick three players. Watch the passing lane close.**

Player tracking · Moving lines and triangles · Freeze-frame drawings · Tactics board · Match clips

<a href="https://github.com/JWM0203/MatchFrame/releases/latest"><img src="https://img.shields.io/github/v/release/JWM0203/MatchFrame?style=flat-square&color=168970" alt="Latest version"></a>
<a href="https://github.com/JWM0203/MatchFrame/stargazers"><img src="https://img.shields.io/github/stars/JWM0203/MatchFrame?style=flat-square&logo=github&color=186f8d" alt="Stars"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-168970?style=flat-square" alt="Source license"></a>
<a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/Rust-Windows%20%7C%20macOS-243333?style=flat-square&logo=rust" alt="Rust desktop app"></a>
<a href="https://gitee.com/jwm0302/MatchFrame"><img src="https://img.shields.io/badge/Gitee-China%20mirror-C71D23?style=flat-square&logo=gitee" alt="Gitee mirror"></a>
<a href="https://www.xiaohongshu.com/discovery/item/6b336e5b000000001300586d?source=webshare&xhsshare=pc_web&xsec_token=ABziBU4UyS0opHTed-74r6Hz5cIFRVvKszILFI3EiQvYw=&xsec_source=pc_share"><img src="https://img.shields.io/badge/小红书-视频效果-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white" alt="小红书视频效果"></a>
<a href="https://www.xiaohongshu.com/discovery/item/6b3374b3000000000a03c8f3?source=webshare&xhsshare=pc_web&xsec_token=LB2CntZ-I6KWU57yxU__O_0--mja5fx4DihoPR37XuoO4=&xsec_source=pc_share"><img src="https://img.shields.io/badge/小红书-开源推文-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white" alt="小红书开源推文"></a>

### [Windows x64 · EXE](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-windows-x64-setup.exe)  ·  [Mac · Apple Silicon DMG](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-macos-arm64.dmg)

[简体中文](README.zh-CN.md) · [Coach’s guide](docs/guide.md) · [Windows portable ZIP](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-windows-x64.zip) · [SHA-256](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/SHA256SUMS.txt) · [Send feedback](https://github.com/JWM0203/MatchFrame/issues/new/choose)

[![Three players tracked in the native Windows app. Click to download the walkthrough.](docs/media/live-en.gif)](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-en-landscape.mp4)

[48-second film · Landscape](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-en-landscape.mp4) · [Portrait](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-en-portrait.mp4) · [Sample MP4 exported by MatchFrame](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-triangle.mp4)

</div>

MatchFrame is a football video review tool for Windows and Apple Silicon Macs, designed for coaches, analysts and players. Drop in a match, mark a passage of play and show your team when the passing option opened up. Detection, drawing and export run locally, even offline. No account or server required. English, Simplified Chinese and Traditional Chinese are available.

## Your first clip

1. **Windows** — Run the EXE, select **安装** (Install), then **完成** (Finish). **Mac** — Open the DMG, drag MatchFrame to Applications, eject the disk image and open the app. Both packages include the models. To switch languages, open the gear menu and select **常规 → 界面语言 → English → Save**.
2. Drop in your recording. Pause with `Space`, choose **Live** on the left, press `P` and pick three players. To mark them manually, press `C` and click at each player’s feet.
3. Click **Triangle** and let the play run. Click **Stop** to keep the track. Drag the ends of the green bar above the timeline to trim it.
4. Set the range with `I` and `O`. Choose **Export → Review MP4**. To show the build-up, set the in point a few seconds before the first pass.

The Windows installer has no publisher signature. The Mac app has an ad hoc signature and has not been notarized by Apple. See [installation and media formats](docs/guide.md#install-and-switch-to-english) and [building for Mac](docs/macos.md) (in Chinese).

**Upgrading from an earlier version?** Install 0.3.2 manually once. In **Settings → Updates**, MatchFrame checks GitHub for stable releases by default. You can turn checks off, include Beta releases or opt into installing verified updates on exit. [How updates work](docs/guide.md#updates-and-privacy)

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
- **Organize clips.** Choose Attack, Defense or Transition, add a group like “Left wing” and create a “Cutback” tag. Press `5` to reuse it. [Custom tags and groups](docs/guide.md#custom-tags-and-groups)
- **Pause for a decision.** Set a [freeze](docs/guide.md#timed-freezes) for 1–30 seconds with `M`, then [review by phase](docs/guide.md#present-by-phase) with notes for the match, phase, group or clip.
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
