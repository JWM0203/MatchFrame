//! Optional visual evidence from stable, paired score digits. No teams,
//! broadcast-specific templates, score, match times or screen positions.
use crate::media::{Tick, SEC};
use ab_glyph::{Font, FontArc};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Digit {
    pub x: u16,
    pub y: u16,
    pub h: u16,
    pub value: u8,
    pub loss: u8,
}
struct Glyph {
    bits: u128,
    aspect: f32,
    value: u8,
}
// Common stadium graphics use rectangular strokes. Generate these from
// segment topology at several stroke weights instead of a specific font.
fn segment_glyphs() -> Vec<Glyph> {
    let mut glyphs = vec![];
    let patterns = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    for (value, segments) in patterns.into_iter().enumerate() {
        if value == 1 {
            continue;
        } // A vertical stroke alone is ambiguous.
        for (w, h) in [(2, 2), (3, 2), (2, 1), (3, 3)] {
            let bits = raster(9, 14, |x, y| {
                let top = y < h;
                let mid = (6..8).contains(&y);
                let bottom = y >= 14 - h;
                let left = x < w;
                let right = x >= 9 - w;
                (top && segments & 1 != 0)
                    || (y < 7 && right && segments & 2 != 0)
                    || (y >= 7 && right && segments & 4 != 0)
                    || (bottom && segments & 8 != 0)
                    || (y >= 7 && left && segments & 16 != 0)
                    || (y < 7 && left && segments & 32 != 0)
                    || (mid && segments & 64 != 0)
            });
            glyphs.push(Glyph {
                bits,
                aspect: 0.59,
                value: value as u8,
            });
        }
    }
    glyphs
}
fn raster(w: usize, h: usize, at: impl Fn(usize, usize) -> bool) -> u128 {
    let mut bits = 0;
    for y in 0..14 {
        for x in 0..9 {
            bits = (bits << 1) | at((2 * x + 1) * w / 18, (2 * y + 1) * h / 28) as u128;
        }
    }
    bits
}
pub(super) struct Reader {
    glyphs: Vec<Glyph>,
    data: Vec<u8>,
    queue: Vec<usize>,
}
impl Reader {
    pub fn new() -> Self {
        #[cfg(target_os = "macos")]
        let base = std::path::PathBuf::from("/System/Library/Fonts/Supplemental");
        #[cfg(windows)]
        let base =
            std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
                .join("Fonts");
        let mut glyphs = segment_glyphs();
        for f in [
            "Arial Bold.ttf",
            "Verdana Bold.ttf",
            "Tahoma Bold.ttf",
            "Arial.ttf",
            "arialbd.ttf",
            "segoeuib.ttf",
            "tahomabd.ttf",
            "verdanab.ttf",
            "arial.ttf",
            "impact.ttf",
            "calibrib.ttf",
            "consolab.ttf",
            "bahnschrift.ttf",
        ] {
            let Some(font) = std::fs::read(base.join(f))
                .ok()
                .and_then(|b| FontArc::try_from_vec(b).ok())
            else {
                continue;
            };
            for value in 0..10 {
                let Some(g) =
                    font.outline_glyph(font.glyph_id((b'0' + value) as char).with_scale(32.))
                else {
                    continue;
                };
                let bounds = g.px_bounds();
                let (w, h) = (bounds.width() as usize, bounds.height() as usize);
                let mut raw = vec![0.; w * h];
                g.draw(|x, y, a| raw[y as usize * w + x as usize] = a);
                for limit in [0.3, 0.65] {
                    let mut xy = raw
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| **a > limit)
                        .map(|(i, _)| (i % w, i / w));
                    let Some((x, y)) = xy.next() else { continue };
                    let (l, t, r, b) = xy.fold((x, y, x, y), |(l, t, r, b), (x, y)| {
                        (l.min(x), t.min(y), r.max(x), b.max(y))
                    });
                    let bits = raster(r - l + 1, b - t + 1, |x, y| {
                        raw[(t + y) * w + l + x] > limit
                    });
                    glyphs.push(Glyph {
                        bits,
                        aspect: (r - l + 1) as f32 / (b - t + 1) as f32,
                        value,
                    });
                }
            }
        }
        Self {
            glyphs,
            data: vec![],
            queue: vec![],
        }
    }
    pub fn read(&mut self, buf: &[u8], pitch: usize, width: usize, height: usize) -> Vec<Digit> {
        let mut digits = vec![];
        if height < 180 || width < 320 || self.glyphs.is_empty() {
            return digits;
        }
        let step = (height / 900).max(1);
        let w = width / step;
        let h = height / step;
        let band = h / 5;
        let min_h = (h / 86).max(8);
        self.data.resize(w * band, 0);
        for (top, dark) in [(0, false), (0, true), (h - band, false), (h - band, true)] {
            let data = &mut self.data;
            for y in 0..band {
                let from = &buf[(y + top) * step * pitch..][..width];
                for (d, &v) in data[y * w..(y + 1) * w]
                    .iter_mut()
                    .zip(from.iter().step_by(step))
                {
                    *d = u8::from(if dark { v < 77 } else { v >= 180 });
                }
            }
            data[..w].fill(0);
            data[w * (band - 1)..].fill(0);
            for row in data.chunks_exact_mut(w) {
                row[0] = 0;
                row[w - 1] = 0;
            }
            for i in w..(band - 1) * w {
                if data[i] != 1 {
                    continue;
                }
                let q = &mut self.queue;
                q.clear();
                q.push(i);
                data[i] = 2;
                let (mut l, mut t, mut r, mut b) = (i % w, i / w, i % w, i / w);
                let mut id = 0;
                while id < q.len() {
                    let k = q[id];
                    id += 1;
                    let x = k % w;
                    let y = k / w;
                    l = l.min(x);
                    t = t.min(y);
                    r = r.max(x);
                    b = b.max(y);
                    for j in [
                        k - 1,
                        k + 1,
                        k - w,
                        k + w,
                        k - w - 1,
                        k - w + 1,
                        k + w - 1,
                        k + w + 1,
                    ] {
                        if data[j] == 1 {
                            data[j] = 2;
                            q.push(j);
                        }
                    }
                }
                let dh = b - t + 1;
                let dw = r - l + 1;
                if dh < min_h || dh > h / 12 || dw * 6 < dh || dw > dh || q.len() * 5 < dw * dh {
                    continue;
                }
                let pad = (dh / 6).max(2);
                if l < pad || r + pad >= w || t < pad || b + pad >= band {
                    continue;
                }
                let mut other = 0;
                for y in t..=b {
                    for j in [l - pad, r + pad] {
                        other += usize::from(data[y * w + j] != 0);
                    }
                }
                if other > dh / 2 {
                    continue;
                }
                let bits = raster(dw, dh, |x, y| data[(t + y) * w + l + x] == 2);
                let aspect = dw as f32 / dh as f32;
                if let Some((loss, value)) = self
                    .glyphs
                    .iter()
                    .map(|g| {
                        let loss = (bits ^ g.bits).count_ones() as u8
                            + ((g.aspect - aspect).abs() * 46.) as u8;
                        (loss, g.value)
                    })
                    .min()
                {
                    if loss <= 32 {
                        digits.push(Digit {
                            x: ((l + r) / 2) as u16,
                            y: (top + (t + b) / 2) as u16,
                            h: dh as u16,
                            value,
                            loss,
                        });
                    }
                }
            }
        }
        digits.sort_by_key(|d| d.loss);
        digits.truncate(64);
        digits
    }
}

