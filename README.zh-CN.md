<div align="center">

<img src="assets/icon.png" width="76" alt="MatchFrame">

# MatchFrame 足球复盘

**圈住三名球员，看看传球空间是怎么消失的。**

单人跟随　·　动态连线与三角　·　定格绘制　·　战术板推演　·　比赛切片

<a href="https://github.com/JWM0203/MatchFrame/releases/latest"><img src="https://img.shields.io/github/v/release/JWM0203/MatchFrame?style=flat-square&color=168970" alt="最新版本"></a>
<a href="https://github.com/JWM0203/MatchFrame/stargazers"><img src="https://img.shields.io/github/stars/JWM0203/MatchFrame?style=flat-square&logo=github&color=186f8d" alt="关注项目"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache%202.0-168970?style=flat-square" alt="源代码许可"></a>
<a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/Rust-Windows%20%7C%20macOS-243333?style=flat-square&logo=rust" alt="Rust 桌面端"></a>
<a href="https://gitee.com/jwm0302/MatchFrame"><img src="https://img.shields.io/badge/Gitee-国内镜像-C71D23?style=flat-square&logo=gitee" alt="Gitee 国内镜像"></a>
<a href="https://www.xiaohongshu.com/discovery/item/6b336e5b000000001300586d?source=webshare&xhsshare=pc_web&xsec_token=ABziBU4UyS0opHTed-74r6Hz5cIFRVvKszILFI3EiQvYw=&xsec_source=pc_share"><img src="https://img.shields.io/badge/小红书-视频效果-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white" alt="小红书视频效果"></a>
<a href="https://www.xiaohongshu.com/discovery/item/6b3374b3000000000a03c8f3?source=webshare&xhsshare=pc_web&xsec_token=LB2CntZ-I6KWU57yxU__O_0--mja5fx4DihoPR37XuoO4=&xsec_source=pc_share"><img src="https://img.shields.io/badge/小红书-开源推文-ff2442?style=flat-square&logo=xiaohongshu&logoColor=white" alt="小红书开源推文"></a>

### [Windows x64 安装包（EXE）](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-windows-x64-setup.exe)　｜　[Mac 安装包（Apple Silicon，DMG）](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-macos-arm64.dmg)

