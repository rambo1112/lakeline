use crate::{track::Track, vehicle::*};

#[derive(serde::Deserialize, Clone)]
pub struct Skill {
    /// Fraction of max speed.
    pub speed: f32,
    /// How much it eases off in bends.
    pub lift: f32,
    /// How late it brakes.
    pub decel: f32,
    /// Chance per stretch of road of not giving way.
    pub aggression: f32,
}

pub fn lane(i: usize) -> f32 {
    if i % 2 == 0 {
        3.0
    } else {
        -3.0
    }
}

/// Repeatable pseudo-random number in 0..1.
fn noise(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(2654435761) ^ b.wrapping_mul(2246822519);
    h = (h ^ (h >> 15)).wrapping_mul(3266489917);
    ((h ^ (h >> 13)) % 1000) as f32 / 1000.0
}

pub fn drive(
    me: usize,
    cars: &[Car],
    traffic: &[Car],
    k: &Skill,
    c: &CarCfg,
    t: &Track,
    seed: u32,
) -> Input {
    let car = &cars[me];
    let (v, here) = (car.speed(), t.samples[car.seg]);
    let last = t.samples.len() - 1;
    let id = seed.wrapping_mul(31).wrapping_add(me as u32);
    let stretch = (car.seg / 30) as u32 + 1; // mood changes every ~120 m
    let pushy = noise(id, stretch.wrapping_add(1000)) < k.aggression;

    // own pace: a fixed personality plus small swings along the road
    let top =
        c.max_speed * k.speed * (0.93 + 0.1 * noise(id, 0)) * (0.93 + 0.1 * noise(id, stretch));
    let mut allowed = top;
    for n in 0..30 {
        let a = t.samples[(car.seg + n).min(last)].dir;
        let b = t.samples[(car.seg + n + 2).min(last)].dir;
        let corner = top * (1.0 - a.angle_between(b) / 8.0 * k.lift).max(0.5);
        allowed = allowed.min((corner * corner + 2.0 * k.decel * n as f32 * 4.0).sqrt());
    }

    let my_lat = t.lateral(car.pos, car.seg);
    let others = || {
        cars.iter()
            .enumerate()
            .filter(move |&(i, _)| i != me)
            .map(|(_, o)| o)
            .chain(traffic)
    };
    // (gap ahead, closing speed, lateral position)
    let near = |o: &Car| {
        let gap = (o.pos - car.pos).dot(here.dir);
        let closing = v - o.vel.dot(here.dir);
        (gap, closing, t.lateral(o.pos, o.seg))
    };
    let free = |lane: f32| {
        others().all(|o| {
            let (gap, closing, lat) = near(o);
            (lat - lane).abs() > 2.4 || gap < -6.0 || gap > 10.0 + closing.max(0.0) * 2.0
        })
    };
    let home = lane(me) + (noise(id, stretch.wrapping_add(2000)) - 0.5) * 1.6;
    // Never wait in the oncoming lane for a perfect opening. A braking
    // car still needs some forward motion to steer out of the way.
    let oncoming = traffic.iter().any(|o| {
        let (gap, _, lat) = near(o);
        o.vel.dot(here.dir) < 0. && lat < 0. && gap > -5. && gap < 25. + v * 1.7
    });
    let escaping = oncoming && my_lat < -0.6;
    let target = if escaping {
        0.2
    } else if pushy && (!oncoming || home > 0.) {
        home
    } else {
        [home, 0.0, -lane(me)]
            .into_iter()
            .find(|&l| (!oncoming || l >= 0.) && free(l))
            .unwrap_or(my_lat)
    };

    // brake for whatever is directly ahead; pushy bots leave it very late
    let margin = if pushy { 0.1 } else { 0.7 };
    let too_close = !(escaping && v < 8.)
        && others().any(|o| {
            let (gap, closing, lat) = near(o);
            gap > 0.0 && (lat - my_lat).abs() < 2.2 && closing > 0.0 && gap - 4.5 < closing * margin
        });

    let aim = t.samples[(car.seg + 3 + (v * 0.15) as usize).min(last)];
    let to = aim.pos + aim.right * target - car.pos;
    let error = to.x.atan2(to.z) - car.yaw;
    let error = error.sin().atan2(error.cos()); // wrap to -pi..pi
    Input {
        throttle: if v < allowed && !too_close { 1.0 } else { 0.0 },
        brake: if v > 3.0 && (v > allowed + 2.0 || too_close) {
            1.0
        } else {
            0.0
        },
        steer: (-error * 2.5).clamp(-1.0, 1.0),
    }
}
