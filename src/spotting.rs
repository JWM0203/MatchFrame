//! Local event spotting. The detector never sees the user's saved events.
use crate::{
    domain::{Event, Project},
    media::{export_clip, Info, Tick, SEC},
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spot {
    pub t: Tick,
    pub kind: String,
    pub score: f32,
    #[serde(default)]
    pub scoreboard: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Detection {
    pub source: Spot,
    pub pending: bool,
}
pub fn is_pending(e: &Event) -> bool {
    e.detection.as_ref().is_some_and(|d| d.pending)
}
pub fn confirm(e: &mut Event) {
    if let Some(d) = &mut e.detection {
        d.pending = false;
        if let Some(title) = e.title.strip_prefix("待确认 · ") {
            e.title = title.to_owned();
        }
    }
}
mod inference;
mod scoreboard;
pub use inference::{scan, Trace};
pub fn analyze(
    path: &Path,
    info: &Info,
    models: &Path,
    cancel: &AtomicBool,
    progress: impl Fn(f32),
) -> Result<Vec<Spot>> {
    let trace = scan(path, info, models, cancel, progress)?;
    ensure!(!cancel.load(Ordering::Relaxed), "分析已取消");
    Ok(trace.events())
}
pub fn reject(p: &mut Project, id: u64) {
    if let Some(d) = p
        .event(id)
        .and_then(|e| e.detection.as_ref())
        .filter(|d| d.pending)
    {
        p.rejected.push(d.source.clone());
        p.remove(&[id]);
    }
}
/// Use action IDs so renaming a quick tag doesn't disconnect the analyser.
pub fn insert(p: &mut Project, spots: &[Spot]) -> Vec<u64> {
    if p.sport_id != "football" || p.info.dur <= 0 {
        return vec![];
    }
    let mut spots: Vec<_> = spots
        .iter()
        .filter(|s| {
            (0..p.info.dur).contains(&s.t)
                && (0.0..=1.).contains(&s.score)
                && matches!(s.kind.as_str(), "shot" | "goal")
        })
        .collect();
    spots.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut chosen = Vec::<&Spot>::new();
    for s in spots {
        let close = |kind: &str, t: Tick| kind == s.kind && t.abs_diff(s.t) <= (2 * SEC) as u64;
        if p.events.iter().any(|e| {
            close(&e.kind, e.t)
                || e.detection
                    .as_ref()
                    .is_some_and(|d| close(&d.source.kind, d.source.t))
        }) || p.rejected.iter().any(|other| close(&other.kind, other.t))
            || chosen.iter().any(|other| close(&other.kind, other.t))
        {
            continue;
        }
        chosen.push(s);
    }
    chosen.sort_by_key(|s| s.t);
    let mut ids = vec![];
    for spot in chosen {
        let Some(i) = p.actions.iter().position(|a| a.key == spot.kind) else {
            continue;
        };
        ids.push(p.mark(spot.t, i));
        let e = p.events.last_mut().unwrap();
        e.title = format!("待确认 · {}", e.action);
        e.detection = Some(Detection {
            source: spot.clone(),
            pending: true,
        });
    }
    ids
}

fn category(kind: &str) -> &'static str {
    match kind {
        "goal" => "进球",
        "shot" => "射门",
        "tackle" => "抢断",
        "pass" => "传球",
        "set" => "定位球",
        "defend" => "防守",
        "transition" => "攻防转换",
        "press" => "压迫",
        "freeze" => "定格",
        _ => "其他",
    }
}

/// Build a private directory, then make the complete set visible in one rename.
pub fn export_clips(
    path: &Path,
    info: &Info,
    events: &[Event],
    dir: &Path,
    cancel: &AtomicBool,
    progress: impl Fn(f32),
) -> Result<PathBuf> {
    ensure!(!events.is_empty(), "请先选择片段");
    ensure!(
        events
            .iter()
            .all(|e| 0 <= e.start && e.start <= e.t && e.t < e.end && e.end <= info.dur),
        "片段时间有误"
    );
    let check = || -> Result<()> {
        ensure!(!cancel.load(Ordering::Relaxed), "导出已取消");
        Ok(())
    };
    check()?;
    let tmp = tempfile::Builder::new()
        .prefix(".matchframe-cuts-")
        .tempdir_in(dir)?;
    let total = events.iter().map(|e| (e.end - e.start) as f64).sum::<f64>();
    let mut done = 0.;
    let mut rows =
        String::from("\u{feff}文件,分类,起点（秒）,关键时刻（秒）,终点（秒）,复核状态\n");
    for (index, e) in events.iter().enumerate() {
        check()?;
        let name = category(&e.kind);
        let folder = tmp.path().join(name);
        std::fs::create_dir_all(&folder)?;
        let sec = e.t / SEC;
        let file = format!(
            "{:03}-{}-{:02}时{:02}分{:02}秒.mp4",
            index + 1,
            name,
            sec / 3600,
            sec / 60 % 60,
            sec % 60
        );
        let len = (e.end - e.start) as f64;
        export_clip(
            path,
            &folder.join(&file),
            info,
            e.start,
            e.end,
            cancel,
            |f| progress(((done + len * f as f64) / total) as f32),
        )?;
        done += len;
        rows += &format!(
            "{name}/{file},{name},{:.3},{:.3},{:.3},{}\n",
            crate::media::seconds(e.start),
            crate::media::seconds(e.t),
            crate::media::seconds(e.end),
            if is_pending(e) {
                "待确认"
            } else if e.detection.is_some() {
                "已确认"
            } else {
                "手动"
            }
        );
    }
    std::fs::write(tmp.path().join("片段索引.csv"), rows)?;
    check()?;
    let mut out = dir.join("比赛切片");
    for n in 2.. {
        if !out.exists() {
            break;
        }
        out = dir.join(format!("比赛切片（{n}）"));
    }
    std::fs::rename(tmp.path(), &out)?;
    progress(1.);
    Ok(out)
}
