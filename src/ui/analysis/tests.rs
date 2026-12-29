use super::*;
use matchframe::spotting::Detection;

fn fixture() -> Project {
    let mut project = Project::new(
        &Football,
        PathBuf::from("test.mp4"),
        Info {
            dur: 120 * SEC,
            num: 25,
            den: 1,
            ..Default::default()
        },
        String::new(),
    );
    for (sec, action, pending) in [(20, 7, true), (15, 1, false), (5, 1, true), (50, 7, true)] {
        project.mark(sec * SEC, action);
        let e = project.events.last_mut().unwrap();
        if pending {
            e.detection = Some(Detection {
                source: Spot {
                    t: e.t,
                    kind: e.kind.clone(),
                    score: 0.82,
                    scoreboard: false,
                },
                pending: true,
            });
            e.title = format!("待确认 · {}", e.action);
        }
        e.team = if sec == 50 { "蓝队" } else { "白队" }.into();
    }
    project
}

#[test]
fn filters_order_by_timestamp_and_keep_manual_events() {
    let p = fixture();
    let ids = |filter: ClipFilter, search: &str| filter.ids(&p, search, None);
    assert_eq!(ids(ClipFilter::All, ""), vec![3, 2, 1, 4]);
    assert_eq!(ids(ClipFilter::Pending, ""), vec![3, 1, 4]);
    assert_eq!(ids(ClipFilter::Action("goal".into()), "白队"), vec![1]);
    assert_eq!(ids(ClipFilter::Action("shot".into()), ""), vec![3, 2]);
    assert_eq!(ids(ClipFilter::Pending, "蓝队"), vec![4]);
}

#[test]
fn localized_search_preserves_raw_events_and_player_number_filters() {
    let mut p = fixture();
    p.events[0].player = "17".into();
    p.events[0].note = "远射".into();
    let original = serde_json::to_vec(&p).unwrap();
    language::set_language(Language::En);
    assert_eq!(ClipFilter::All.ids(&p, "gOAl 白队 #17", None), vec![1]);
    assert_eq!(ClipFilter::All.ids(&p, "goal 远射", None), vec![1]);
    assert_eq!(ClipFilter::All.ids(&p, "pending shot", None), vec![3]);
    assert!(ClipFilter::All.ids(&p, "goal #7", None).is_empty());
    assert_eq!(ClipFilter::All.ids(&p, "进球", None), vec![1, 4]);
    language::set_language(Language::Tw);
    assert_eq!(ClipFilter::All.ids(&p, "進球", None), vec![1, 4]);
    language::set_language(Language::Zh);
    assert_eq!(serde_json::to_vec(&p).unwrap(), original);
}

#[test]
fn batch_obeys_visible_selection_and_review_order() {
    let mut p = fixture();
    p.queue = vec![4, 1];
    let filter = ClipFilter::Action("goal".into());
    let attack = Group::phase(Phase::Attack);
    p.events[3].group = attack.clone();
    let batch = |scope, marked| batch_ids(&p, &filter, "", &marked, scope);
    assert_eq!(batch(None, HashSet::new()), vec![1, 4]);
    assert_eq!(batch(None, HashSet::from([4, 2])), vec![4]);
    assert!(batch(None, HashSet::from([2])).is_empty());
    assert_eq!(batch(Some(&attack), HashSet::new()), vec![4]);
    assert!(batch(Some(&attack), HashSet::from([1])).is_empty());
    assert_eq!(p.review_ids(&Group::default(), true), vec![4, 1]);
}

#[test]
fn decisions_advance_only_within_pending_and_wrap() {
    let mut p = fixture();
    let visible = ClipFilter::All.ids(&p, "", None);
    assert_eq!(next_pending(&p, &visible, 3), Some(1));
    assert_eq!(next_pending(&p, &visible, 4), Some(3));
    assert_eq!(next_pending(&p, &[3, 2], 3), None);
    assert_eq!(next_pending(&p, &[], 3), None);
    assert_eq!(next_pending(&p, &visible, 999), None);
    spotting::confirm(&mut p.events[0]);
    assert_eq!(next_pending(&p, &visible, 3), Some(4));
}

#[test]
fn reclassifying_preserves_custom_titles_and_original_model_label() {
    let p = fixture();
    let mut event = p.events[0].clone();
    set_action(&mut event, "shot", "射门");
    spotting::confirm(&mut event);
    assert_eq!(event.kind, "shot");
    assert_eq!(event.title, "射门");
    assert_eq!(event.detection.as_ref().unwrap().source.kind, "goal");
    assert!(!spotting::is_pending(&event));
    let mut renamed = p.events[0].clone();
    renamed.title = "反击 · 起脚".into();
    set_action(&mut renamed, "shot", "射门");
    spotting::confirm(&mut renamed);
    assert_eq!(renamed.title, "反击 · 起脚");
}

#[test]
fn cancelling_disarms_results_even_when_the_worker_races_the_click() {
    let (tx, rx) = ch::bounded(1);
    let job = Scan::new(rx);
    tx.send(Ok((
        vec![Spot {
            t: SEC,
            kind: "shot".into(),
            score: 0.9,
            scoreboard: false,
        }],
        Duration::ZERO,
    )))
    .unwrap();
    let cancelled = job.cancel.clone();
    drop(job);
    assert!(cancelled.load(Ordering::Relaxed));
    assert!(tx.send(Ok((vec![], Duration::ZERO))).is_err());
}

#[test]
fn rejection_survives_reload_but_removing_a_manual_clip_does_not_block_detection() {
    let mut p = fixture();
    p.queue = vec![1, 2, 3];
    remove_clips(&mut p, &[1, 2]);
    let mut reopened: Project = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
    assert_eq!(reopened.queue, vec![3]);
    let ids = spotting::insert(
        &mut reopened,
        &[
            Spot {
                kind: "goal".into(),
                t: 20 * SEC,
                score: 0.9,
                scoreboard: false,
            },
            Spot {
                kind: "shot".into(),
                t: 15 * SEC,
                score: 0.8,
                scoreboard: false,
            },
        ],
    );
    assert_eq!(ids.len(), 1);
    assert_eq!(reopened.event(ids[0]).unwrap().kind, "shot");
}
