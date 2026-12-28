use matchframe::{domain::*, media::*, sport::Football, storage::Store};

fn demo() -> Project {
    Project::new(
        &Football,
        "match.mp4".into(),
        Info {
            dur: 8 * SEC,
            num: 25,
            den: 1,
            ..Default::default()
        },
        String::new(),
    )
}

#[test]
fn tracked_region_uses_exact_pts_survives_backup_and_never_bridges_a_gap() -> anyhow::Result<()> {
    let mut project = demo();
    let first = [[0.3, 0.4], [0.5, 0.6], [0.7, 0.3]];
    let next = [[0.4, 0.4], [0.55, 0.67], [0.67, 0.34]];
    let dt = SEC / 25;
    project.set_region(vec![(0, first), (dt, next), (dt * 3, first)])?;
    assert_eq!(project.region_at(dt), Some((0, next.as_slice())));
    assert!(project.region_at(dt * 2).is_none());
    assert!(project.region_at(dt * 4).is_none());
    let a = project.region_ink(dt);
    assert_eq!(a.len(), 4);
    assert_eq!(a[0].points, next);
    assert_eq!(a[0].tool, Tool::Poly);
    assert!(project.pages.is_empty());
    let dir = tempfile::tempdir()?;
    let db = Store::create(dir.path(), &project)?;
    let file = dir.path().join("copy.mfcase");
    db.backup(&file)?;
    let (_, loaded) = Store::load(&file)?;
    assert_eq!(loaded.region_at(dt), Some((0, next.as_slice())));
    Ok(())
}

#[test]
fn overlays_can_coexist_but_never_accept_invalid_or_non_chronological_data() {
    let mut p = demo();
    let a = [[0.25, 0.35], [0.54, 0.43], [0.66, 0.59]];
    let dt = SEC / 25;
    assert!(p
        .set_region(vec![(0, a), (dt, [[f32::NAN, 0.4]; 3])])
        .is_err());
    assert!(p.set_region(vec![(4, a), (4, a)]).is_err());
    assert!(p.set_region(vec![(dt, a), (0, a)]).is_err());
    assert!(p.set_region(vec![(0, a), (9 * SEC, a)]).is_err());
    assert!(p.regions.is_empty());
    p.set_region(vec![(0, a), (dt, a), (dt * 2, a)]).unwrap();
    assert!(p.set_region(vec![(dt, [a[0]]), (dt * 3, [a[0]])]).is_ok());
    assert_eq!(p.region_ink(dt).len(), 5);
    assert_eq!(p.region_ink(dt)[4].tool, Tool::Target);
    let d = [[0.5, 0.4], [0.6, 0.7]];
    p.add_layer(vec![(dt, d.to_vec()), (dt * 2, d.to_vec())], true)
        .unwrap();
    assert_eq!(p.region_ink(dt).len(), 8);
    assert!(p
        .add_layer(vec![(dt, d.to_vec()), (dt * 2, a.to_vec())], true)
        .is_err());
    assert!(p.set_region(vec![(3 * dt, a), (4 * dt, a)]).is_ok());
    assert_eq!(p.regions.len(), 4);
}

#[test]
fn moving_ring_can_change_style_and_repair_only_the_local_interval() {
    let mut p = demo();
    let dt = SEC / 25;
    p.set_region((0..25).map(|i| (i * dt, [[0.5, 0.6]])).collect())
        .unwrap();
    let unedited = p.clone();
    let r = std::sync::Arc::make_mut(&mut p.regions[0]);
    r.correct(dt * 10, 0, [0.55, 0.65]);
    r.correct(dt * 12, 0, [0.53, 0.61]);
    r.beam = true;
    assert_eq!(p.region_at(dt * 10).unwrap().1[0], [0.55, 0.65]);
    assert_eq!(p.region_at(dt * 12).unwrap().1[0], [0.53, 0.61]);
    assert_eq!(p.region_at(0).unwrap().1[0], [0.5, 0.6]);
    assert_eq!(p.region_at(dt * 24).unwrap().1[0], [0.5, 0.6]);
    assert_eq!(p.region_ink(dt)[0].tool, Tool::Spotlight);
    assert_eq!(unedited.region_ink(dt)[0].tool, Tool::Target);
    assert_ne!(
        unedited.region_ink(dt)[0].angle,
        unedited.region_ink(dt * 2)[0].angle
    );
    assert_eq!(unedited.region_at(dt * 10).unwrap().1[0], [0.5, 0.6]);
}
#[test]
fn v1_project_without_dynamic_regions_remains_readable() {
    let mut raw = serde_json::to_value(demo()).unwrap();
    raw.as_object_mut().unwrap().remove("regions");
    let project: Project = serde_json::from_value(raw).unwrap();
    assert!(project.regions.is_empty());
    project.validate().unwrap();
}

#[test]
fn trim_uses_measured_samples_persists_and_is_reversible_without_copying() -> anyhow::Result<()> {
    let mut p = demo();
    let dt = SEC / 25;
    p.set_region((0..25).map(|i| (i * dt, [[0.4, 0.5]])).collect())?;
    let before = p.clone();
    let r = std::sync::Arc::make_mut(&mut p.regions[0]);
    r.trim(3 * dt, 13 * dt)?;
    assert!(std::sync::Arc::ptr_eq(&r.frames, &before.regions[0].frames));
    assert_eq!((r.start(), r.end()), (3 * dt, 12 * dt));
    assert!(r.sample(2 * dt).is_none());
    assert!(r.sample(13 * dt).is_none());
    assert!(r.trim(dt, dt + 1).is_err());
    assert_eq!(r.start(), 3 * dt);
    assert_eq!(p.region_ink(3 * dt)[0].points.len(), 1);
    let mut q: Project = serde_json::from_str(&serde_json::to_string(&p)?)?;
    q.validate()?;
    assert!(q.region_ink(2 * dt).is_empty());
    let r = std::sync::Arc::make_mut(&mut q.regions[0]);
    r.trim(0, SEC)?;
    assert!(r.sample(24 * dt).is_some());
    assert_eq!(before.regions[0].start(), 0);
    Ok(())
}

#[test]
fn corrupted_visibility_cannot_hide_invalid_underlying_samples() {
    let mut p = demo();
    p.set_region((0..5).map(|i| (i * SEC, [[0.4, 0.5]])).collect())
        .unwrap();
    let r = std::sync::Arc::make_mut(&mut p.regions[0]);
    r.window = Some([SEC, 5 * SEC]);
    assert!(p.validate().is_err());
    let r = std::sync::Arc::make_mut(&mut p.regions[0]);
    r.window = Some([SEC, 2 * SEC]);
    std::sync::Arc::make_mut(&mut r.frames)[4].0 = 8 * SEC;
    assert!(p.validate().is_err());
}
