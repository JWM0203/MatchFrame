//! Project-local circle selections. No extra IDs or UI state are stored in a case.
use crate::{
    domain::{Page, Project, Shape, Tool},
    geo::P,
    media::Tick,
    vision::Candidate,
};
use anyhow::{ensure, Context, Result};

pub const MAX_PLAYERS: usize = 8;

#[derive(Default, Clone)]
pub struct CircleSelection(Vec<usize>);

impl CircleSelection {
    pub fn indices(&self) -> &[usize] {
        &self.0
    }
    pub fn clear(&mut self) {
        self.0.clear()
    }
    pub fn toggle(&mut self, index: usize) -> Result<()> {
        if let Some(i) = self.0.iter().position(|&j| j == index) {
            self.0.remove(i);
        } else {
            ensure!(self.0.len() < MAX_PLAYERS, "一组最多 8 人，请先完成这组");
            self.0.push(index);
        }
        Ok(())
    }
    pub fn removed(&mut self, index: usize) {
        self.0.retain(|&i| i != index);
        for i in &mut self.0 {
            if *i > index {
                *i -= 1;
            }
        }
    }
}

pub fn center(s: &Shape) -> P {
    [(s.a[0] + s.b[0]) * 0.5, (s.a[1] + s.b[1]) * 0.5]
}

// Snapshot both index and geometry. A slow worker must never replace a newer drawing.
pub struct CircleGroup(Vec<(usize, Shape)>);

impl CircleGroup {
    pub fn capture(page: &Page, ids: &[usize]) -> Result<Self> {
        ensure!((1..=MAX_PLAYERS).contains(&ids.len()), "请选择 1 到 8 个圈");
        let mut rings = Vec::with_capacity(ids.len());
        for (k, &i) in ids.iter().enumerate() {
            let s = page.ink.get(i).context("圈选已变化")?;
            ensure!(
                s.tool == Tool::Ring && !ids[..k].contains(&i),
                "请重新选择圈"
            );
            rings.push((i, s.clone()));
        }
        Ok(Self(rings))
    }
    pub fn unchanged(&self, page: &Page) -> bool {
        self.0.iter().all(|(i, s)| page.ink.get(*i) == Some(s))
    }
    pub fn players(&self, detections: &[Candidate]) -> Result<Vec<Candidate>> {
        let mut used = Vec::with_capacity(self.0.len());
        for (n, (_, s)) in self.0.iter().enumerate() {
            let [x, y] = center(s);
            // A tap can land on the jersey or on the boots. A large decorative
            // ring should never allow a match halfway across the pitch.
            let rx = ((s.b[0] - s.a[0]).abs() * 0.5).clamp(0.008, 0.032);
            let ry = ((s.b[1] - s.a[1]).abs() * 0.5).clamp(0.009, 0.029);
            let mut ranked: Vec<_> = detections
                .iter()
                .enumerate()
                .filter_map(|(i, b)| {
                    let dx = (x - b.x).abs();
                    let dy = ((y - b.y).abs() - b.h * 0.5).max(0.);
                    let d = (dx / rx.max(b.w * 0.52)).hypot(dy / ry);
                    (d <= 1.0).then_some((i, d + 0.1 * (y - b.y).abs() / b.h.max(0.015)))
                })
                .collect();
            ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
            let k = n + 1;
            let &(i, best) = ranked
                .first()
                .with_context(|| format!("第 {k} 圈没找到球员，请把圈移到球员身上"))?;
            ensure!(
                ranked.get(1).is_none_or(|&(_, score)| score - best >= 0.12),
                "第 {k} 圈有两名球员，请把圈移近要跟随的人"
            );
            ensure!(
                !used.contains(&i),
                "第 {k} 圈与另一圈选中了同一人，请调整后重试"
            );
            used.push(i);
        }
        Ok(used.into_iter().map(|i| detections[i]).collect())
    }
    pub fn still(&self, line: bool) -> Result<Vec<Shape>> {
        let pts: Vec<_> = self.0.iter().map(|(_, s)| center(s)).collect();
        ensure!(
            if line { pts.len() >= 2 } else { pts.len() == 3 },
            "请选择对应人数"
        );
        let color = self.0[0].1.color;
        if line {
            Ok(pts
                .windows(2)
                .map(|p| Shape::new(Tool::Line, p[0], p[1], color))
                .collect())
        } else {
            let mut poly = Shape::new(Tool::Poly, pts[0], pts[1], color);
            poly.points = pts;
            Ok(vec![poly])
        }
    }
    pub fn commit(
        &self,
        p: &mut Project,
        t: Tick,
        frames: Vec<(Tick, Vec<P>)>,
        line: bool,
    ) -> Result<()> {
        ensure!(
            p.pages.get(&t).is_some_and(|page| self.unchanged(page)),
            "圈选已变化，原图已保留"
        );
        ensure!(
            frames
                .first()
                .is_some_and(|(start, pts)| *start == t && pts.len() == self.0.len()),
            "请重新跟随"
        );
        p.add_layer(frames, line)?;
        let page = p.pages.get_mut(&t).unwrap();
        let mut ids: Vec<_> = self.0.iter().map(|(i, _)| *i).collect();
        ids.sort_unstable();
        for i in ids.into_iter().rev() {
            page.ink.remove(i);
        }
        Ok(())
    }
}
