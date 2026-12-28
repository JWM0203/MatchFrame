//! Drawing edits only replace the page they touch. Global edits can still
//! restore the project, including clips, queue and cross-page references.
use super::*;
use matchframe::domain::TrackedRegion;

pub(super) enum Change {
    Project(Box<Project>),
    Page(Tick, Option<Page>),
    Tracking(Tick, Option<Page>, Vec<Arc<TrackedRegion>>),
}
impl Change {
    pub(super) fn page(project: &Project, t: Tick) -> Self {
        Self::Page(t, project.pages.get(&t).cloned())
    }
    pub(super) fn tracking(project: &Project, t: Tick) -> Self {
        Self::Tracking(t, project.pages.get(&t).cloned(), project.regions.clone())
    }
    pub(super) fn swap(self, project: &mut Project) -> Self {
        match self {
            Self::Project(mut p) => {
                std::mem::swap(&mut *p, project);
                Self::Project(p)
            }
            Self::Page(t, prev) => Self::Page(t, swap_page(project, t, prev)),
            Self::Tracking(t, prev, layers) => {
                let next = swap_page(project, t, prev);
                let regions = std::mem::replace(&mut project.regions, layers);
                Self::Tracking(t, next, regions)
            }
        }
    }
}

fn swap_page(project: &mut Project, t: Tick, prev: Option<Page>) -> Option<Page> {
    match prev {
        Some(p) => project.pages.insert(t, p),
        None => project.pages.remove(&t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_undo_keeps_the_page_key_and_does_not_revert_other_frames_or_metadata() {
        let mut p = Project::new(&Football, "test".into(), Info::default(), String::new());
        let restore = Change::page(&p, 15);
        p.pages
            .entry(15)
            .or_default()
            .ink
            .push(Shape::new(Tool::Pass, [0., 0.], [0.5, 0.8], 1));
        p.pages
            .entry(30)
            .or_default()
            .ink
            .push(Shape::new(Tool::Ring, [0., 0.], [0.2, 0.2], 2));
        p.last = 55;
        let redo = restore.swap(&mut p);
        assert!(!p.pages.contains_key(&15));
        assert_eq!(p.pages[&30].ink.len(), 1);
        let _ = redo.swap(&mut p);
        assert_eq!(p.pages[&15].ink[0].tool, Tool::Pass);
        assert_eq!(p.last, 55);
    }
    #[test]
    fn tracked_group_and_source_rings_undo_together_across_frame_changes() {
        let mut p = Project::new(&Football, "test".into(), Info::default(), String::new());
        p.pages
            .entry(30)
            .or_default()
            .ink
            .push(Shape::new(Tool::Ring, [0., 0.], [0.2, 0.2], 0));
        let change = Change::tracking(&p, 30);
        p.pages.get_mut(&30).unwrap().ink.clear();
        p.regions.push(Arc::new(TrackedRegion {
            frames: Arc::new(vec![(30, vec![[0.1, 0.1]])]),
            line: false,
            beam: false,
            ..Default::default()
        }));
        p.last = 500;
        let redo = change.swap(&mut p);
        assert_eq!(p.pages[&30].ink.len(), 1);
        assert!(p.regions.is_empty());
        let _ = redo.swap(&mut p);
        assert!(p.pages[&30].ink.is_empty());
        assert_eq!(p.regions[0].start(), 30);
        assert_eq!(p.last, 500);
    }
    #[test]
    fn alternating_scope_revisions_remain_reversible() {
        let mut p = Project::new(&Football, "match".into(), Info::default(), String::new());
        let original = serde_json::to_vec(&p).unwrap();
        let first = Change::page(&p, 0);
        p.pages
            .entry(0)
            .or_default()
            .tokens
            .push(Token::new("9".into(), 0, [0., 0.], None));
        let second = Change::Project(Box::new(p.clone()));
        p.pages.clear();
        p.name = "clip".into();
        let changed = serde_json::to_vec(&p).unwrap();
        let redo_second = second.swap(&mut p);
        let redo_first = first.swap(&mut p);
        assert_eq!(serde_json::to_vec(&p).unwrap(), original);
        let _ = redo_first.swap(&mut p);
        let _ = redo_second.swap(&mut p);
        assert_eq!(serde_json::to_vec(&p).unwrap(), changed);
    }
}
