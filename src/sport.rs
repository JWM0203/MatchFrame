//! Stable module IDs and event vocabulary. No dependency on the window or the detector.
use crate::domain::Event;
use serde::{Deserialize, Serialize};
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Action {
    pub key: String,
    pub name: String,
    pub lead: i32,
    pub tail: i32,
}
pub struct Field {
    pub dimensions: [f32; 2],
    pub landmarks: Vec<[f32; 2]>,
    pub lines: Vec<([f32; 2], [f32; 2])>,
    pub circles: Vec<([f32; 2], [f32; 2])>,
}
pub trait Sport: Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn field(&self, size: Option<[f32; 2]>) -> Field;
    fn vocabulary(&self) -> &'static [(&'static str, &'static str)];
    fn review_window(&self, _key: &str) -> (i32, i32) {
        (6, 4)
    }
    fn actions(&self) -> Vec<Action> {
        self.vocabulary()
            .iter()
            .map(|&(key, name)| {
                let (lead, tail) = self.review_window(key);
                Action {
                    key: key.into(),
                    name: name.into(),
                    lead,
                    tail,
                }
            })
            .collect()
    }
    fn validate(&self, e: &Event) -> bool {
        e.start <= e.t && e.t < e.end && !e.kind.trim().is_empty()
    }
    fn summarize(&self, events: &[&Event]) -> String {
        let ok = events.iter().filter(|e| e.result == 1).count();
        let n = events.iter().filter(|e| e.result != 0).count();
        if n == 0 {
            format!("{} 段", events.len())
        } else {
            format!(
                "{ok}／{n}  成功 {:.0}%　待定 {}",
                100. * ok as f32 / n as f32,
                events.len() - n
            )
        }
    }
}
pub struct Football;
pub struct Badminton;
pub fn sport(id: &str) -> Option<&'static dyn Sport> {
    match id {
        "football" => Some(&Football),
        "badminton" => Some(&Badminton),
        _ => None,
    }
}
impl Field {
    fn new(dimensions: [f32; 2]) -> Self {
        let mut f = Field {
            dimensions,
            landmarks: vec![],
            lines: vec![],
            circles: vec![],
        };
        f.boxed(0., 0., 1., 1.);
        f.line([0.5, 0.], [0.5, 1.]);
        f
    }
    fn line(&mut self, a: [f32; 2], b: [f32; 2]) {
        self.lines.push((a, b));
        for p in [a, b] {
            if !self.landmarks.contains(&p) {
                self.landmarks.push(p)
            }
        }
    }
    fn boxed(&mut self, x: f32, y: f32, u: f32, v: f32) {
        self.line([x, y], [u, y]);
        self.line([x, v], [u, v]);
        self.line([x, y], [x, v]);
        self.line([u, y], [u, v]);
    }
}
impl Sport for Football {
    fn review_window(&self, key: &str) -> (i32, i32) {
        if key == "goal" {
            (15, 6)
        } else {
            (6, 4)
        }
    }
    fn id(&self) -> &'static str {
        "football"
    }
    fn name(&self) -> &'static str {
        "足球"
    }
    fn vocabulary(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("pass", "传球"),
            ("shot", "射门"),
            ("tackle", "抢断"),
            ("set", "定位球"),
            ("transition", "攻防转换"),
            ("press", "压迫"),
            ("defend", "防守"),
            ("goal", "进球"),
        ]
    }
    fn field(&self, size: Option<[f32; 2]>) -> Field {
        let [w, h] = size.unwrap_or([105., 68.]);
        let mut f = Field::new([w, h]);
        let rad = [9.15 / w, 9.15 / h];
        f.circles.push(([0.5, 0.5], rad));
        f.landmarks
            .extend([[0.5, 0.5], [0.5, 0.5 - rad[1]], [0.5, 0.5 + rad[1]]]);
        for side in [0.0f32, 1.0] {
            let dir = 1. - 2. * side;
            for (d, span) in [(16.5, 40.32), (5.5, 18.32)] {
                f.boxed(
                    side,
                    0.5 - span / h / 2.,
                    side + dir * d / w,
                    0.5 + span / h / 2.,
                )
            }
            f.landmarks.push([side + dir * 11. / w, 0.5]);
            let angle = (5.5f32 / 9.15).acos();
            let pt = |a: f32| {
                [
                    side + dir * (11. + 9.15 * a.cos()) / w,
                    0.5 + 9.15 * a.sin() / h,
                ]
            };
            for i in 0..24 {
                f.lines.push((
                    pt(-angle + i as f32 * angle / 12.),
                    pt(-angle + (i + 1) as f32 * angle / 12.),
                ))
            }
        }
        f
    }
}
impl Sport for Badminton {
    fn id(&self) -> &'static str {
        "badminton"
    }
    fn name(&self) -> &'static str {
        "羽毛球"
    }
    fn vocabulary(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("rally", "回合"),
            ("serve", "发球"),
            ("hit", "击球"),
            ("fault", "失误"),
            ("point", "得分"),
        ]
    }
    fn field(&self, _: Option<[f32; 2]>) -> Field {
        let mut f = Field::new([13.4, 6.1]);
        for d in [0.76, 4.72] {
            let x = d / 13.4;
            for i in [x, 1. - x] {
                f.line([i, 0.], [i, 1.])
            }
        }
        for i in [0.46 / 6.1, 1. - 0.46 / 6.1] {
            f.line([0., i], [1., i])
        }
        f.line([0., 0.5], [4.72 / 13.4, 0.5]);
        f.line([1., 0.5], [1. - 4.72 / 13.4, 0.5]);
        f
    }
    fn summarize(&self, e: &[&Event]) -> String {
        format!(
            "{} 个回合　{} 次击球",
            e.iter().filter(|a| a.kind == "rally").count(),
            e.iter().filter(|a| a.kind == "hit").count()
        )
    }
}
