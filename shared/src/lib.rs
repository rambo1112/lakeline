pub mod bots;
pub mod net;
pub mod race;
pub mod track;
pub mod traffic;
pub mod vehicle;
pub mod world;
pub use glam;

#[derive(serde::Deserialize, Clone)]
pub struct Config {
    pub car: vehicle::CarCfg,
    pub track: track::TrackCfg,
    pub bots: Vec<bots::Skill>,
    pub traffic: traffic::TrafficCfg,
}

pub fn config() -> Config {
    ron::from_str(include_str!("../../config/game.ron")).expect("bad config/game.ron")
}

#[cfg(test)]
mod tests {
    use super::{track::Track, traffic::Bumps, vehicle::*, world};

    const DT: f32 = 1.0 / 120.0;

    #[test]
    fn track_length() {
        let len = Track::new(&super::config().track).length();
        assert!((3000.0..5000.0).contains(&len), "{len}");
    }

    #[test]
    fn drive_brake_and_stay_inside_rails() {
        let c = super::config();
        let t = Track::new(&c.track);
        let mut car = Car::start(&t);
        let run = |car: &mut Car, i: Input, secs: f32| {
            for _ in 0..(secs / DT) as usize {
                car.step(i, &c.car, &t, DT);
                assert!(t.lateral(car.pos, car.seg).abs() < t.half_width + 1.5);
            }
        };
        run(
            &mut car,
            Input {
                throttle: 1.0,
                ..Default::default()
            },
            3.0,
        );
        let fast = car.speed();
        assert!(fast > 20.0);
        run(
            &mut car,
            Input {
                brake: 1.0,
                ..Default::default()
            },
            0.5,
        );
        assert!(car.speed() < fast);
        run(
            &mut car,
            Input {
                throttle: 1.0,
                steer: 1.0,
                ..Default::default()
            },
            10.0,
        );
    }

    #[test]
    fn bots_race_through_traffic() {
        let c = super::config();
        let t = Track::new(&c.track);
        let mut cars = world::grid(&t, 6);
        let (mut finish, mut bumps, mut time) = ([0.0; 6], Bumps::new(), -3.0);
        for _ in 0..60 * 120 {
            world::step(
                &mut cars,
                &mut finish,
                &mut bumps,
                &mut time,
                &[Some(Input::default())],
                2,
                &c,
                &t,
                DT,
                1,
            );
            assert!(cars
                .iter()
                .all(|car| t.lateral(car.pos, car.seg).abs() < t.half_width + 1.5));
        }
        assert!(cars.iter().any(|car| car.seg > 100));
    }

    #[test]
    fn full_sprints() {
        let mut c = super::config();
        let t = Track::new(&c.track);
        println!(
            "Race distance {:.0} m",
            t.metres[world::finish_seg(&t)] - t.metres[3]
        );
        for level in 0..3 {
            c.traffic.set_density(level as u8);
            let mut cars = world::grid(&t, 6);
            let (mut finish, mut bumps, mut time) = ([0.0; 6], Bumps::new(), -3.0);
            for _ in 0..250 * 120 {
                world::step(
                    &mut cars,
                    &mut finish,
                    &mut bumps,
                    &mut time,
                    &[],
                    level,
                    &c,
                    &t,
                    DT,
                    2,
                );
                if finish.iter().all(|&f| f > 0.) {
                    break;
                }
            }
            assert!(finish.iter().all(|&f| f > 0.));
        }
    }

    #[test]
    fn rammed_traffic_is_knocked() {
        let c = super::config();
        let t = Track::new(&c.track);
        let target = super::traffic::at(&t, &c.traffic, DT, &Bumps::new())[0];
        let mut cars = [Car {
            pos: target.pos - forward(target.yaw) * 3.0,
            vel: forward(target.yaw) * 50.0,
            ..target
        }];
        let (mut finish, mut bumps, mut time) = ([0.0], Bumps::new(), 0.0);
        world::step(
            &mut cars,
            &mut finish,
            &mut bumps,
            &mut time,
            &[Some(Input::default())],
            0,
            &c,
            &t,
            DT,
            1,
        );
        assert!(bumps[&0].vel.length() > 1.0);
    }

    #[test]
    fn overlapping_cars_separate() {
        let t = Track::new(&super::config().track);
        let mut cars = [Car::at(&t, 20, 0.0), Car::at(&t, 20, 0.5)];
        for _ in 0..20 {
            world::collide(&mut cars);
        }
        assert!(cars[0].pos.distance(cars[1].pos) > 1.9);
    }
}
