//! One simulation tick for all cars; the server runs this same code.
use crate::{
    bots,
    track::Track,
    traffic::{self, Bumps},
    vehicle::*,
    Config,
};
use glam::Vec3;

/// Two-wide grid. Car 0 is the player, at the back.
pub fn grid(t: &Track, n: usize) -> Vec<Car> {
    (0..n)
        .map(|i| Car::at(t, 3 + 3 * (i / 2), bots::lane(i)))
        .collect()
}

pub use crate::race::finish_seg;

/// What a car does after the flag: brake to a stop.
pub fn stop(car: &Car) -> Input {
    Input {
        throttle: if car.vel.dot(forward(car.yaw)) < -0.5 {
            0.8
        } else {
            0.
        },
        brake: if car.vel.dot(forward(car.yaw)) > 1.0 {
            0.6
        } else {
            0.0
        },
        ..Default::default()
    }
}

/// `time` below zero is the countdown. `finish[i]` stays 0 until car i crosses the line.
#[allow(clippy::too_many_arguments)]
pub fn step(
    cars: &mut [Car],
    finish: &mut [f32],
    bumps: &mut Bumps,
    time: &mut f32,
    humans: &[Option<Input>],
    level: usize,
    cfg: &Config,
    t: &Track,
    dt: f32,
    seed: u32,
) {
    *time += dt;
    if *time < 0.0 {
        return;
    }
    let others = traffic::at(t, &cfg.traffic, *time, bumps);
    let inputs: Vec<Input> = (0..cars.len())
        .map(|i| {
            if finish[i] > 0.0 {
                return stop(&cars[i]);
            }
            humans.get(i).copied().flatten().unwrap_or_else(|| {
                bots::drive(i, cars, &others, &cfg.bots[level], &cfg.car, t, seed)
            })
        })
        .collect();
    for (i, (car, input)) in cars.iter_mut().zip(inputs).enumerate() {
        car.step(input, &cfg.car, t, dt);
        if finish[i] == 0.0 && crate::race::progress(t, car) >= t.metres[finish_seg(t)] {
            finish[i] = *time;
        }
    }
    collide(cars);

    // racer hits traffic: both get pushed
    for car in cars.iter_mut() {
        for (k, other) in others.iter().enumerate() {
            let Some((n, depth)) = contact(car, other) else {
                continue;
            };
            let b = bumps.entry(k).or_default();
            car.pos -= n * depth * 0.5;
            b.offset += n * depth * 0.5;
            let closing = (other.vel - car.vel).dot(n);
            if closing < 0.0 {
                car.vel += n * closing * 0.55;
                b.vel -= n * closing * 0.75;
                let side = Vec3::new(-other.yaw.cos(), 0.0, other.yaw.sin());
                b.spin += closing * 0.04 * n.dot(side).signum();
            }
        }
    }
    // a knocked vehicle can knock the next one
    let hit: Vec<usize> = bumps.keys().copied().collect();
    for k in hit {
        for j in 0..others.len() {
            let (true, Some(a)) = (j != k, others.get(k)) else {
                continue;
            };
            let Some((n, depth)) = contact(a, &others[j]) else {
                continue;
            };
            let push = (others[j].vel - a.vel).dot(n).min(0.0) * 0.5;
            let first = bumps.entry(k).or_default();
            first.offset -= n * depth * 0.5;
            first.vel += n * push;
            let second = bumps.entry(j).or_default();
            second.offset += n * depth * 0.5;
            second.vel -= n * push;
        }
    }
    traffic::settle(bumps, dt);
}

/// Each vehicle is two circles (front and rear). Returns the push direction from a to b and the overlap.
fn contact(a: &Car, b: &Car) -> Option<(Vec3, f32)> {
    if a.pos.distance_squared(b.pos) > 36.0 {
        return None;
    }
    let mut best: Option<(Vec3, f32)> = None;
    for (ka, kb) in [(-1.1, -1.1), (-1.1, 1.1), (1.1, -1.1), (1.1, 1.1)] {
        let mut d = (b.pos + forward(b.yaw) * kb) - (a.pos + forward(a.yaw) * ka);
        d.y = 0.0;
        let dist = d.length();
        if dist > 0.001 && dist < 2.1 && best.map_or(true, |(_, depth)| 2.1 - dist > depth) {
            best = Some((d / dist, 2.1 - dist));
        }
    }
    best
}

pub fn collide(cars: &mut [Car]) {
    for a in 0..cars.len() {
        for b in a + 1..cars.len() {
            let (left, right) = cars.split_at_mut(b);
            let (x, y) = (&mut left[a], &mut right[0]);
            if let Some((n, depth)) = contact(x, y) {
                x.pos -= n * depth * 0.5;
                y.pos += n * depth * 0.5;
                let closing = (y.vel - x.vel).dot(n);
                if closing < 0.0 {
                    x.vel += n * closing * 0.65;
                    y.vel -= n * closing * 0.65;
                }
            }
        }
    }
}
