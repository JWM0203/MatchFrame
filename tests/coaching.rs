use matchframe::{coaching::*, domain::*, media::*, sport::*};

fn game() -> Project {
    Project::new(
        &Football,
        "test.mp4".into(),
        Info {
            w: 1920,
            h: 1080,
            num: 25,
            den: 1,
            dur: 40 * SEC,
            ..Default::default()
        },
        String::new(),
    )
}

#[test]
fn custom_tag_is_reusable_and_has_a_stable_key() {
    let mut p = game();
    let a = p.actions.len();
    p.actions
        .push(p.custom_action("  肋部前插  ", 8, 3).unwrap());
    assert!(p.custom_action("肋部前插", 1, 2).is_err());
    assert!(p.custom_action("传球", 1, 2).is_err());
    assert!(p.custom_action(" ", 1, 2).is_err());
    assert!(p.custom_action("a", -1, 2).is_err());
    let x = p.mark(SEC, a);
    let y = p.mark(12 * SEC, a);
    assert_eq!(p.event(x).unwrap().start, 0);
    assert_eq!(p.event(y).unwrap().end, 15 * SEC);
    assert_eq!(p.event(y).unwrap().kind, p.actions[a].key);
    p.validate().unwrap();
}

#[test]
fn review_layers_share_the_same_clips_without_altering_the_bookmarks() {
    let mut p = game();
    let atk = Group::phase(Phase::Attack);
    let a = p.coaching.add_group(Phase::Attack, " 左路 ").unwrap();
    let b = p.coaching.add_group(Phase::Defence, "左路").unwrap();
    assert!(p.coaching.add_group(Phase::Attack, "左路").is_err());
    assert!(p.coaching.add_group(Phase::Transition, " ").is_err());
    p.coaching.set_note(&Group::default(), "总评".into());
    p.coaching.set_note(&atk, "进攻评".into());
    p.coaching.set_note(&a, "小组评".into());
    for (t, g) in [(12, &a), (9, &b), (5, &atk), (15, &a)] {
        p.mark(t * SEC, 0);
        p.events.last_mut().unwrap().group = g.clone();
    }
    p.events[0].note = "片段评".into();
    p.queue = vec![4, 2, 1];
    let p: Project = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    p.validate().unwrap();
    assert_eq!(p.review_ids(&atk, false), vec![3, 1, 4]);
    assert_eq!(p.review_ids(&atk, true), vec![4, 1]);
    assert_eq!(p.review_ids(&a, false), vec![1, 4]);
    assert_eq!(p.review_ids(&b, false), vec![2]);
    assert_eq!(p.coaching.note(&Group::default()), "总评");
    assert_eq!(p.coaching.note(&atk), "进攻评");
    assert_eq!(p.coaching.note(&a), "小组评");
    assert_eq!(p.coaching.note(&b), "");
    assert_eq!(p.events[0].note, "片段评");
    assert!(p.csv().contains("左路"));
    assert_eq!(p.queue, vec![4, 2, 1]);
}

#[test]
fn per_freeze_holds_are_half_open_and_override_drawing_defaults_once() {
    let mut p = game();
    for (t, s) in [(8, 5), (3, 2)] {
        p.mark(t * SEC, FREEZE);
        p.events.last_mut().unwrap().freeze_seconds = Some(s);
    }
    for t in [3, 6] {
        p.pages.entry(t * SEC).or_default().ink.push(Shape::new(
            Tool::Pass,
            [0., 0.],
            [0.5, 0.5],
            0,
        ));
    }
    assert_eq!(
        p.holds(3 * SEC, 9 * SEC, SEC),
        vec![(3 * SEC, 2 * SEC), (6 * SEC, SEC), (8 * SEC, 5 * SEC)]
    );
    assert_eq!(p.holds(3 * SEC, 8 * SEC, 0), vec![(3 * SEC, 2 * SEC)]);
    assert!(p.holds(10 * SEC, 9 * SEC, SEC).is_empty());
    p.events[0].freeze_seconds = Some(0);
    assert!(p.validate().is_err());
}

#[test]
fn existing_projects_need_no_migration() {
    let mut p = game();
    p.mark(SEC, 0);
    p.mark(2 * SEC, FREEZE);
    let mut json = serde_json::to_value(&p).unwrap();
    json.as_object_mut().unwrap().remove("coaching");
    for e in json["events"].as_array_mut().unwrap() {
        let e = e.as_object_mut().unwrap();
        e.remove("group");
        e.remove("freeze_seconds");
    }
    let p: Project = serde_json::from_value(json).unwrap();
    p.validate().unwrap();
    assert_eq!(p.review_ids(&Group::default(), false), vec![1, 2]);
    assert_eq!(
        p.holds(0, 5 * SEC, SEC),
        vec![(2 * SEC, DEFAULT_FREEZE as i64 * SEC)]
    );
}
