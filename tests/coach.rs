use matchframe::{domain::*, geo::*, media::*, sport::*, storage::*};
#[test]
fn measured_and_planned_are_distinct() {
    let mut p = Page::default();
    let i = p.add_foot([0.5, 0.5], 0, "7".into());
    let c = vec![
        ([0.25, 0.25], [0., 0.]),
        ([0.75, 0.25], [1., 0.]),
        ([0.25, 0.75], [0., 1.]),
        ([0.75, 0.75], [1., 1.]),
    ];
    p.calibrate(c).unwrap();
    p.tokens[i].plan = [0.25, 0.3];
    assert_eq!(p.tokens[i].home, [0.5, 0.5]);
    assert!(p.calibrate(vec![([0., 0.], [1., 1.]); 4]).is_err());
    assert_eq!(p.pairs.len(), 4);
    assert!(Homography::fit(&p.pairs)
        .unwrap()
        .on_field([0., 0.])
        .is_none());
}
#[test]
fn queue_uses_identity_and_explicit_results() {
    let mut p = Project::new(
        &Football,
        "a.mp4".into(),
        Info {
            w: 1920,
            h: 1080,
            dur: 120 * SEC,
            num: 25,
            den: 1,
            ..Default::default()
        },
        String::new(),
    );
    for k in 1..=10 {
        p.mark(k * SEC, 0);
        p.events.last_mut().unwrap().result = if k <= 6 {
            1
        } else if k <= 8 {
            2
        } else {
            0
        };
    }
    p.queue = vec![5, 3, 1];
    assert!(p
        .sport()
        .summarize(&p.events.iter().collect::<Vec<_>>())
        .contains("75%"));
    p.remove(&[1, 2, 5]);
    assert_eq!(p.queue, vec![3]);
    p.validate().unwrap();
    p.queue.push(1);
    assert!(p.validate().is_err());
}
#[test]
#[ignore = "requires fixtures/match1.mp4"]
fn media_test_does_not_overwrite_files() -> anyhow::Result<()> {
    let path = std::path::Path::new("fixtures/match1.mp4");

    let dir = tempfile::tempdir()?;
    let mut v = Video::new(path)?;
    let to = dir.path().join("untouched.mp4");
    let f = v.at(SEC)?;
    let r = v.at(f.t - 1)?;
    assert_eq!(r.end(), f.t);
    assert_eq!(*v.at(r.end())?.img, *f.img);
    std::fs::write(&to, b"existing")?;
    assert!(export_clip(path, &to, &v.info, 0, SEC, &false.into(), |_| {}).is_err());
    assert_eq!(std::fs::read(&to)?, b"existing");
    let empty = dir.path().join("cancel.mp4");
    assert!(export_clip(path, &empty, &v.info, 0, SEC, &true.into(), |_| {}).is_err());
    assert!(!empty.exists());
    assert_eq!(std::fs::read_dir(dir.path())?.count(), 1);
    Ok(())
}
#[test]
fn duplicate_names_are_distinct() -> anyhow::Result<()> {
    let d = tempfile::tempdir()?;
    let x = d.path().join("a");
    let y = d.path().join("b");
    std::fs::create_dir_all(&x)?;
    std::fs::create_dir_all(&y)?;
    let (a, b) = (x.join("相同名.mp4"), y.join("相同名.mp4"));
    std::fs::write(&a, b"A")?;
    std::fs::write(&b, b"B")?;
    assert_ne!(fingerprint(&a)?, fingerprint(&b)?);
    Ok(())
}
