use matchframe::{
    domain::*,
    media::*,
    sport::{Badminton, Football},
    spotting::*,
    storage::*,
};
use std::{path::Path, sync::atomic::AtomicBool};

fn game() -> Project {
    Project::new(
        &Football,
        "90min.mp4".into(),
        Info {
            dur: 5400 * SEC,
            num: 25,
            den: 1,
            ..Default::default()
        },
        "".into(),
    )
}
fn candidate(t: i64, kind: &str, score: f32) -> Spot {
    Spot {
        t: t * SEC,
        kind: kind.into(),
        score,
        scoreboard: false,
    }
}

#[test]
fn default_goal_review_keeps_the_build_up_even_when_the_score_is_late() {
    let mut p = game();
    let mut goal = candidate(40, "goal", 0.02);
    goal.scoreboard = true;
    insert(&mut p, &[goal, candidate(80, "shot", 0.51)]);
    assert_eq!((p.events[0].start, p.events[0].end), (25 * SEC, 46 * SEC));
    assert_eq!((p.events[1].start, p.events[1].end), (74 * SEC, 84 * SEC));
}
#[test]
fn predictions_preserve_edits_custom_durations_and_other_sports() {
    let mut p = game();
    let manual = p.mark(4 * SEC, 1);
    p.queue.push(manual);
    p.events[0].title = "从边路起脚".into();
    p.events[0].note = "教练的备注".into();
    let keep = serde_json::to_string(&p.events[0]).unwrap();
    p.actions[7].lead = 13;
    let spots = [
        candidate(4, "shot", 0.97),
        candidate(60, "goal", 0.85),
        candidate(180, "shot", 0.7),
        candidate(179, "shot", 0.5),
        candidate(60, "pass", 0.9),
    ];
    let ids = insert(&mut p, &spots);
    assert_eq!(ids.len(), 2);
    assert_eq!(p.event(ids[0]).unwrap().start, 47 * SEC);
    assert_eq!(p.event(ids[1]).unwrap().t, 180 * SEC);
    assert_eq!(serde_json::to_string(&p.events[0]).unwrap(), keep);
    assert_eq!(p.queue, vec![manual]);
    assert!(insert(&mut p, &spots).is_empty());
    assert!(p.validate().is_ok());
    let mut other = Project::new(&Badminton, "".into(), p.info.clone(), "".into());
    assert!(insert(&mut other, &spots).is_empty());
}
#[test]
fn review_survives_reload_including_manual_reclassification() -> anyhow::Result<()> {
    let mut p = game();
    let spots = [candidate(1, "goal", 0.82), candidate(5399, "shot", 0.81)];
    assert_eq!(insert(&mut p, &spots).len(), 2);
    assert_eq!(p.events[0].start, 0);
    assert_eq!(p.events[1].end, 5400 * SEC);
    let e = &mut p.events[0];
    assert!(is_pending(e));
    e.kind = "shot".into();
    e.title = "手工校正".into();
    e.t = 9 * SEC;
    e.end = 13 * SEC;
    confirm(e);
    assert_eq!(e.title, "手工校正");
    let tmp = tempfile::tempdir()?;
    let db = Store::create(tmp.path(), &p)?;
    let file = db.path.clone();
    drop(db);
    let (_, mut loaded) = Store::load(&file)?;
    assert!(!is_pending(&loaded.events[0]));
    assert!(is_pending(&loaded.events[1]));
    assert!(insert(&mut loaded, &spots).is_empty());
    Ok(())
}
#[test]
fn no_bad_timestamps_or_scores_and_no_partial_export() -> anyhow::Result<()> {
    let mut p = game();
    let spots = [
        candidate(-1, "goal", 0.9),
        candidate(5400, "shot", 0.7),
        candidate(40, "shot", f32::NAN),
        candidate(123, "goal", 1.1),
    ];
    assert!(insert(&mut p, &spots).is_empty());
    let tmp = tempfile::tempdir()?;
    p.mark(5 * SEC, 1);
    let cancel = AtomicBool::new(true);
    assert!(export_clips(
        Path::new("unused"),
        &p.info,
        &p.events,
        tmp.path(),
        &cancel,
        |_| {}
    )
    .is_err());
    assert_eq!(tmp.path().read_dir()?.count(), 0);
    Ok(())
}
#[test]
fn rejects_survive_save_and_never_remove_coach_notes() -> anyhow::Result<()> {
    let mut p = game();
    let manual = p.mark(33 * SEC, 1);
    reject(&mut p, manual);
    let spots = [candidate(300, "goal", 0.85)];
    let id = insert(&mut p, &spots)[0];
    reject(&mut p, id);
    let mut p: Project = serde_json::from_str(&serde_json::to_string(&p)?)?;
    assert!(insert(&mut p, &spots).is_empty());
    assert_eq!(p.events.len(), 1);
    assert_eq!(p.events[0].id, manual);
    Ok(())
}
#[test]
#[ignore = "requires fixtures/match1.mp4"]
fn grouped_export_reopens_and_never_overwrites() -> anyhow::Result<()> {
    let path = Path::new("fixtures/match1.mp4");
    let info = Video::new(path)?.info;
    let mut p = game();
    p.info = info;
    insert(
        &mut p,
        &[candidate(2, "shot", 0.9), candidate(14, "goal", 0.8)],
    );
    for e in &mut p.events {
        e.start = e.t;
        e.end = e.t + SEC;
        e.title = "../folder?：test".into();
    }
    let tmp = tempfile::tempdir()?;
    let mut paths = vec![];
    for _ in 0..2 {
        let out = export_clips(path, &p.info, &p.events, tmp.path(), &false.into(), |_| {})?;
        assert!(out.starts_with(tmp.path()));
        for kind in ["射门", "进球"] {
            let file = out.join(kind).read_dir()?.next().unwrap()?.path();
            assert_eq!(file.extension().unwrap(), "mp4");
            let mut clip = Video::new(&file)?;
            assert!((clip.info.dur - SEC).abs() < SEC / 10);
            clip.at(0)?;
        }
        paths.push(out);
    }
    assert_ne!(paths[0], paths[1]);
    Ok(())
}
