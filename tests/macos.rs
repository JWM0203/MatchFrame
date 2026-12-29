#![cfg(target_os = "macos")]
use anyhow::Result;
use matchframe::{
    media::{Video, SEC},
    spotting,
    tracking::{follow_stream, StopReason},
    vision::{Candidate, Detector, Rf},
};
use std::{path::Path, sync::atomic::AtomicBool};

#[test]
#[ignore = "requires FFmpeg with libx264"]
fn follow_across_variable_frame_intervals() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("pan.mp4");
    let scene = concat!(
        "color=0x3c822d:s=320x180:r=25:d=0.48[grass];",
        "color=0x323232:s=16x40:r=25:d=0.48,",
        "drawbox=x=0:y=6:w=16:h=14:c=red:t=fill,",
        "drawbox=x=0:y=0:w=16:h=6:c=orange:t=fill[shirt];",
        "[grass][shirt]overlay=x='72+8*t*25':y=80"
    );
    let status = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", scene])
        .args(["-vf", "select='not(between(n,4,5)+between(n,8,9))'"])
        .args(["-fps_mode", "vfr", "-c:v", "libx264", "-bf", "0"])
        .arg(&path)
        .status()?;
    assert!(status.success());
    let player = Candidate {
        x: 80. / 320.,
        y: 100. / 180.,
        w: 16. / 320.,
        h: 40. / 180.,
        score: 1.,
    };
    let mut seen = Vec::new();
    let reason = follow_stream(&path, 0, SEC, [player], &false.into(), |time, feet| {
        seen.push((time, feet[0][0] * 320.));
        true
    })?;
    assert_eq!(reason, StopReason::End, "{seen:?}");
    assert_eq!(seen.len(), 8);
    for ((time, center), index) in seen.into_iter().zip([0, 1, 2, 3, 6, 7, 10, 11]) {
        assert_eq!(time, index * SEC / 25);
        assert!((center - (80 + 8 * index) as f32).abs() <= 2.);
    }
    Ok(())
}

#[test]
#[ignore = "requires macOS models and fixtures/match1.mp4"]
fn local_inference() -> Result<()> {
    let path = Path::new("fixtures/match1.mp4");
    let models = Path::new("models");
    let mut video = Video::new(path)?;
    let frame = video.at(0)?;
    for name in ["nano", "medium"] {
        let detector = Rf::load(models, name)?;
        let candidates = detector.detect(&frame.img, false)?;
        assert!(candidates.iter().all(|item| item.score.is_finite()));
    }
    let trace = spotting::scan(path, &video.info, models, &AtomicBool::new(false), |_| {})?;
    assert!(!trace.times.is_empty());
    assert!(trace.times.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(trace.times.len(), trace.probabilities.len());
    Ok(())
}
