//! Gate locations and standings for the point-to-point sprint.
use crate::{track::Track, vehicle::Car};

pub fn finish_seg(track: &Track) -> usize {
    track.samples.len() - 60
}

pub fn gate(track: &Track, number: usize) -> usize {
    finish_seg(track) * number / 4
}

pub fn next(track: &Track, car: &Car) -> (usize, f32) {
    let n = (1..=4).find(|&n| gate(track, n) > car.seg).unwrap_or(4);
    (
        n,
        (track.metres[gate(track, n)] - progress(track, car)).max(0.),
    )
}

pub fn progress(t: &Track, c: &Car) -> f32 {
    let s = t.samples[c.seg];
    t.metres[c.seg] + (c.pos - s.pos).dot(s.dir)
}

pub fn position(t: &Track, cars: &[Car], finish: &[f32], me: usize) -> usize {
    let rank = |i: usize| {
        if finish[i] > 0. {
            (0, finish[i], usize::MAX - i)
        } else {
            (1, -progress(t, &cars[i]), usize::MAX - i)
        }
    };
    1 + (0..cars.len()).filter(|&i| rank(i) < rank(me)).count()
}

#[test]
fn ties_gates_and_finish() {
    let t = Track::new(&crate::config().track);
    let mut cars = crate::world::grid(&t, 6);
    assert_eq!(position(&t, &cars, &[0.; 6], 0), 6);
    cars[0] = Car::at(&t, gate(&t, 1), 0.);
    assert_eq!(next(&t, &cars[0]).0, 2);
    assert_eq!(position(&t, &cars, &[0.; 6], 0), 1);
    assert_eq!(position(&t, &cars, &[95., 94., 0., 0., 0., 0.], 0), 2);
}
