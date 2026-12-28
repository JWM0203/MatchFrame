use anyhow::{bail, Result};
use image::Rgba;
use matchframe::media::{export_annotated, export_lesson, Video, SEC};
use std::{
    cell::{Cell, RefCell},
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

fn verify_overlay(path: &Path, expect_audio: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let to = dir.path().join("带标注.mp4");
    let mut src = Video::new(path)?;
    assert_eq!(src.info.audio, expect_audio);
    let start = SEC + SEC / 7;
    let end = start + SEC / 2;
    let mut expected = Vec::new();
    let mut cursor = start;
    while cursor < end {
        let f = src.at(cursor)?;
        expected.push(f.t);
        cursor = f.end();
    }
    let first = src.at(start)?;
    let actual = RefCell::new(Vec::new());
    let progress = Cell::new(0.);
    let n = export_annotated(
        path,
        &to,
        &src.info,
        start,
        end,
        &AtomicBool::new(false),
        |p| {
            assert!((progress.get()..=1.0).contains(&p));
            progress.set(p);
        },
        |t, img| {
            if actual.borrow().is_empty() {
                assert_eq!(img.get_pixel(100, 100), first.img.get_pixel(100, 100));
            }
            actual.borrow_mut().push(t);
            let color = if t < start + SEC / 4 {
                [248, 8, 8, 255]
            } else {
                [8, 8, 248, 255]
            };
            for y in 8..72 {
                for x in 8..72 {
                    img.put_pixel(x, y, Rgba(color));
                }
            }
            Ok(())
        },
    )?;
    assert_eq!(actual.into_inner(), expected);
    assert_eq!(n, expected.len());
    assert_eq!(progress.get(), 1.0);
    let mut dst = Video::new(&to)?;
    assert_eq!(dst.info.audio, expect_audio);
    assert_eq!(dst.info.size(), src.info.size());
    let early = dst.at(0)?;
    let late = dst.at(SEC * 2 / 5)?;
    let red = early.img.get_pixel(32, 32).0;
    let blue = late.img.get_pixel(32, 32).0;
    assert!(
        red[0] > 195 && red[1] < 65 && red[2] < 65,
        "first patch {red:?}"
    );
    assert!(
        blue[2] > 195 && blue[0] < 65 && blue[1] < 65,
        "last patch {blue:?}"
    );
    println!("{path:?} frames={n} audio={expect_audio} first={red:?} last={blue:?}");
    Ok(())
}

#[test]
#[ignore = "requires fixtures/match1.mp4"]
fn annotated_match_uses_absolute_pts() -> Result<()> {
    let path = Path::new("fixtures/match1.mp4");
    verify_overlay(path, false)?;
    Ok(())
}

#[test]
#[ignore = "requires MATCHFRAME_SYNC_FIXTURE and MATCHFRAME_VFR_FIXTURE"]
fn annotated_audio_and_variable_rate() -> Result<()> {
    for (name, audio) in [
        ("MATCHFRAME_SYNC_FIXTURE", true),
        ("MATCHFRAME_VFR_FIXTURE", false),
    ] {
        let path = std::env::var_os(name).unwrap_or_else(|| panic!("missing {name}"));
        verify_overlay(Path::new(&path), audio)?;
    }
    Ok(())
}

// Optional external decoder only for the synthetic one-pulse-per-second fixture.
fn verify_pulses(path: &Path) -> Result<()> {
    let Some(ffmpeg) = std::env::var_os("MATCHFRAME_TEST_FFMPEG") else {
        return Ok(());
    };
    let decoded = std::process::Command::new(ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-vn", "-ac", "1", "-ar", "48000", "-f", "s16le", "pipe:1"])
        .output()?;
    assert!(
        decoded.status.success(),
        "{}",
        String::from_utf8_lossy(&decoded.stderr)
    );
    let pcm: Vec<_> = decoded
        .stdout
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs())
        .collect();
    let peak = |a: usize, b: usize| *pcm[48 * a..48 * b].iter().max().unwrap();
    let levels = [peak(190, 365), peak(960, 1340), peak(1690, 1865)];
    println!("before, held and resumed pulse peaks {levels:?}");
    assert!(levels[0] > 300 && levels[1] < 50 && levels[2] > 300);
    Ok(())
}

fn verify_freeze(path: &Path, audio: bool) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let to = dir.path().join("定格.mp4");
    let mut src = Video::new(path)?;
    let start = 3 * SEC / 4;
    let end = 245 * SEC / 100;
    let first = src.at(16 * SEC / 10)?.t;
    let second = src.at(22 * SEC / 10)?.t;
    let holds = [(first, SEC / 2), (second, SEC / 5)];
    let callbacks = Cell::new(0);
    let n = export_lesson(
        path,
        &to,
        &src.info,
        start,
        end,
        &AtomicBool::new(false),
        &holds,
        |_| {},
        |t, img| {
            callbacks.set(callbacks.get() + 1);
            let color = if t == first {
                [248, 8, 8, 255]
            } else if t == second {
                [8, 248, 8, 255]
            } else {
                [8, 8, 8, 255]
            };
            for y in 8..72 {
                for x in 8..72 {
                    img.put_pixel(x, y, Rgba(color));
                }
            }
            Ok(())
        },
    )?;
    assert!(n > callbacks.get());
    let mut dst = Video::new(&to)?;
    let expected = end - start + 7 * SEC / 10;
    assert!(
        (dst.info.dur - expected).abs() < SEC / 12,
        "duration {} expected {}",
        dst.info.dur,
        expected
    );
    assert_eq!(dst.info.audio, audio);
    let mut patch = |tick| -> Result<[u8; 4]> { Ok(dst.at(tick)?.img.get_pixel(32, 32).0) };
    assert!(patch(first - start - SEC / 10)?[0] < 64);
    assert!(patch(first - start + SEC / 10)?[0] > 195);
    assert!(patch(first - start + 4 * SEC / 10)?[0] > 195);
    assert!(patch(first - start + 6 * SEC / 10)?[0] < 64);
    assert!(patch(second - start + 6 * SEC / 10)?[1] > 195);
    assert!(patch(second - start + 8 * SEC / 10)?[1] < 64);
    println!(
        "freeze {path:?} audio={audio} duration={} frames={n} callbacks={}",
        dst.info.dur,
        callbacks.get()
    );
    if audio {
        verify_pulses(&to)?;
    }
    Ok(())
}

