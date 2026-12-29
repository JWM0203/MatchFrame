//! Exercise the detector-to-tracker handoff, not just cached reference boxes.
use anyhow::Result;
use matchframe::{
    circles::CircleGroup,
    domain::{Page, Shape, Tool},
    media::*,
    tracking::*,
    vision::*,
};
use std::path::Path;

#[test]
#[ignore = "requires fixtures/match1.mp4 and Medium weights"]
fn midfield_triangle_from_live_detections() -> Result<()> {
    let path = Path::new("fixtures/match1.mp4");
    let detector = Rf::load(&std::env::current_dir()?.join("models"), "medium")?;
    let start = 6 * SEC;
    let frame = Video::new(path)?.at(start)?;
    let detections = detector.detect(&frame.img, true)?;
    let mut page = Page::default();
    let selected = [
        [0.630659, 0.647653],
        [0.408513, 0.728092],
        [0.348705, 0.534932],
    ];
    for [x, y] in selected {
        page.ink.push(Shape::new(
            Tool::Ring,
            [x - 0.02, y - 0.012],
            [x + 0.02, y + 0.012],
            0,
        ));
    }
    let picks = CircleGroup::capture(&page, &[0, 1, 2])?.players(&detections)?;
    let mut frames = Vec::new();
    let reason = follow_stream(
        path,
        start,
        start + 6 * SEC,
        &picks,
        &false.into(),
        |time, points| {
            frames.push((time, points));
            true
        },
    )?;
    println!("{reason:?} {} frames", frames.len());
    assert_eq!(reason, StopReason::End);
    assert_eq!(frames.len(), 150);
    for (&[x, y], [u, v]) in frames[124]
        .1
        .iter()
        .zip([[533., 302.], [492., 298.], [369., 304.]])
    {
        assert!((x * 768. - u).hypot(y * 432. - v) < 9.);
    }
    Ok(())
}

#[test]
#[ignore = "requires fixtures/match1.mp4"]
fn navy_shirt_must_not_turn_into_the_halfway_line() -> Result<()> {
    // Pin the live Medium pick so this regression is independent of inference rounding.
    let pick = Candidate {
        x: 0.40843382,
        y: 0.72813785,
        w: 0.0216415,
        h: 0.06344819,
        score: 0.8152814,
    };
    let mut frames = 0;
    let reason = follow_stream(
        Path::new("fixtures/match1.mp4"),
        6 * SEC,
        30 * SEC,
        [pick],
        &false.into(),
        |_, points| {
            frames += 1;
            if frames == 125 {
                let [x, y] = points[0];
                assert!((x * 768. - 492.).hypot(y * 432. - 298.) < 9.);
            }
            true
        },
    )?;
    assert_eq!(reason, StopReason::Lost);
    assert!(
        (350..=425).contains(&frames),
        "drift check at frame {frames}"
    );
    Ok(())
}