struct Slot {
    x: u16,
    y: u16,
    h: u16,
    observations: Vec<(Tick, u8)>,
}
struct Score {
    x: u16,
    y: u16,
    h: u16,
    coverage: usize,
    updates: Vec<Tick>,
    first: Tick,
    last: Tick,
}
fn summarize(slot: Slot, dur: Tick) -> Option<Score> {
    let items = slot.observations;
    if items.len() < 20 || (items.len() as Tick) * SEC < dur / 6 {
        return None;
    }
    let mut runs = Vec::<(Tick, Tick, u8, usize)>::new();
    for i in 0..items.len().saturating_sub(4) {
        let (t, v) = items[i];
        if items[i + 4].0 - t > 10 * SEC
            || items[i..i + 5].iter().filter(|(_, x)| *x == v).count() < 4
        {
            continue;
        }
        if let Some(last) = runs.last_mut() {
            if last.2 == v {
                last.1 = t;
                last.3 += 1;
                continue;
            }
        }
        runs.push((t, t, v, 1));
    }
    runs.retain(|r| r.3 >= 5);
    // A live graphics operator can overshoot, undo, and re-enter a number.
    // Coalesce those temporary readings before evaluating monotonicity.
    let mut stable: Vec<(Tick, Tick, u8, usize)> = vec![];
    for r in runs {
        if stable.len() >= 2 {
            let a = stable[stable.len() - 2];
            let b = stable[stable.len() - 1];
            if r.0 - b.0 < 45 * SEC && (a.2 == r.2 || (b.2 > a.2 + 1 && r.2 == a.2 + 1)) {
                stable.pop();
            }
        }
        if let Some(last) = stable.last_mut().filter(|s| s.2 == r.2) {
            last.1 = r.1;
            last.3 += r.3;
        } else {
            stable.push(r);
        }
    }
    let runs = stable;
    let first = runs.first()?.0;
    let last = runs.last()?.1;
    let coverage = runs.iter().map(|r| r.3).sum::<usize>();
    if coverage * 3 < items.len() * 2 || runs.len() > 18 {
        return None;
    }
    let mut updates = vec![];
    for pair in runs.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.2 == b.2 {
            continue;
        }
        if b.2 < a.2 {
            return None;
        }
        if b.2 == a.2 + 1 && b.0 - a.1 <= 26 * SEC {
            let changed = items
                .iter()
                .find(|(t, v)| *t > a.1 && *t <= b.0 && *v == b.2)
                .map_or(b.0, |o| o.0);
            updates.push(changed);
        }
    }
    Some(Score {
        x: slot.x,
        y: slot.y,
        h: slot.h,
        coverage,
        updates,
        first,
        last,
    })
}