#[test]
#[ignore = "requires fixtures/match1.mp4 and optionally MATCHFRAME_SYNC_FIXTURE"]
fn two_freezes_shift_following_frames_and_sound() -> Result<()> {
    if let Some(path) = std::env::var_os("MATCHFRAME_SYNC_FIXTURE") {
        verify_freeze(Path::new(&path), true)?;
    }
    let path = Path::new("fixtures/match1.mp4");
    verify_freeze(path, false)?;
    Ok(())
}

#[test]
#[ignore = "requires fixtures/match1.mp4"]
fn overlay_failures_cannot_publish_or_overwrite() -> Result<()> {
    let path = Path::new("fixtures/match1.mp4");

    let dir = tempfile::tempdir()?;
    let to = dir.path().join("cancel.mp4");
    let mut info = Video::new(path)?.info;
    let stop = AtomicBool::new(false);
    let error = export_annotated(
        path,
        &to,
        &info,
        0,
        SEC,
        &stop,
        |_| {},
        |_, _| bail!("paint failed"),
    )
    .unwrap_err();
    assert!(error.to_string().contains("paint failed"), "{error:#}");
    assert!(!to.exists());
    let error = export_annotated(
        path,
        &to,
        &info,
        0,
        SEC,
        &stop,
        |_| {},
        |_, _| {
            stop.store(true, Ordering::Relaxed);
            Ok(())
        },
    )
    .unwrap_err();
    assert!(error.to_string().contains("取消"), "{error:#}");
    assert!(!to.exists());
    stop.store(false, Ordering::Relaxed);
    for invalid in [
        vec![(SEC, SEC)],
        vec![(0, 0)],
        vec![(0, SEC), (0, SEC)],
        vec![(SEC / 2, SEC), (SEC / 4, SEC)],
        vec![(0, i64::MAX)],
    ] {
        assert!(export_lesson(
            path,
            &to,
            &info,
            0,
            SEC,
            &stop,
            &invalid,
            |_| {},
            |_, _| unreachable!()
        )
        .is_err());
    }
    info.rot = 90;
    assert!(export_annotated(
        path,
        &to,
        &info,
        0,
        SEC,
        &stop,
        |_| {},
        |_, _| unreachable!()
    )
    .is_err());
    info.rot = 0;
    // A destination appearing between the initial check and final publish
    // must be protected too.
    let error = export_annotated(
        path,
        &to,
        &info,
        0,
        SEC / 5,
        &stop,
        |_| {},
        |t, _| {
            if t == 0 {
                std::fs::write(&to, b"keep me")?;
            }
            Ok(())
        },
    )
    .unwrap_err();
    assert!(
        error.downcast_ref::<std::io::Error>().is_some(),
        "{error:#}"
    );
    assert_eq!(std::fs::read(&to)?, b"keep me");
    assert!(export_annotated(
        path,
        &to,
        &info,
        0,
        SEC,
        &stop,
        |_| {},
        |_, _| unreachable!()
    )
    .is_err());
    assert_eq!(std::fs::read(&to)?, b"keep me");
    assert_eq!(std::fs::read_dir(dir.path())?.count(), 1);
    Ok(())
}
