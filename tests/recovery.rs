use anyhow::{Context, Result};
use image::{Rgba, RgbaImage};
use matchframe::{
    domain::{Project, Role, Shape, Tool, PALETTE},
    media::{Info, Video, SEC},
    sport::{Badminton, Football, Sport},
    storage::{fingerprint, png, Store},
};
use std::{fs, path::Path};

fn project(sport: &dyn Sport) -> Project {
    Project::new(
        sport,
        "离线录像.mp4".into(),
        Info {
            w: 1920,
            h: 1080,
            dur: 30 * SEC,
            num: 30_000,
            den: 1001,
            ..Default::default()
        },
        "offline".into(),
    )
}

#[test]
fn backup_is_an_independent_snapshot_with_exact_frame_keys() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut p = project(&Football);
    let t = 7 * SEC + 333_667;
    let id = p.mark(t, 99);
    p.queue.push(id);
    p.last = t;
    let page = p.pages.entry(t).or_default();
    page.add_foot([0.2, 0.4], 1, "11".into());
    page.tokens[0].plan = [0.7, 0.6];
    page.ink
        .push(Shape::new(Tool::Pass, [0.2, 0.4], [0.3, 0.5], 1));
    page.board
        .push(Shape::new(Tool::Run, [0.2, 0.4], [0.7, 0.6], 2));
    let mut db = Store::create(dir.path(), &p)?;
    let full = RgbaImage::from_pixel(8, 5, Rgba([190, 4, 0, 255]));
    let thumb = RgbaImage::from_pixel(2, 1, Rgba([70, 20, 0, 255]));
    let other = RgbaImage::from_pixel(2, 1, Rgba([0, 10, 200, 255]));
    db.put_frame(t, &png(&other)?, Some(&png(&full)?))?;
    db.put_frame(t, &png(&thumb)?, None)?;
    db.put_frame(t + 1, &png(&other)?, None)?;
    let backup = dir.path().join("讲评备份.mfcase");
    db.backup(&backup)?;
    let mut edited = p.clone();
    edited.remove(&[id]);
    edited.pages.clear();
    db.save(&edited)?;
    db.put_frame(t, &png(&other)?, Some(&png(&other)?))?;
    let original = db.path.clone();
    drop(db);

    let (_, current) = Store::load(&original)?;
    assert!(current.events.is_empty() && current.pages.is_empty());
    let (copy, restored) = Store::load(&backup)?;
    assert_eq!(serde_json::to_value(&restored)?, serde_json::to_value(&p)?);
    let key = restored.event(restored.queue[0]).unwrap().t;
    assert_eq!(copy.still(key, true), Some(full));
    assert_eq!(copy.still(key, false), Some(thumb));
    assert_eq!(copy.still(key + 1, true), Some(other));
    assert!(copy.still(key - 1, true).is_none());
    Ok(())
}

#[test]
fn backup_cannot_replace_an_existing_file_or_the_open_project() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let db = Store::create(dir.path(), &project(&Football))?;
    let target = dir.path().join("已有文件.mfcase");
    fs::write(&target, b"keep me")?;
    let before = fingerprint(&db.path)?;
    assert!(db.backup(&target).is_err());
    assert!(db.backup(&db.path).is_err());
    assert_eq!(fs::read(&target)?, b"keep me");
    assert_eq!(fingerprint(&db.path)?, before);
    Ok(())
}

#[test]
fn failed_edits_leave_the_last_valid_document_readable() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut p = project(&Football);
    p.mark(-SEC, 0);
    p.mark(p.info.dur, 1);
    assert_eq!(p.events[0].t, 0);
    assert_eq!(p.events[1].t, p.info.dur - 1);
    let mut db = Store::create(dir.path(), &p)?;
    let invalid: [fn(&mut Project); 7] = [
        |p| p.sport_version += 1,
        |p| p.info.den = 0,
        |p| p.events[1].id = p.events[0].id,
        |p| p.events[1].end = p.events[1].t,
        |p| p.events[0].result = 3,
        |p| p.next = p.events[1].id,
        |p| {
            p.pages.entry(0).or_default().board.push(Shape::new(
                Tool::Pass,
                [0.1, 0.3],
                [0.5, 0.9],
                PALETTE.len(),
            ))
        },
    ];
    for (i, change) in invalid.iter().enumerate() {
        let mut bad = p.clone();
        change(&mut bad);
        assert!(db.save(&bad).is_err(), "invalid edit {i} was accepted");
    }
    let path = db.path.clone();
    drop(db);
    let (_, saved) = Store::load(&path)?;
    assert_eq!(serde_json::to_value(&saved)?, serde_json::to_value(&p)?);
    Ok(())
}

#[test]
fn removing_a_badminton_rally_detaches_only_its_own_shots() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut p = project(&Badminton);
    let rally = p.mark(SEC, 0);
    let shot = p.mark(2 * SEC, 2);
    p.events[1].parent = Some(rally);
    p.events[1].point = Some([0.8, 0.1]);
    p.events[1].roles.push(Role {
        role: "接球".into(),
        participant: "乙".into(),
    });
    let next_rally = p.mark(10 * SEC, 0);
    let serve = p.mark(11 * SEC, 1);
    p.events[3].parent = Some(next_rally);
    p.queue = vec![serve, rally, shot];
    let mut db = Store::create(dir.path(), &p)?;
    p.remove(&[rally]);
    db.save(&p)?;
    let path = db.path.clone();
    drop(db);
    let (_, restored) = Store::load(&path)?;
    assert_eq!(restored.field().dimensions, [13.4, 6.1]);
    assert_eq!(restored.queue, [serve, shot]);
    assert_eq!(restored.event(serve).unwrap().parent, Some(next_rally));
    let detached = restored.event(shot).unwrap();
    assert_eq!(detached.parent, None);
    assert_eq!(detached.point, Some([0.8, 0.1]));
    assert_eq!(detached.roles[0].participant, "乙");
    Ok(())
}

#[test]
#[ignore = "requires fixtures/coach.mfcase and fixtures/match1.mp4"]
fn bundled_stills_match_the_video_at_each_marked_frame() -> Result<()> {
    let case = Path::new("fixtures/coach.mfcase");
    let source = Path::new("fixtures/match1.mp4");

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("demo.mfcase");
    fs::copy(case, &path)?;
    let (db, p) = Store::load(&path)?;
    assert_eq!(p.fingerprint, fingerprint(source)?);
    assert!(!p.events.is_empty());
    let mut video = Video::new(source)?;
    for e in p.events.iter().rev() {
        let frame = video.at(e.t)?;
        assert_eq!(frame.t, e.t);
        assert_eq!(video.at(frame.end() - 1)?.t, frame.t);
        if frame.end() < video.info.dur {
            assert_eq!(video.at(frame.end())?.t, frame.end());
        }
        let saved = db.still(e.t, true).context("missing full still")?;
        assert_eq!(saved.dimensions(), frame.img.dimensions());
        // Allow JPEG compression and minor differences between Windows decoders.
        let error: u64 = saved
            .as_raw()
            .iter()
            .zip(frame.img.as_raw())
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum();
        let mean = error as f64 / (saved.width() * saved.height() * 3) as f64;
        assert!(mean < 6., "wrong still at {}, mean RGB error {mean}", e.t);
    }
    Ok(())
}
