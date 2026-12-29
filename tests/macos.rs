#![cfg(target_os = "macos")]
use anyhow::Result;
use matchframe::{
    media::Video,
    spotting,
    vision::{Detector, Rf},
};
use std::{path::Path, sync::atomic::AtomicBool};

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
