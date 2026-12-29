//! Reproducible local tracking comparison. Requires the two original match fixtures.
use anyhow::Result;
use matchframe::{
    circles::CircleGroup,
    domain::{Page, Shape, Tool},
    media::*,
    tracking::*,
    vision::*,
};
use std::{path::Path, time::Instant};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let model = args.next().unwrap_or_else(|| "medium".to_string());
    let folder = args.next().map(std::path::PathBuf::from);
    let detector = Rf::load(&std::env::current_dir()?.join("models"), &model)?;
    let start = 6 * SEC;
    for (number, targets) in [
        (
            1,
            vec![
                [0.630659, 0.647653],
                [0.408513, 0.728092],
                [0.348705, 0.534932],
            ],
        ),
        (
            2,
            vec![
                [0.532444, 0.343670],
                [0.762523, 0.414246],
                [0.692694, 0.460944],
                [0.805893, 0.580356],
            ],
        ),
    ] {
        let file = format!("fixtures/match{number}.mp4");
        let path = Path::new(&file);
        let mut video = Video::new(path)?;
        let frame = video.at(start)?;
        let now = Instant::now();
        let detections = detector.detect(&frame.img, true)?;
        println!(
            "match{number} {model} candidates={} ms={}",
            detections.len(),
            now.elapsed().as_millis()
        );
        let mut page = Page::default();
        for [x, y] in targets {
            page.ink.push(Shape::new(
                Tool::Ring,
                [x - 0.02, y - 0.012],
                [x + 0.02, y + 0.012],
                0,
            ));
        }
        for n in 1..=page.ink.len() {
            let indices = (0..n).collect::<Vec<_>>();
            let selection = CircleGroup::capture(&page, &indices)?;
            let Ok(picks) = selection.players(&detections) else {
                println!("match{number} n={n} Missing");
                continue;
            };
            let mut frames = Vec::new();
            let start_clock = Instant::now();
            let reason = follow_stream(
                path,
                start,
                video.info.dur,
                &picks,
                &false.into(),
                |t, p| {
                    frames.push((t, p));
                    true
                },
            )?;
            let duration = frames.last().map_or(0, |(t, _)| {
                (t + video.info.dt()).min(video.info.dur) - start
            });
            println!(
                "match{number} n={n} count={} time={:.3} reason={reason:?} calc_ms={}",
                frames.len(),
                seconds(duration),
                start_clock.elapsed().as_millis()
            );
            if let Some(dir) = &folder {
                std::fs::create_dir_all(dir)?;
                std::fs::write(
                    dir.join(format!("{model}-{number}-{n}.json")),
                    serde_json::to_vec(&(picks, frames))?,
                )?;
            }
        }
    }
    Ok(())
}
