use anyhow::{ensure, Result};
pub type P = [f32; 2];
pub fn dist(a: P, b: P) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
pub fn mix(a: P, b: P, t: f32) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
pub fn bound(a: P) -> P {
    [a[0].clamp(0., 1.), a[1].clamp(0., 1.)]
}
#[derive(Debug, Clone, Copy)]
pub struct Homography([f64; 8]);
impl Homography {
    pub fn fit(pairs: &[(P, P)]) -> Result<Self> {
        ensure!(pairs.len() >= 4, "请标出四对地面交点");
        let mut t = [[0f64; 9]; 8];
        for (i, &([x, y], [u, v])) in pairs[..4].iter().enumerate() {
            let (x, y, u, v) = (x as f64, y as f64, u as f64, v as f64);
            t[2 * i] = [x, y, 1., 0., 0., 0., -u * x, -u * y, u];
            t[2 * i + 1] = [0., 0., 0., x, y, 1., -v * x, -v * y, v];
        }
        for i in 0..8 {
            let j = (i..8)
                .max_by(|a, b| t[*a][i].abs().total_cmp(&t[*b][i].abs()))
                .unwrap();
            t.swap(i, j);
            let pivot = t[i][i];
            ensure!(pivot.abs() > 1e-7, "点位重复或共线，请重新选点");
            for value in &mut t[i][i..] {
                *value /= pivot
            }
            let row = t[i];
            for (j, target) in t.iter_mut().enumerate() {
                if i == j {
                    continue;
                }
                let mult = target[i];
                for (value, base) in target[i..].iter_mut().zip(&row[i..]) {
                    *value -= base * mult
                }
            }
        }
        let h = Self(t.map(|r| r[8]));
        let den = h.den(pairs[0].0);
        for &(a, b) in &pairs[..4] {
            ensure!(
                den * h.den(a) > 1e-6 && h.map(a).is_some_and(|p| dist(p, b) < 0.001),
                "点位对应不一致，检查顺序"
            )
        }
        let m = h.0;
        let det = m[0] * (m[4] - m[5] * m[7]) - m[1] * (m[3] - m[5] * m[6])
            + m[2] * (m[3] * m[7] - m[4] * m[6]);
        ensure!(det.abs() > 1e-7, "投影退化，请使用分散的交点");
        Ok(h)
    }
    fn den(&self, [x, y]: P) -> f64 {
        self.0[6] * x as f64 + self.0[7] * y as f64 + 1.
    }
    pub fn map(&self, p: P) -> Option<P> {
        let d = self.den(p);
        if d.abs() < 1e-6 {
            return None;
        }
        let v = |i: usize| {
            ((self.0[i] * p[0] as f64 + self.0[i + 1] * p[1] as f64 + self.0[i + 2]) / d) as f32
        };
        Some([v(0), v(3)])
    }
    pub fn on_field(&self, p: P) -> Option<P> {
        self.map(p)
            .filter(|q| q.iter().all(|v| (0.0..=1.0).contains(v)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pitch() {
        let a = [
            ([0.1, 0.2], [0., 0.]),
            ([0.8, 0.2], [1., 0.]),
            ([0., 0.9], [0., 1.]),
            ([1., 0.9], [1., 1.]),
        ];
        let h = Homography::fit(&a).unwrap();
        assert!(dist(h.map([0.45, 0.2]).unwrap(), [0.5, 0.]) < 0.001);
        assert!(Homography::fit(&[a[0]; 4]).is_err());
        let mut b = a;
        b[3].1 = [0.5, 0.];
        assert!(Homography::fit(&b).is_err());
    }
}
