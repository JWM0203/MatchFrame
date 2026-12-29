# Third-party components

MatchFrame source code is available under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE) for project attribution. The Windows distribution combines the application with independently licensed components. The source tree includes the notices. The inference weights and ONNX Runtime DLL are supplied by the Windows release.

## Model and runtime inventory

| Component | Use in MatchFrame | Upstream source and terms |
| --- | --- | --- |
| RF-DETR Nano and Medium | COCO person candidates for player selection and annotations | [Roboflow RF-DETR](https://github.com/roboflow/rf-detr), [ONNX Community Nano](https://huggingface.co/onnx-community/rfdetr_nano-ONNX) and [Medium](https://huggingface.co/onnx-community/rfdetr_medium-ONNX). Both ONNX model cards specify Apache-2.0. The packaged files are the uint8 variants, renamed for local loading. |
| Yahoo Spivak | Confidence and time-offset predictions for football events, plus normalization data | [Yahoo model card](https://huggingface.co/yahoo-inc/spivak-action-spotting-soccernet) and [reference code](https://github.com/yahoo/spivak). Yahoo weights and normalization data use [CC BY 4.0](models/CC-BY-4.0.txt). See [attribution and changes](models/SPIVAK-NOTICES.txt) for author credits and the pinned revision. |
| ResNet152 feature extractor | Encodes RGB batches for the temporal network | [Keras Applications](https://github.com/keras-team/keras/blob/v2.15.0/keras/applications/resnet.py) reference implementation under Apache-2.0, [pretrained ImageNet weights](https://storage.googleapis.com/tensorflow/keras-applications/resnet/resnet152_weights_tf_dim_ordering_tf_kernels_notop.h5), and Yahoo normalization data. [Conversion notes](scripts/spivak/README.md) describe the ONNX changes. |
| Microsoft ONNX Runtime 1.20.1 | Local CPU inference | [Upstream release](https://github.com/microsoft/onnxruntime/releases/tag/v1.20.1), [MIT license](models/ORT-LICENSE.txt) and [bundled component notices](models/ORT-NOTICES.txt). |
| Rust crates | Desktop interface, rendering, storage, media integration and utilities | [Cargo.lock](Cargo.lock) pins the dependency graph. The release includes component names, versions, declared licenses, repository links and available license files from the Windows build graph. |

[The checksum manifest](scripts/model-checksums.psd1) identifies the exact model and runtime payload. [The restoration script](scripts/get-models.ps1) verifies the portable archive and the individual files. [The packaging script](scripts/package.ps1) uses [notices.py](scripts/notices.py) to include the project notice, Apache license, upstream model credits, ONNX Runtime license and Rust dependency notices in `THIRD-PARTY-NOTICES.txt`. The Apache license referenced in the Spivak attribution can be read in [LICENSE](LICENSE) here or in that combined file in the Windows build. Keep the relevant license texts and attributions with redistributed components.

## Media and other assets

The macOS DMG includes standalone FFmpeg 8.1.2 `ffmpeg` and `ffprobe` executables built with x264 (revision `b35605ace3ddf7c1a5d67a2eb553f034aef41d55`) under GPL v2 or later. MatchFrame launches them as separate processes. Both source archives, license texts and the build script are in `Contents/Resources/MediaSource`. To rebuild, copy the archives into `target/media-src/` and run `bash scripts/build-macos-media.sh` in the checkout. The macOS app also includes the Apple Silicon build of ONNX Runtime and the Rust dependency notices for `aarch64-apple-darwin`.

MatchFrame uses the installed Windows media components and available system fonts. The activation of these components depends on the local Windows installation. Optional model conversion and synthetic media tests use third-party development tools separately.

The author support images under `assets/support/` identify JWM0203's donation accounts. Fork maintainers should verify their support dialog and attribution before distribution. Match footage, datasets and recordings supplied by users retain their own rights. The public source and installer omit the private validation recordings, reference labels and saved review projects. A model license conveys no rights to the footage it analyzes.

## Walkthrough credits

The guide, repository previews, example review export and product films show actual MatchFrame output. The wide view is adapted from [Drone Footage Of A Live Soccer Game by Tom Fisk](https://www.pexels.com/video/drone-footage-of-a-live-soccer-game-3513657/). The film also uses a short cutaway from [Football Players Kicking the Ball during a Match by Luis Quintero](https://www.pexels.com/video/football-players-kicking-the-ball-during-a-match-15448993/). The sources are available under the [Pexels License](https://www.pexels.com/license/). The clips have been reframed and edited for this demonstration. The people and teams depicted do not endorse the software.

App captures were recorded in an isolated review project with a manually prepared clip list. The English and Chinese films use the author's existing original MeetingCopilot launch score. Video, stills, support images and music are separate from the Apache-licensed code. No raw match recording is included in the repository or the Windows packages.
