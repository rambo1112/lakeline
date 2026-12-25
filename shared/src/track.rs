use glam::Vec3;

#[derive(serde::Deserialize, Clone)]
pub struct TrackCfg {
    pub half_width: f32,
    pub points: Vec<(f32, f32, f32)>,
}

#[derive(Clone, Copy)]
pub struct Sample {
    pub pos: Vec3,
    pub dir: Vec3,
    /// Unit vector to the driver's right, horizontal.
    pub right: Vec3,
}

pub struct Track {
    pub half_width: f32,
    pub samples: Vec<Sample>,
    pub metres: Vec<f32>,
}

impl Track {
    pub fn new(cfg: &TrackCfg) -> Self {
        let p: Vec<Vec3> = cfg
            .points
            .iter()
            .map(|&(x, y, z)| Vec3::new(x, y, z))
            .collect();
        let at = |i: isize| p[i.clamp(0, p.len() as isize - 1) as usize];
        let mut pts = Vec::new();
        for i in 0..p.len() as isize - 1 {
            let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            let n = (b.distance(c) / 4.0).ceil() as usize;
            for k in 0..n {
                // Catmull-Rom spline
                let t = k as f32 / n as f32;
                pts.push(
                    0.5 * (2.0 * b
                        + (c - a) * t
                        + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                        + (3.0 * b - a - 3.0 * c + d) * t * t * t),
                );
            }
        }
        pts.push(at(p.len() as isize - 1));
        let samples = (0..pts.len())
            .map(|i| {
                let dir = (pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)]).normalize();
                let right = Vec3::new(-dir.z, 0.0, dir.x).normalize();
                Sample {
                    pos: pts[i],
                    dir,
                    right,
                }
            })
            .collect();
        let mut metres = vec![0.];
        for pair in pts.windows(2) {
            metres.push(metres.last().unwrap() + pair[0].distance(pair[1]));
        }
        Track {
            half_width: cfg.half_width,
            samples,
            metres,
        }
    }

    pub fn length(&self) -> f32 {
        *self.metres.last().unwrap()
    }

    /// Closest sample near `hint`; searching a window keeps this cheap for many cars.
    pub fn nearest(&self, pos: Vec3, hint: usize) -> usize {
        let range = hint.saturating_sub(10)..(hint + 10).min(self.samples.len());
        let d = |i: &usize| {
            let v = self.samples[*i].pos - pos;
            v.x * v.x + v.z * v.z
        };
        range.min_by(|a, b| d(a).total_cmp(&d(b))).unwrap_or(hint)
    }

    pub fn lateral(&self, pos: Vec3, seg: usize) -> f32 {
        let s = self.samples[seg];
        (pos - s.pos).dot(s.right)
    }
}
