use matchframe::{
    circles::{CircleGroup, CircleSelection},
    domain::{Page, Project, Shape, Tool},
    media::{Info, SEC},
    sport::Football,
    vision::Candidate,
};

fn ring(x: f32, y: f32) -> Shape {
    Shape::new(
        Tool::Ring,
        [x - 0.031, y - 0.019],
        [x + 0.031, y + 0.019],
        2,
    )
}
fn person(x: f32) -> Candidate {
    Candidate {
        x,
        y: 0.45,
        w: 0.02,
        h: 0.08,
        score: 0.88,
    }
}
fn page() -> Page {
    Page {
        ink: vec![
            ring(0.2, 0.45),
            Shape::new(Tool::Pass, [0.2, 0.3], [0.4, 0.5], 0),
            ring(0.5, 0.49),
            ring(0.7, 0.46),
            ring(0.9, 0.46),
        ],
        ..Page::default()
    }
}

#[test]
fn consecutive_marks_toggle_and_reindex_without_duplicates() {
    let mut sel = CircleSelection::default();
    for i in [2, 0, 3, 0, 0] {
        sel.toggle(i).unwrap();
    }
    assert_eq!(sel.indices(), &[2, 3, 0]);
    sel.removed(0);
    assert_eq!(sel.indices(), &[1, 2]);
    for i in 3..9 {
        sel.toggle(i).unwrap();
    }
    assert!(sel.toggle(9).is_err());
    assert_eq!(sel.indices().len(), 8);
    sel.toggle(2).unwrap();
    sel.toggle(9).unwrap();
}

#[test]
fn match_torso_feet_and_dragged_rings_in_click_order_not_detection_order() {
    let mut page = page();
    page.ink[0].a[0] = 0.23;
    page.ink[0].b = [0.17, 0.47];
    let g = CircleGroup::capture(&page, &[3, 0, 2]).unwrap();
    let matched = g.players(&[person(0.5), person(0.2), person(0.7)]).unwrap();
    assert_eq!(
        matched.iter().map(|b| b.x).collect::<Vec<_>>(),
        [0.7, 0.2, 0.5]
    );
    assert!(g.players(&[person(0.6), person(0.7), person(0.2)]).is_err());
}

#[test]
fn reject_empty_duplicate_missing_and_ambiguous_players() {
    let mut p = page();
    for ids in [&[][..], &[0, 0], &[1], &[100]] {
        assert!(CircleGroup::capture(&p, ids).is_err());
    }
    p.ink[2] = ring(0.203, 0.49);
    let g = CircleGroup::capture(&p, &[0, 2]).unwrap();
    assert!(g.players(&[person(0.2), person(0.6)]).is_err());
    let g = CircleGroup::capture(&p, &[0]).unwrap();
    assert!(g.players(&[person(0.19), person(0.21)]).is_err());
    assert!(g.players(&[]).is_err());
}

#[test]
fn static_triangle_and_open_chain_keep_source_circles_and_drawing_order() {
    let p = page();
    let g = CircleGroup::capture(&p, &[2, 0, 3]).unwrap();
    let chain = g.still(true).unwrap();
    assert_eq!(chain.len(), 2);
    assert_eq!(chain[0].tool, Tool::Line);
    assert_eq!(chain[0].b, chain[1].a);
    assert!(chain[0].a[0] > chain[0].b[0]);
    let tri = g.still(false).unwrap();
    assert_eq!(tri.len(), 1);
    assert_eq!(tri[0].tool, Tool::Poly);
    assert_eq!(tri[0].points, [chain[0].a, chain[0].b, chain[1].b]);
    assert!(CircleGroup::capture(&p, &[0, 2])
        .unwrap()
        .still(false)
        .is_err());
}

#[test]
fn conversion_is_atomic_and_only_consumes_selected_rings() {
    let mut p = Project::new(
        &Football,
        "test.mp4".into(),
        Info {
            w: 1920,
            h: 1080,
            dur: 8 * SEC,
            num: 25,
            den: 1,
            ..Default::default()
        },
        String::new(),
    );
    let src = page();
    let g = CircleGroup::capture(&src, &[3, 0, 2]).unwrap();
    p.pages.insert(SEC, src.clone());
    let pts = vec![[0.7, 0.49], [0.2, 0.49], [0.5, 0.49]];
    let path = vec![(SEC, pts.clone()), (SEC + SEC / 25, pts.clone())];
    assert!(g.commit(&mut p, SEC, vec![(SEC, pts)], false).is_err());
    assert_eq!(p.pages[&SEC], src);
    p.pages.get_mut(&SEC).unwrap().ink[3].shift([0.01, 0.]);
    assert!(g.commit(&mut p, SEC, path.clone(), false).is_err());
    assert!(p.regions.is_empty());
    p.pages.insert(SEC, src.clone());
    g.commit(&mut p, SEC, path, false).unwrap();
    assert_eq!(p.regions.len(), 1);
    assert_eq!(p.pages[&SEC].ink, [src.ink[1].clone(), src.ink[4].clone()]);
}
