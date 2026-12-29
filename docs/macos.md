# MatchFrame 0.3.1 · Apple Silicon 测试版

　　[@lyt895895-lgtm](https://github.com/lyt895895-lgtm) 在 [PR #1](https://github.com/JWM0203/MatchFrame/pull/1) 中完成了首版 Apple Silicon 移植、独立镜像打包和变帧率跟随改进。<br>
　　双击 `MatchFrame-0.3.1-macos-arm64.dmg`，将 `MatchFrame.app` 拖入 `Applications`，推出镜像后从“应用程序”打开。首屏可打开录像、工程或空白战术板。按空格暂停，按 P 识别球员，按 I / O 标记导出范围。Mac 版用 `⌘` 多选片段，`⌘ Z` 撤销，`⇧ ⌘ Z` 重做。<br>
　　在右侧点「进攻」「防守」或「转换」，可新建小组，再选「＋ 自定义标记」。按 `5` 重复使用最后创建的标记。播放栏中点「定格」旁的秒数即可调整停留时间，按 `M` 保存当前帧。到「讲评」中切换分组即可按组回看、写点评。详见[教练手册](guide.zh-CN.md#自定义标记与战术分组)。

## 从源码构建

　　构建需要 Apple Silicon Mac、Xcode 命令行工具、Python 3、Rust 和 pkg-config。以下命令在仓库根目录运行。

```sh
brew install rust pkgconf
bash scripts/macos-models.sh
bash scripts/package-macos.sh
bash scripts/test-macos-dmg.sh dist/MatchFrame-0.3.1-macos-arm64.dmg
```

　　首次构建需要联网。模型脚本从原项目 v0.3.0 便携包只提取四个 ONNX 文件，配合微软 ONNX Runtime 1.20.1 arm64，校验归档及模型 SHA-256，不运行 Windows 可执行文件。也可按顺序传入已下载的 ZIP 和运行库 TGZ 路径。已有不同版本的同名模型不会被覆盖。<br>
　　打包时从校验过的 FFmpeg 和 x264 源码构建两个独立命令行工具。安装后只调用应用内的 `ffmpeg`、`ffprobe`，不需要 Homebrew、Rust 或联网下载模型。应用使用本机临时签名，未经 Apple 公证。从网络下载的副本可能被系统拦截。发布者需自行完成 Developer ID 签名和公证。仅在 Apple Silicon 上测试，未验证旧版 macOS。<br>
　　镜像旁附有 SHA-256 文件。在 `dist` 目录执行 `shasum -a 256 -c MatchFrame-0.3.1-macos-arm64.dmg.sha256` 可核对完整性。镜像测试需要图形桌面。脚本挂载只读镜像、复制到临时目录、卸载镜像，再以仅含系统工具的 PATH 检查签名、依赖和界面。

## 使用范围

- 默认数据目录为 `~/Library/Application Support/MatchFrame`，可用 `MATCHFRAME_HOME` 隔离测试数据。工程和原始录像应分别保留，跨设备后可能需要重新关联原片。
- macOS 使用 Metal 界面与 Core Audio，视频通过本机 FFmpeg 子进程读写。预览和绘制按源帧时间戳定位。讲评 MP4 用源平均帧率输出，变帧率素材可能重复或跳过画面，定格时间按输出帧取整。
- 球员识别和比赛分析走 CPU，不需要云端服务。比赛分析需要偶数宽高。无 Windows 托盘和任务栏设置。
- `cargo test --locked --release` 运行常规测试。模型冒烟测试需准备 `fixtures/match1.mp4` 并执行 `cargo test --locked --release --test macos -- --ignored`。它检查推理能否运行，不评估识别准确率。

## 打包前测试

　　在仓库根目录执行 `bash scripts/test-macos.sh`，运行常规测试及合成录像回归测试。直接运行源码或测试时 PATH 中需要带 libx264 的 FFmpeg，可先运行 `bash scripts/build-macos-media.sh`，然后执行 `export PATH="$PWD/target/macos-media/bin:$PATH"`。脚本在临时目录中生成固定帧率、变帧率和音频脉冲素材，不覆盖现有录像或工程。

- `bash scripts/test-macos.sh --models` 增加两个球员模型与比赛分析推理检查。打包脚本会自动执行，失败时停止打包。
- `bash scripts/test-macos.sh --ui` 需要图形桌面，向应用注入 Shift + 左方向键事件，检查从 7 秒退到 2 秒、回退至片头、讲评上一段和首段边界。还会检查自定义标记、分组点评、定格计时、自动续播和拖动取消。测试不模拟系统级键盘映射，无需安装模型。镜像测试会从安装副本重跑这两组界面检查。
