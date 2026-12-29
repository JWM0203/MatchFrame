# Contributing to MatchFrame

For Apple Silicon, see the [macOS build and DMG checks](docs/macos.md). The commands below target Windows.

Use a Windows 11 x64 desktop with Media Foundation, the Windows SDK, Visual Studio Build Tools with the C++ desktop workload and the stable Rust MSVC toolchain. The 0.3.0 build was tested with Rust 1.95.0. Run the commands below in PowerShell 7.2 or later at the repository root.

## Build and test a clean checkout

```powershell
rustup component add rustfmt clippy
cargo fetch --locked --target x86_64-pc-windows-msvc
cargo fmt --all -- --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked --lib --tests
cargo build --release --locked --bin MatchFrame
```

No models, team recordings or Python packages are needed for these steps. On 0.3.0 the default suite runs 66 tests, with 15 extra tests marked as ignored because they depend on local media or reference data. The build script uses the x64 Windows SDK resource compiler to embed the app icon and file version.

## Run locally with recognition

The [Windows release](https://github.com/JWM0203/MatchFrame/releases/tag/v0.3.0) already contains the runtime. For a source checkout, run the following commands once to restore the same models and start with a disposable profile.

```powershell
pwsh -NoProfile -File .\scripts\get-models.ps1
$env:MATCHFRAME_HOME = Join-Path $env:TEMP ("MatchFrame-dev-" + [guid]::NewGuid())
cargo run --locked --release --bin MatchFrame
```

To work offline after obtaining the portable ZIP, use the local archive option instead of the first command.

```powershell
pwsh -NoProfile -File .\scripts\get-models.ps1 -Archive .\MatchFrame-0.3.0-windows-x64.zip
```

The script verifies the pinned release archive before extraction, restores only missing entries from [the checksum list](scripts/model-checksums.psd1) and stops on conflicting local files. It leaves the executable and unrelated archive entries untouched. The runtime reads `models/` beside the executable, falling back to the project root for the standard `target/release` and `target/debug` layout. If you set a custom target directory, put the verified `models/` folder beside your binary.

Open a local, landscape H.264 MP4 or start on a blank tactics board. The public build contains no bundled match. Close the test instance before changing binaries. The profile override lasts for this shell session. Opening an existing project can still write to that project, so work with copies.

## Extra media tests

One ignored test can be run with only FFmpeg on PATH. This example creates a four-second video with a short sound pulse once per second and a second video with variable frame timing. FFmpeg is used only by this test procedure and the optional conversion tools.

```powershell
$media = Join-Path $env:TEMP ("MatchFrame-test-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $media | Out-Null
$env:MATCHFRAME_SYNC_FIXTURE = Join-Path $media "sync.mp4"
$env:MATCHFRAME_VFR_FIXTURE = Join-Path $media "vfr.mp4"
$env:MATCHFRAME_TEST_FFMPEG = (Get-Command ffmpeg).Source
ffmpeg -v error -nostdin -f lavfi -i 'testsrc2=size=640x360:rate=25:duration=4' -f lavfi -i 'aevalsrc=if(lt(mod(t\,1)\,0.04)\,0.2*sin(440*2*PI*t)\,0):s=48000:d=4' -c:v libx264 -pix_fmt yuv420p -threads 3 -c:a aac -b:a 96k -n $env:MATCHFRAME_SYNC_FIXTURE
ffmpeg -v error -nostdin -f lavfi -i 'testsrc2=size=640x360:rate=30:duration=4' -vf "select='not(eq(mod(n,5),0))'" -fps_mode vfr -threads 3 -pix_fmt yuv420p -n $env:MATCHFRAME_VFR_FIXTURE
cargo test --release --locked --test media_overlay annotated_audio_and_variable_rate -- --ignored --exact
```

The other 14 tests need the original local benchmark inputs. Their assertions include frame timestamps, visual comparisons and recorded positions. Arbitrary recordings cannot reproduce these checks. Keep this data outside version control.

| Local paths | Purpose |
| --- | --- |
| `fixtures/match1.mp4`, `fixtures/match2.mp4` | Media decoding, overlays, tracking and clip exports |
| `fixtures/coach.mfcase` | Saved frames, project recovery and native desktop tests |
| `validation/model-comparison/medium-1-1-6.json`, `validation/model-comparison/medium-1-2-6.json` | Recorded player candidates for both matches |
| `validation/perf-0.3.0/tracking/medium-circle-4800.json` | A specific midfield crossing regression |

When these inputs and the two generated videos are available, run `cargo test --release --locked --lib --tests -- --include-ignored`. The optional `MATCHFRAME_TEST_FFMPEG` decoder also checks the pulse position before, during and after annotated freeze frames.

## Build a portable ZIP and installer

Restore the models first. Packaging also needs Python 3, NSIS 3 with Unicode support, and an interactive Windows desktop for shell tests. Supply full paths to your own tools. Use a fresh directory under your system temporary folder. The following example assumes both tools are on PATH.

```powershell
$nsis = (Get-Command makensis.exe).Source
$python = (Get-Command python.exe).Source
$work = Join-Path $env:TEMP ("MatchFrame-pack-" + [guid]::NewGuid())
pwsh -NoProfile -File .\scripts\package.ps1 -MakeNSIS $nsis -Python $python -WorkRoot $work
```

The script checks formatting, runs Clippy and the default tests, remaps Rust build paths, checks the Windows version, verifies the model hashes and builds the installer from the extracted ZIP. A dedicated smoke install uses temporary shortcuts, a test profile and an isolated test registration. It exercises installation, repair, upgrade, collision handling and removal. Wait for a previous smoke test to finish before starting another. For a complete release check, pass `-WithMatchFixtures` in the shell with the benchmark inputs and variables above. That option adds the media tests and 122 native UI checks. The script writes the ZIP, setup EXE and `SHA256SUMS.txt` to `dist/`.

With the match fixtures available, `scripts/test-drawing.ps1` and `scripts/test-follow-memory.ps1` accept `-Executable` and a fresh absolute `-RunDirectory`. These probes measure drawing submission time and the application's sampled process memory. Report the input, hardware and test scope with any performance figures.

## Compare tracking and sign an update

With the original 25 fps match fixtures and both detection models available, run `cargo run --locked --release --example follow_compare -- medium` and repeat with `nano`. An optional second argument names a directory for the picked boxes and timed foot positions. Each run starts at six seconds. Compare matching inputs and inspect player identity in the video. Time until the tracker stops alone does not measure accuracy.

Maintainers should use stable tags like `v0.3.2` or prerelease tags like `v0.3.3-beta.1`. Mark only the latter as GitHub prereleases. Put the tested Windows setup EXE, portable ZIP and Apple Silicon DMG together with a fresh `SHA256SUMS.txt` containing one lowercase SHA-256 digest, two spaces and an exact filename per line. On the original Windows signing account, run `python -B scripts/sign-update.py <release-directory>` with Python 3.11+, cryptography and pywin32. The signing key stays in the local Windows profile under DPAPI protection. Never commit or upload it. The public key in `src/update/public-key.txt` must match previously shipped clients.

Upload the three packages, the unchanged manifest and `SHA256SUMS.txt.sig` together. Check the public release from both systems by setting `MATCHFRAME_VERIFY_PUBLIC_RELEASE` to the bare version, then running `cargo test --locked --release --bin MatchFrame optional_live_public_release_test -- --nocapture` on that version of the source.

## Submit a change

- Keep sports rules and field geometry in [src/sport.rs](src/sport.rs). Video I/O, projects, annotation rendering and the UI share the current project format.
- For changes to detection, tracking or event spotting, report a specific clip timestamp and the expected behavior. Treat automated labels as review candidates.
- Add a regression test first where possible. Include the commands you ran and identify any skipped checks.
- Use recordings and screenshots you have permission to share. Omit personal file paths, payment data, private projects, model binaries, logs containing personal information and installation directories.
- Preserve [third-party attributions](THIRD-PARTY.md) and check the [Apache License](LICENSE) before contributing.
