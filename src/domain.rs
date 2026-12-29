//! Persistent data contains integral media time and normalized geometry only.
use crate::coaching::*;
use crate::{geo::*, media::*, sport::*};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::Arc,
};
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Tool {
    Select,
    Pass,
    Run,
    Ring,
    Area,
    View,
    Text,
    Erase,
    Box,
    Line,
    Marker,
    Poly,
    Dribble,
    Lob,
    Spotlight,
    Target,
}
impl Tool {
    pub fn caption(self) -> &'static str {
        match self {
            Self::Select => "移动与编辑　V",
            Self::Pass => "传球　A",
            Self::Run => "跑位　D",
            Self::Ring => "圈选　C",
            Self::Area => "强调区域　R",
            Self::View => "视野　S",
            Self::Text => "文字　T",
            Self::Erase => "擦除　E",
            Self::Box => "矩形",
            Self::Line => "连线",
            Self::Marker => "球员脚点",
            Self::Poly => "多边形",
            Self::Dribble => "带球",
            Self::Lob => "长传",
            Self::Spotlight => "聚光",
            Self::Target => "球员光环",
        }
    }
}
pub const PALETTE: [[u8; 3]; 6] = [
    [245, 249, 249],
    [255, 212, 103],
    [128, 242, 212],
    [105, 172, 255],
    [255, 115, 110],
    [190, 164, 255],
];
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub tool: Tool,
    pub a: P,
    pub b: P,
    pub bend: f32,
    pub color: usize,
    pub thick: f32,
    pub opacity: f32,
    pub text: String,
    pub angle: f32,
    pub points: Vec<P>,
}
impl Shape {
    pub fn new(tool: Tool, a: P, b: P, color: usize) -> Self {
        Self {
            tool,
            a,
            b,
            bend: if tool == Tool::Lob { -0.5 } else { 0. },
            color,
            thick: 3.7,
            opacity: 1.,
            text: String::new(),
            angle: 46.,
            points: vec![],
        }
    }
    pub fn shift(&mut self, dx: P) {
        let m = |p: &mut P| {
            p[0] += dx[0];
            p[1] += dx[1]
        };
        m(&mut self.a);
        m(&mut self.b);
        for v in &mut self.points {
            m(v)
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Token {
    pub name: String,
    pub team: usize,
    pub foot: Option<P>,
    pub home: P,
    pub plan: P,
}
impl Token {
    pub fn new(name: String, team: usize, home: P, foot: Option<P>) -> Self {
        Self {
            name,
            team,
            foot,
            home,
            plan: home,
        }
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Page {
    pub ink: Vec<Shape>,
    pub board: Vec<Shape>,
    pub tokens: Vec<Token>,
    pub pairs: Vec<(P, P)>,
}
impl Page {
    pub fn lines(&self, board: bool) -> &[Shape] {
        if board {
            &self.board
        } else {
            &self.ink
        }
    }
    pub fn lines_mut(&mut self, board: bool) -> &mut Vec<Shape> {
        if board {
            &mut self.board
        } else {
            &mut self.ink
        }
    }
    pub fn add_foot(&mut self, p: P, team: usize, number: String) -> usize {
        if let Some(i) = self
            .tokens
            .iter()
            .position(|t| t.foot.is_some_and(|q| dist(p, q) < 0.009))
        {
            return i;
        }
        let pos = Homography::fit(&self.pairs)
            .ok()
            .and_then(|h| h.on_field(p))
            .unwrap_or(p);
        self.tokens.push(Token::new(number, team, pos, Some(p)));
        self.tokens.len() - 1
    }
    pub fn calibrate(&mut self, c: Vec<(P, P)>) -> Result<usize> {
        let h = Homography::fit(&c)?;
        let mut count = 0;
        for tok in &mut self.tokens {
            if let Some(p) = tok.foot {
                if let Some(q) = h.on_field(p) {
                    if tok.home == tok.plan {
                        tok.plan = q
                    }
                    tok.home = q;
                    count += 1
                }
            }
        }
        self.pairs = c;
        Ok(count)
    }
    pub fn visible(&self, t: &Token) -> bool {
        match t.foot {
            None => true,
            Some(p) => {
                self.pairs.is_empty()
                    || Homography::fit(&self.pairs).is_ok_and(|h| h.on_field(p).is_some())
            }
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Role {
    pub role: String,
    pub participant: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Event {
    pub id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detection: Option<crate::spotting::Detection>,
    pub t: Tick,
    pub start: Tick,
    pub end: Tick,
    pub title: String,
    pub kind: String,
    pub action: String,
    pub team: String,
    pub player: String,
    pub note: String,
    #[serde(default, skip_serializing_if = "Group::unassigned")]
    pub group: Group,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freeze_seconds: Option<u8>,
    pub result: u8,
    pub parent: Option<u64>,
    pub roles: Vec<Role>,
    pub point: Option<P>,
}
impl Event {
    pub fn matches(&self, needle: &str) -> bool {
        let full = format!(
            "{} {} {} {} {}",
            self.title, self.action, self.player, self.team, self.note
        )
        .to_lowercase();
        needle.split_whitespace().all(|part| {
            let s = part.trim_end_matches('号').trim_start_matches('#');
            if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) {
                self.player
                    .split(|c: char| !c.is_ascii_digit())
                    .any(|n| n == s)
            } else {
                full.contains(&part.to_lowercase())
            }
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub name: String,
    pub sport_id: String,
    pub sport_version: u32,
    pub field: Option<P>,
    pub source: PathBuf,
    pub fingerprint: String,
    pub info: Info,
    pub last: Tick,
    pub actions: Vec<Action>,
    pub events: Vec<Event>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rejected: Vec<crate::spotting::Spot>,
    pub pages: BTreeMap<Tick, Page>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<std::sync::Arc<TrackedRegion>>,
    pub queue: Vec<u64>,
    #[serde(default)]
    pub coaching: Coaching,
    pub next: u64,
    pub teams: [String; 2],
    pub score: [u32; 2],
    pub show_score: bool,
}
pub type TrackSamples = Vec<(Tick, Vec<P>)>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TrackedRegion {
    pub frames: Arc<TrackSamples>,
    /// Inclusive first/last measured PTS. Trimming never discards raw samples.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<[Tick; 2]>,
    /// Original normalized player box dimensions for extension from a measured foot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sizes: Vec<P>,
    #[serde(default)]
    pub sealed: bool,
    pub line: bool,
    #[serde(default)]
    pub beam: bool,
    #[serde(default)]
    pub anchors: Vec<(Tick, usize)>,
}
impl TrackedRegion {
    pub fn append_ink(&self, t: Tick, ink: &mut Vec<Shape>) {
        let Some(i) = self.sample(t) else { return };
        let pts = &self.frames[i].1;
        if pts.len() == 1 {
            let mut spot = Shape::new(
                if self.beam {
                    Tool::Spotlight
                } else {
                    Tool::Target
                },
                pts[0],
                pts[0],
                1,
            );
            spot.angle = (seconds(t - self.start()) as f32 * 1.65) % std::f32::consts::TAU;
            spot.points = self.frames[..=i]
                .iter()
                .rev()
                .take_while(|f| f.0 >= self.start().max(t - SEC * 4 / 5))
                .map(|f| f.1[0])
                .collect();
            ink.push(spot);
            return;
        }
        let color = if self.line { 0 } else { 2 };
        if self.line {
            for pair in pts.windows(2) {
                let mut line = Shape::new(Tool::Line, pair[0], pair[1], color);
                line.thick = 3.2;
                ink.push(line)
            }
        } else {
            let mut tri = Shape::new(Tool::Poly, pts[0], pts[1], color);
            tri.points = pts.clone();
            tri.thick = 3.2;
            ink.push(tri);
        }
        for &[x, y] in pts {
            ink.push(Shape::new(
                Tool::Ring,
                [x - 0.013, y - 0.008],
                [x + 0.013, y + 0.008],
                color,
            ))
        }
    }

    pub fn start(&self) -> Tick {
        self.window.map_or_else(|| self.first(), |v| v[0])
    }
    pub fn first(&self) -> Tick {
        self.frames.first().map_or(-1, |f| f.0)
    }
    pub fn last(&self) -> Tick {
        self.frames.last().map_or(-1, |f| f.0)
    }
    pub fn trim(&mut self, start: Tick, until: Tick) -> Result<()> {
        let i = self.frames.partition_point(|(t, _)| *t < start);
        let j = self.frames.partition_point(|(t, _)| *t < until);
        ensure!(i + 2 <= j, "至少保留两帧");
        self.window =
            (i > 0 || j < self.frames.len()).then(|| [self.frames[i].0, self.frames[j - 1].0]);
        Ok(())
    }
    pub fn sample(&self, t: Tick) -> Option<usize> {
        if t < self.start() || t > self.end() {
            return None;
        }
        self.frames.binary_search_by_key(&t, |f| f.0).ok()
    }
    pub fn name(&self) -> &'static str {
        if self.line {
            "连线"
        } else if self.frames[0].1.len() == 1 {
            "锁定"
        } else {
            "三角"
        }
    }
    /// Taper a manual displacement over nearby measured samples. Earlier anchors are fixed.
    pub fn correct(&mut self, t: Tick, player: usize, to: P) {
        let Some(i) = self.sample(t) else { return };
        let Some(&from) = self.frames[i].1.get(player) else {
            return;
        };
        let mut low = t - SEC / 3;
        let mut high = t + SEC / 3;
        for &(key, j) in &self.anchors {
            if player == j && key != t {
                if key < t {
                    low = low.max(key)
                } else {
                    high = high.min(key)
                }
            }
        }
        for (time, pts) in Arc::make_mut(&mut self.frames) {
            if *time <= low || *time >= high {
                continue;
            }
            if *time == t {
                pts[player] = bound(to);
                continue;
            }
            let w = if *time < t {
                (*time - low) as f32 / (t - low) as f32
            } else {
                (high - *time) as f32 / (high - t) as f32
            };
            let [x, y] = pts[player];
            pts[player] = bound([x + w * (to[0] - from[0]), y + w * (to[1] - from[1])]);
        }
        if !self.anchors.contains(&(t, player)) {
            self.anchors.push((t, player))
        }
    }
    pub fn end(&self) -> Tick {
        self.window.map_or_else(|| self.last(), |v| v[1])
    }
    fn validate(&self, start: Tick, dur: Tick) -> Result<()> {
        ensure!(
            self.frames.len() >= 2
                && self.first() >= 0
                && self.last() < dur
                && start == self.start()
                && start < self.end()
                && self.sample(start).is_some()
                && self.sample(self.end()).is_some(),
            "没有足够的连续跟随帧"
        );
        let n = self.frames[0].1.len();
        ensure!(
            self.sizes.is_empty()
                || self.sizes.len() == n
                    && self.sizes.iter().flatten().all(|s| *s > 0. && *s <= 1.),
            "跟随框尺寸无效"
        );
        ensure!(
            if self.line {
                (2..=8).contains(&n)
            } else {
                n == 1 || n == 3
            },
            "跟随对象数不正确"
        );
        let mut prev = -1;
        for (t, points) in self.frames.iter() {
            ensure!(points.len() == n, "跟随对象不完整");
            ensure!(
                *t > prev && points.iter().flatten().all(|p| (0.0..=1.0).contains(p)),
                "跟随轨迹无效"
            );
            prev = *t;
        }
        Ok(())
    }
}
impl Project {
    pub fn new(s: &dyn Sport, path: PathBuf, info: Info, fingerprint: String) -> Self {
        let name = path
            .file_stem()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("{}战术板", s.name()));
        Self {
            version: 1,
            name,
            sport_id: s.id().into(),
            sport_version: 1,
            field: None,
            source: path,
            fingerprint,
            info,
            last: 0,
            actions: s.actions(),
            events: vec![],
            rejected: vec![],
            pages: BTreeMap::new(),
            regions: Vec::new(),
            queue: vec![],
            coaching: Coaching::default(),
            next: 1,
            teams: ["主队".into(), "客队".into()],
            score: [0; 2],
            show_score: false,
        }
    }
    pub fn sport(&self) -> &'static dyn Sport {
        sport(&self.sport_id).expect("validated sport module")
    }
    pub fn field(&self) -> Field {
        self.sport().field(self.field)
    }
    pub fn event(&self, id: u64) -> Option<&Event> {
        self.events.iter().find(|x| x.id == id)
    }
    pub fn mark(&mut self, t: Tick, i: usize) -> u64 {
        let action = self.actions.get(i).cloned().unwrap_or(Action {
            key: if i == FREEZE { "freeze" } else { "clip" }.into(),
            name: if i == FREEZE {
                "战术定格"
            } else {
                "自选片段"
            }
            .into(),
            lead: 6,
            tail: 4,
        });
        let t = t.clamp(0, self.info.dur.max(1) - 1);
        let id = self.next;
        self.next += 1;
        self.events.push(Event {
            id,
            t,
            start: (t - action.lead as i64 * SEC).max(0),
            end: (t + (action.tail as i64 * SEC).max(self.info.dt())).min(self.info.dur),
            title: action.name.clone(),
            freeze_seconds: (action.key == "freeze").then_some(DEFAULT_FREEZE),
            kind: action.key,
            action: action.name,
            ..Default::default()
        });
        id
    }
    pub fn remove(&mut self, ids: &[u64]) {
        self.events.retain(|e| !ids.contains(&e.id));
        self.queue.retain(|i| !ids.contains(i));
        for e in &mut self.events {
            if e.parent.is_some_and(|p| ids.contains(&p)) {
                e.parent = None
            }
        }
    }
    pub fn validate(&self) -> Result<()> {
        for r in &self.regions {
            r.validate(r.start(), self.info.dur)?
        }
        ensure!(
            self.version == 1 && self.sport_version == 1 && sport(&self.sport_id).is_some(),
            "无法编辑此运动工程或版本过新，原文件未修改"
        );
        ensure!(
            self.actions.len() >= 4 && self.info.dur > 0 && self.info.num > 0 && self.info.den > 0,
            "无效的工程配置"
        );
        let mut keys = HashSet::new();
        for e in &self.events {
            ensure!(
                keys.insert(e.id)
                    && self.sport().validate(e)
                    && e.end <= self.info.dur
                    && e.start >= 0
                    && self.coaching.has_group(&e.group)
                    && e.freeze_seconds
                        .is_none_or(|s| e.kind == "freeze" && (1..=MAX_FREEZE).contains(&s))
                    && e.result <= 2
                    && e.id < self.next,
                "事件时段或编号异常"
            );
        }
        ensure!(
            self.queue.iter().all(|x| keys.contains(x)),
            "讲评清单引用失效"
        );
        for p in self.pages.values() {
            ensure!(
                p.tokens.iter().all(|t| t.team <= 3)
                    && p.ink
                        .iter()
                        .chain(&p.board)
                        .all(|s| s.color < PALETTE.len()),
                "图示数据无效"
            );
        }
        Ok(())
    }
    pub fn set_region<T: Into<Vec<P>>>(&mut self, frames: Vec<(Tick, T)>) -> Result<()> {
        self.add_layer(
            frames.into_iter().map(|(t, p)| (t, p.into())).collect(),
            false,
        )
    }
    pub fn add_layer(&mut self, frames: Vec<(Tick, Vec<P>)>, line: bool) -> Result<()> {
        let r = TrackedRegion {
            frames: Arc::new(frames),
            line,
            ..Default::default()
        };
        r.validate(r.start(), self.info.dur)?;
        self.regions.push(r.into());
        Ok(())
    }
    // Only draw at measured PTS. A gap never carries a stale annotation.
    pub fn region_at(&self, t: Tick) -> Option<(Tick, &[P])> {
        self.regions
            .iter()
            .rev()
            .find_map(|r| r.sample(t).map(|i| (r.start(), r.frames[i].1.as_slice())))
    }
    pub fn region_ink(&self, t: Tick) -> Vec<Shape> {
        let mut ink = Vec::new();
        for r in &self.regions {
            r.append_ink(t, &mut ink);
        }
        ink
    }
    pub fn holds(&self, a: Tick, b: Tick, duration: Tick) -> Vec<(Tick, Tick)> {
        let mut holds = self.freezes(a, b);
        if duration > 0 && a < b {
            for (&t, page) in self.pages.range(a..b) {
                if !page.ink.is_empty() || page.tokens.iter().any(|v| v.foot.is_some()) {
                    holds.entry(t).or_insert(duration);
                }
            }
        }
        holds.into_iter().collect()
    }
    pub fn csv(&self) -> String {
        let mut out="\u{feff}比赛,名称,动作,球队,队员,结果,时刻（秒）,起点（秒）,终点（秒）,讲评顺序,备注,编号,上级事件,参与者,场地点,类型,战术分组,小组,定格秒数,总评,大组点评,小组点评\n".to_owned();
        let mut events: Vec<_> = self.events.iter().collect();
        events.sort_by_key(|e| e.t);
        for e in events {
            let position = self
                .queue
                .iter()
                .position(|x| *x == e.id)
                .map(|i| (i + 1).to_string())
                .unwrap_or_default();
            let mut row = vec![
                self.name.clone(),
                e.title.clone(),
                e.action.clone(),
                e.team.clone(),
                e.player.clone(),
                ["待定", "成功", "失败"][e.result as usize].into(),
            ];
            for t in [e.t, e.start, e.end] {
                row.push(format!("{:.7}", seconds(t)))
            }
            row.extend([
                position,
                e.note.clone(),
                e.id.to_string(),
                e.parent.map(|p| p.to_string()).unwrap_or_default(),
                e.roles
                    .iter()
                    .map(|r| format!("{} {}", r.role, r.participant))
                    .collect::<Vec<_>>()
                    .join("／"),
                e.point
                    .map(|p| format!("{:.4} {:.4}", p[0], p[1]))
                    .unwrap_or_default(),
            ]);
            row.extend([
                if e.freeze().is_some() {
                    "定格"
                } else {
                    "视频"
                }
                .into(),
                e.group.phase.map_or("", Phase::name).to_owned(),
                e.group.subgroup.clone(),
                e.freeze().map(|s| s.to_string()).unwrap_or_default(),
                self.coaching.note(&Group::default()).into(),
                e.group
                    .phase
                    .map(|p| self.coaching.note(&Group::phase(p)).to_owned())
                    .unwrap_or_default(),
                if e.group.subgroup.is_empty() {
                    String::new()
                } else {
                    self.coaching.note(&e.group).into()
                },
            ]);
            out.push_str(
                &row.into_iter()
                    .map(|v| {
                        let safe = if v.trim_start().starts_with(['=', '+', '-', '@']) {
                            "'"
                        } else {
                            ""
                        };
                        format!("\"{}{}\"", safe, v.replace('"', "\"\""))
                    })
                    .collect::<Vec<_>>()
                    .join(","),
            );
            out.push_str("\r\n");
        }
        out
    }
}