[English](README.md)　·　[教练使用手册](docs/guide.zh-CN.md)　·　[Windows 便携版](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/MatchFrame-0.3.2-windows-x64.zip)　·　[SHA-256 校验表](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.2/SHA256SUMS.txt)　·　[反馈使用体验](https://github.com/JWM0203/MatchFrame/issues/new/choose)

[![三名球员的脚下标记与三角区域随跑位变化，点击下载横屏演示](docs/media/live-zh.gif)](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-zh-landscape.mp4)

[横屏实录，48 秒](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-zh-landscape.mp4)　·　[竖屏实录，48 秒](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-zh-portrait.mp4)　·　[查看软件导出的讲评片段](https://github.com/JWM0203/MatchFrame/releases/download/v0.3.0/MatchFrame-triangle.mp4)

</div>

　　MatchFrame 是给足球教练、分析师和球员用的复盘工具，支持 Windows 和搭载 Apple 芯片的 Mac。把比赛拖进来，选一段进攻，给队员看哪一步拉开了空间。识别、绘图和导出都能在本机离线完成，无需账号或服务器。支持简体中文、繁體中文和 English。

## 第一次用

1. Windows 用户双击 EXE，点「安装」和「完成」。Mac 用户打开 DMG，把 MatchFrame 拖到「应用程序」，推出镜像后打开软件。两个安装包都包含识别模型和运行库。
2. 拖入录像，按空格暂停。左侧选「动态」，按 `P` 识别球员，依次点三个人。也可以按 `C` 直接点脚下。
3. 点「三角」，播放后观察三个角的变化。点「停止」保留这一段，在时间轴上拖绿色条的两端裁短。
4. 按 `I` 和 `O` 划出范围，选「导出」→「讲评 MP4」。想保留传球前两秒，就把起点往前挪两秒。

　　Windows 安装包尚未做发布者签名。Mac 应用采用本机临时签名，尚未经过 Apple 公证。详见[安装与录像格式](docs/guide.zh-CN.md#安装与第一次启动)和 [Mac 构建说明](docs/macos.md)。<br>
　　**从旧版升级时，请先手动安装一次 0.3.2。** 此后软件默认从 GitHub 检查正式版。打开「设置」→「更新」，可关闭检查、加入 Beta 版或选择在退出时自动安装校验通过的更新。[更新与隐私](docs/guide.zh-CN.md#更新与隐私)

## 一次进攻，五种讲法

| 跑到哪里接球 | 两名队员的距离怎样变化 |
| --- | --- |
| ![单人脚下动态圆环](docs/media/single-zh.webp) | ![动态连线](docs/media/line-zh.webp) |
| **单人跟随**　锁定无球队员，看他从什么时候开始启动。 | **动态连线**　按顺序选人，看两点之间的空当。 |
| ![三角区域](docs/media/triangle-zh.webp) | ![定格传球和跑位](docs/media/static-zh.webp) |
| **三角区域**　选三名球员，观察接应角度如何变化。 | **静态绘制**　定格后画传球、跑位、视野和区域，补上文字。 |

[![战术板推演](docs/media/board-final-zh.webp)](docs/guide.zh-CN.md#战术板)

　　**战术板**可以直接摆阵，也可以从录像识别结果「上板」。在「跑位方案」里拖动棋子，点「推演」，让队员比较两种选择。

## 把整场比赛整理成一次讲评

- **找镜头。** 「全场分析」提供进球和射门候选。逐条回看、修正时间和分类，确认后再交给队员。比分更新、回放和遮挡都可能引起误报或漏报。[复核流程](docs/guide.zh-CN.md#进球和射门复核)
- **做切片。** 在「进攻」「防守」「转换」下自建小组，例如在「进攻」下建「左路」，再把「倒三角回传」设成标记。按 `5` 即可复用。[自定义标记与战术分组](docs/guide.zh-CN.md#自定义标记与战术分组)
- **讲决策。** 在传球前按 `M` [定格](docs/guide.zh-CN.md#定格时长) 1 至 30 秒。讲评时按组回看，还能给整场、大组、小组和片段分别写点评。[分组讲评](docs/guide.zh-CN.md#分组讲评)
- **交付。** 讲评 MP4 保留绘图和跟随，分类切片按事件分文件夹保存无标注视频。还可以输出战术图、当前帧 PNG、事件 CSV 和可继续编辑的工程备份。[导出范围](docs/guide.zh-CN.md#导出与分享)

## 识别和跟随的边界

　　「识别模型等级」默认高精度 Medium，远端小目标可以先试这一档。快速 Nano 适合希望缩短选人等待的场合。RF-DETR 定位人物，跟随使用局部画面匹配，事件候选另用 Spivak 和比分变化线索。软件不会自动确认姓名、球衣号码或球队身份。<br>
　　自动时长会在切镜、跟丢、到达片尾或手动停止时结束，也能设置固定时长。交叉、遮挡和快速摇镜后要回看落点，必要时重新圈选。演示为选取的真实镜头，片段列表是手动整理的示例。[跟随与纠偏](docs/guide.zh-CN.md#动态跟随)

## 贡献者

　　感谢 [@lyt895895-lgtm](https://github.com/lyt895895-lgtm) 完成 [Apple Silicon 版 macOS 适配](https://github.com/JWM0203/MatchFrame/pull/1)，包括音视频处理、独立 DMG 打包与回归测试，并改进了变帧率和球员急转向时的跟随效果。

## 参与改进

　　欢迎[提交一条反馈](https://github.com/JWM0203/MatchFrame/issues/new/choose)。告诉我们你在讲哪一段球、点了哪个按钮、原本希望看到什么。反馈中请隐去球员身份和本机信息，无需上传整场录像。

[从源码构建与测试](CONTRIBUTING.md)　·　[Apache 2.0](LICENSE)　·　[模型、运行库与演示素材](THIRD-PARTY.md)　·　[全部版本](https://github.com/JWM0203/MatchFrame/releases)

## 支持作者

　　如果 MatchFrame 帮你省下了准备讲评的时间，欢迎分享使用体验或自愿支持维护。

| 支付宝 | 微信支付 |
| :---: | :---: |
| <img src="assets/support/author-support-qr.jpg" alt="支付宝支持作者" width="180"> | <img src="assets/support/author-support-wechat-qr.jpg" alt="微信支付支持作者" width="180"> |
