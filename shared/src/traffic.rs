//! Traffic follows a fixed path (a function of time) plus a knock-back that only hits create.
use crate::{track::Track, vehicle::Car};
use glam::Vec3;
use std::collections::BTreeMap;

#[derive(serde::Deserialize, Clone)]
pub struct TrafficCfg {
    #[serde(skip)]
    density: Option<u8>,
    pub heavy_gap: f32,
    pub gap: f32,
    pub speed: f32,
    pub oncoming_speed: f32,
}

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct Bump {
    pub offset: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub spin: f32,
}

/// Only vehicles that were hit have an entry, keyed by their index.
pub type Bumps = BTreeMap<usize, Bump>;

/// Slide, spin, then steer back to the lane.
pub fn settle(bumps: &mut Bumps, dt: f32) {
    for b in bumps.values_mut() {
        b.offset += b.vel * dt;
        b.yaw += b.spin * dt;
        b.vel *= (-2.0 * dt).exp();
        b.spin *= (-2.5 * dt).exp();
        if b.vel.length() < 3.0 {
            b.offset *= (-0.6 * dt).exp();
            b.yaw *= (-1.0 * dt).exp();
        }
    }
    bumps.retain(|_, b| b.offset.length() > 0.05 || b.vel.length() > 0.1 || b.yaw.abs() > 0.01);
}

/// Right lane drives with the race, left lane comes towards it.
pub fn at(t: &Track, c: &TrafficCfg, time: f32, bumps: &Bumps) -> Vec<Car> {
    let gap = match c.density {
        Some(0) => return Vec::new(),
        Some(2) => c.heavy_gap,
        _ => c.gap,
    };
    let len = t.length();
    let last = t.samples.len() - 1;
    let count = ((len - 150.0) / gap) as usize; // keep the grid clear at the start
    let mut out = Vec::new();
    for (lane, sign, speed) in [(3.0, 1.0, c.speed), (-3.0, -1.0, c.oncoming_speed)] {
        for i in 0..count {
            let jitter = (i * 37 % 17) as f32 / 17.0 * gap * 0.4;
            let d = (150.0 + i as f32 * gap + jitter + sign * speed * time).rem_euclid(len);
            let x = d / len * last as f32;
            let seg = (x as usize).min(last - 1);
            let (a, b) = (t.samples[seg], t.samples[seg + 1]);
            let dir = a.dir * sign;
            let bump = bumps.get(&out.len()).copied().unwrap_or_default();
            let mut pos = a.pos.lerp(b.pos, x - seg as f32) + a.right * lane + bump.offset;
            let lat = (pos - a.pos).dot(a.right);
            pos -= a.right * (lat - lat.clamp(1.0 - t.half_width, t.half_width - 1.0));
            out.push(Car {
                pos,
                vel: dir * speed + bump.vel,
                yaw: dir.x.atan2(dir.z) + bump.yaw,
                steer: 0.0,
                seg,
            });
        }
    }
    out
}

impl TrafficCfg {
    pub fn set_density(&mut self, density: u8) {
        self.density = Some(density);
    }
}
