use crate::track::Track;
use glam::Vec3;

#[derive(serde::Deserialize, Clone)]
pub struct CarCfg {
    pub engine: f32,
    pub max_speed: f32,
    pub brake: f32,
    pub drag: f32,
    pub grip: f32,
    pub turn_rate: f32,
    pub turn_falloff: f32,
    pub steer_response: f32,
}

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct Input {
    pub throttle: f32,
    pub brake: f32,
    /// -1 left, 1 right
    pub steer: f32,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Car {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub steer: f32,
    pub seg: usize,
}

pub fn forward(yaw: f32) -> Vec3 {
    Vec3::new(yaw.sin(), 0.0, yaw.cos())
}

fn right(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.cos(), 0.0, yaw.sin())
}

impl Car {
    pub fn start(t: &Track) -> Self {
        Car::at(t, 3, 3.0)
    }

    pub fn at(t: &Track, seg: usize, lateral: f32) -> Self {
        let s = t.samples[seg];
        Car {
            pos: s.pos + s.right * lateral,
            vel: Vec3::ZERO,
            yaw: s.dir.x.atan2(s.dir.z),
            steer: 0.0,
            seg,
        }
    }

    pub fn speed(&self) -> f32 {
        self.vel.length()
    }

    /// (gear, rpm) for the HUD; cosmetic, no gearbox simulation.
    pub fn gear_rpm(&self, c: &CarCfg) -> (u8, f32) {
        let g = (self.speed() / c.max_speed * 6.0).clamp(0.0, 5.999);
        let low = if g < 1.0 { 0.0 } else { 0.35 };
        (
            g as u8 + 1,
            1200.0 + 6000.0 * (low + (1.0 - low) * g.fract()),
        )
    }

    pub fn step(&mut self, i: Input, c: &CarCfg, t: &Track, dt: f32) {
        self.steer += (i.steer - self.steer) * (c.steer_response * dt).min(1.0);
        let v = self.vel.dot(forward(self.yaw));
        let turn = c.turn_rate * (v / 8.0).clamp(-1.0, 1.0) / (1.0 + v.abs() / c.turn_falloff);
        self.yaw -= self.steer * turn * dt;

        let (f, r) = (forward(self.yaw), right(self.yaw));
        let mut vf = self.vel.dot(f);
        let vr = self.vel.dot(r) * (-c.grip * dt).exp();
        vf += i.throttle * c.engine * (1.0 - (vf / c.max_speed).max(0.0).powi(2)) * dt;
        if i.brake > 0.0 {
            // brake while rolling forward, reverse once stopped
            if vf > 0.5 {
                vf -= i.brake * c.brake * dt
            } else if vf > -10.0 {
                vf -= i.brake * c.engine * 0.5 * dt
            }
        }
        vf -= vf * c.drag * 0.1 * dt + vf.signum() * c.drag * dt * (vf.abs() > 0.05) as u8 as f32;
        self.vel = f * vf + r * vr;
        self.pos += self.vel * dt;

        self.seg = t.nearest(self.pos, self.seg);
        let s = t.samples[self.seg];
        // guardrails: push back inside and remove outward speed
        let lat = t.lateral(self.pos, self.seg);
        let limit = t.half_width - 1.0;
        if lat.abs() > limit {
            let n = s.right * lat.signum();
            self.pos -= n * (lat.abs() - limit);
            let out = self.vel.dot(n);
            if out > 0.0 {
                self.vel -= n * out * 1.2;
                self.vel *= 1.0 - (out * 0.01).min(0.2);
            }
        }
        // road ends
        let along = (self.pos - s.pos).dot(s.dir);
        if (self.seg == 0 && along < 0.0) || (self.seg == t.samples.len() - 1 && along > 0.0) {
            self.pos -= s.dir * along;
            self.vel = Vec3::ZERO;
        }
        self.pos.y = s.pos.y + (self.pos - s.pos).dot(s.dir) * s.dir.y;
    }
}
