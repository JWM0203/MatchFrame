//! Project-local tags and coaching notes. The same event IDs drive review,
//! playback and export, including a coach's hand-ordered bookmark list.
use crate::{domain::*, media::*, sport::Action, spotting::is_pending};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const FREEZE: usize = 99;
pub const SELECTION: usize = 100;
pub const DEFAULT_FREEZE: u8 = 3;
pub const MAX_FREEZE: u8 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Attack,
    Defence,
    Transition,
}

impl Phase {
    pub const ALL: [Self; 3] = [Self::Attack, Self::Defence, Self::Transition];
    pub fn name(self) -> &'static str {
        match self {
            Self::Attack => "进攻",
            Self::Defence => "防守",
            Self::Transition => "转换",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    pub phase: Option<Phase>,
    pub subgroup: String,
}
impl Group {
    pub fn phase(p: Phase) -> Self {
        Self {
            phase: Some(p),
            subgroup: String::new(),
        }
    }
    pub fn contains(&self, e: &Event) -> bool {
        self.phase.is_none()
            || self.phase == e.group.phase
                && (self.subgroup.is_empty() || self.subgroup == e.group.subgroup)
    }
    pub fn unassigned(&self) -> bool {
        self.phase.is_none() && self.subgroup.is_empty()
    }
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
struct Chapter {
    note: String,
    groups: BTreeMap<String, String>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Coaching {
    summary: String,
    phases: BTreeMap<Phase, Chapter>,
}
impl Coaching {
    pub fn subgroups(&self, p: Phase) -> impl Iterator<Item = &String> {
        self.phases
            .get(&p)
            .into_iter()
            .flat_map(|c| c.groups.keys())
    }
    pub fn has_group(&self, g: &Group) -> bool {
        g.subgroup.is_empty()
            || g.phase
                .is_some_and(|p| self.subgroups(p).any(|s| s == &g.subgroup))
    }
    pub fn add_group(&mut self, phase: Phase, name: &str) -> Result<Group> {
        let name = name.trim();
        ensure!(
            valid_name(name)
                && !self
                    .subgroups(phase)
                    .any(|s| s.to_lowercase() == name.to_lowercase()),
            "小组名称为空、重复或太长"
        );
        self.phases
            .entry(phase)
            .or_default()
            .groups
            .insert(name.into(), String::new());
        Ok(Group {
            phase: Some(phase),
            subgroup: name.into(),
        })
    }
    pub fn note(&self, scope: &Group) -> &str {
        let Some(p) = scope.phase else {
            return &self.summary;
        };
        let Some(c) = self.phases.get(&p) else {
            return "";
        };
        if scope.subgroup.is_empty() {
            &c.note
        } else {
            c.groups.get(&scope.subgroup).map_or("", String::as_str)
        }
    }
    pub fn set_note(&mut self, scope: &Group, note: String) {
        let Some(p) = scope.phase else {
            self.summary = note;
            return;
        };
        let c = self.phases.entry(p).or_default();
        if scope.subgroup.is_empty() {
            c.note = note
        } else if let Some(s) = c.groups.get_mut(&scope.subgroup) {
            *s = note
        }
    }
}

fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= 24 && !s.chars().any(char::is_control)
}

impl Event {
    pub fn freeze(&self) -> Option<u8> {
        (self.kind == "freeze").then_some(self.freeze_seconds.unwrap_or(DEFAULT_FREEZE))
    }
}

impl Project {
    pub fn custom_action(&self, name: &str, lead: i32, tail: i32) -> Result<Action> {
        let name = name.trim();
        ensure!(
            valid_name(name)
                && !self
                    .actions
                    .iter()
                    .any(|a| a.name.trim().to_lowercase() == name.to_lowercase()),
            "标记名称为空、重复或太长"
        );
        ensure!(
            (0..=120).contains(&lead) && (1..=120).contains(&tail),
            "请检查名称与起止时刻"
        );
        let index = self.actions.len();
        ensure!(index < FREEZE, "自定义标记数量已达上限");
        let key = (1..)
            .map(|n| format!("custom_{n}"))
            .find(|k| !self.actions.iter().any(|a| &a.key == k))
            .unwrap();
        Ok(Action {
            key,
            name: name.into(),
            lead,
            tail,
        })
    }

    pub fn review_ids(&self, scope: &Group, bookmarks: bool) -> Vec<u64> {
        if bookmarks {
            if scope.unassigned() {
                return self.queue.clone();
            }
            let members: HashSet<_> = self
                .events
                .iter()
                .filter(|e| scope.contains(e))
                .map(|e| e.id)
                .collect();
            return self
                .queue
                .iter()
                .copied()
                .filter(|id| members.contains(id))
                .collect();
        }
        let mut events: Vec<_> = self
            .events
            .iter()
            .filter(|e| scope.contains(e) && !is_pending(e))
            .collect();
        events.sort_by_key(|e| e.t);
        events.into_iter().map(|e| e.id).collect()
    }

    // Only explicitly marked stills pause normal playback. Drawing-only pages
    // retain their separate export default and live presentation behaviour.
    pub fn freezes(&self, a: Tick, b: Tick) -> BTreeMap<Tick, Tick> {
        self.events
            .iter()
            .filter(|e| a <= e.t && e.t < b)
            .filter_map(|e| e.freeze().map(|s| (e.t, Tick::from(s) * SEC)))
            .collect()
    }
}