/// Only trust isolated, persistent digits that evolve monotonically. Require
/// a second baseline-aligned score, and never invent goals during a clock gap.
pub(super) fn changes(frames: &[(Tick, Vec<Digit>)], dur: Tick) -> Vec<Tick> {
    let mut slots = vec![];
    let mut grid = std::collections::BTreeMap::<(u16, u16), Vec<usize>>::new();
    for (t, digits) in frames {
        for d in digits {
            let (gx, gy) = (d.x / 12, d.y / 12);
            let mut index = None;
            'search: for x in gx.saturating_sub(1)..=gx + 1 {
                for y in gy.saturating_sub(1)..=gy + 1 {
                    for &i in grid.get(&(x, y)).into_iter().flatten() {
                        let s: &Slot = &slots[i];
                        if s.x.abs_diff(d.x) <= (s.h / 4).max(2)
                            && s.y.abs_diff(d.y) <= (s.h / 6).max(2)
                            && s.h.abs_diff(d.h) <= (s.h / 5).max(2)
                        {
                            index = Some(i);
                            break 'search;
                        }
                    }
                }
            }
            let i = index.unwrap_or_else(|| {
                let i = slots.len();
                grid.entry((gx, gy)).or_default().push(i);
                slots.push(Slot {
                    x: d.x,
                    y: d.y,
                    h: d.h,
                    observations: vec![],
                });
                i
            });
            let list = &mut slots[i].observations;
            if list.last().is_none_or(|(time, _)| time != t) {
                list.push((*t, d.value));
            }
        }
    }
    let scores: Vec<_> = slots
        .into_iter()
        .filter_map(|s| summarize(s, dur))
        .collect();
    let mut top = 0;
    let mut best = vec![];
    for (i, a) in scores.iter().enumerate() {
        for b in &scores[..i] {
            let dx = a.x.abs_diff(b.x);
            let dy = a.y.abs_diff(b.y);
            let h = a.h.max(b.h);
            if h.abs_diff(a.h.min(b.h)) > h / 5
                || a.last.min(b.last) - a.first.max(b.first) < dur / 7
                || !((dy <= h / 4 && dx > h && dx < 24 * h) || (dx < h / 2 && dy > h && dy < 4 * h))
            {
                continue;
            }
            let mut updates = a.updates.clone();
            updates.extend_from_slice(&b.updates);
            updates.sort();
            if updates.windows(2).any(|w| w[1] - w[0] < 14 * SEC) {
                continue;
            }
            let weight = updates.len() * a.coverage.min(b.coverage);
            if weight > top {
                best = updates;
                top = weight;
            }
        }
    }
    best
}
#[cfg(test)]
mod tests {
    use super::*;
    fn digit(x: u16, value: u8) -> Digit {
        Digit {
            x,
            y: 35,
            h: 20,
            value,
            loss: 0,
        }
    }
    #[test]
    fn squared_score_digits_keep_two_five_and_six_distinct() {
        let mut reader = Reader::new();
        for (digit, grid) in [
            (2, ["1111", "0001", "0001", "1111", "1000", "1000", "1111"]),
            (5, ["1111", "1000", "1000", "1111", "0001", "0001", "1111"]),
            (6, ["1111", "1000", "1000", "1111", "1001", "1001", "1111"]),
        ] {
            let mut y = vec![142; 640 * 360];
            for (row, line) in grid.iter().enumerate() {
                for (col, v) in line.bytes().enumerate() {
                    if v == b'1' {
                        for j in 0..3 {
                            let i = (22 + row * 3 + j) * 640 + 110 + col * 3;
                            y[i..i + 3].fill(21);
                        }
                    }
                }
            }
            assert_eq!(
                reader.read(&y, 640, 640, 360).first().map(|d| d.value),
                Some(digit)
            );
        }
    }
    #[test]
    fn ignore_clocks_and_one_frame_false_readings() {
        let frames: Vec<_> = (0..105)
            .map(|i| {
                (
                    i * SEC,
                    vec![
                        digit(45, if i == 9 { 6 } else { (i >= 36) as u8 }),
                        digit(170, (i >= 83) as u8),
                        digit(240, (i % 10) as u8),
                    ],
                )
            })
            .collect();
        assert_eq!(changes(&frames, 105 * SEC), vec![36 * SEC, 83 * SEC]);
    }
    #[test]
    fn never_backfill_goals_during_a_missing_scoreboard() {
        let frames: Vec<_> = (0..135)
            .filter(|&i| !(40..85).contains(&i))
            .map(|i| (i * SEC, vec![digit(45, (i >= 85) as u8), digit(170, 0)]))
            .collect();
        assert!(changes(&frames, 135 * SEC).is_empty());
    }
    #[test]
    fn corrected_score_is_not_a_second_goal() {
        let frames: Vec<_> = (0..155)
            .map(|i| {
                let right = match i {
                    0..=34 => 2,
                    35 => 3,
                    36..=48 => 5,
                    90..=110 => 4,
                    _ => 3,
                };
                (i * SEC, vec![digit(45, 0), digit(170, right)])
            })
            .collect();
        assert_eq!(changes(&frames, 155 * SEC), vec![35 * SEC]);
    }
}
