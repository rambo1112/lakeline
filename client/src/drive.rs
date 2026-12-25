use crate::{net::Net, ui::Menu};
use bevy::prelude::*;
use shared::{
    track::Track,
    traffic::{self, Bumps},
    vehicle::*,
    world, Config,
};

#[derive(Resource)]
pub struct Sim {
    pub lobby: bool,
    pub racing: bool,
    pub density: u8,
    pub cfg: Config,
    pub track: Track,
    pub cars: Vec<Car>,
    pub prev: Vec<Car>,
    pub level: usize,
    pub bumps: Bumps,
    pub finish: Vec<f32>,
    pub time: f32,
    pub seed: u32,
    /// Index of our own car.
    pub me: usize,
    pub names: Vec<String>,
    pub designs: Vec<[u8; 4]>,
    /// Visual-only smoothing of server corrections.
    pub offset: Vec3,
}

#[derive(Component)]
pub struct TrafficId(pub usize);

#[derive(Component)]
pub struct CarId(pub usize);
#[derive(Component)]
struct Hud;

#[derive(Resource, Default)]
struct View {
    hood: bool,
    yaw: Option<f32>,
}

pub struct DrivePlugin;
impl Plugin for DrivePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<View>()
            .add_systems(Startup, hud_setup)
            .add_systems(FixedUpdate, physics)
            .add_systems(Update, (keys, follow, show_traffic, hud).chain());
    }
}

fn physics(
    k: Res<ButtonInput<KeyCode>>,
    mut sim: ResMut<Sim>,
    time: Res<Time>,
    net: Option<NonSendMut<Net>>,
    menu: Res<Menu>,
) {
    let on = |a, b| (k.pressed(a) || k.pressed(b)) as u8 as f32;
    let input = Input {
        throttle: on(KeyCode::KeyW, KeyCode::ArrowUp),
        brake: on(KeyCode::KeyS, KeyCode::ArrowDown),
        steer: on(KeyCode::KeyD, KeyCode::ArrowRight) - on(KeyCode::KeyA, KeyCode::ArrowLeft),
    };
    let open = sim.lobby || menu.paused || menu.design;
    let input = if open { Input::default() } else { input };
    sim.offset *= 0.92;
    if let Some(mut net) = net {
        net.tick(input, &mut sim);
        return;
    }
    if open {
        let Sim { cars, prev, .. } = &mut *sim;
        prev.clone_from(cars); // offline: freeze
        return;
    }
    let Sim {
        cfg,
        track,
        cars,
        prev,
        level,
        bumps,
        finish,
        time: clock,
        seed,
        ..
    } = &mut *sim;
    prev.clone_from(cars);
    world::step(
        cars,
        finish,
        bumps,
        clock,
        &[Some(input)],
        *level,
        cfg,
        track,
        time.delta_secs(),
        *seed,
    );
    if !sim.racing {
        sim.finish.fill(0.);
    }
}

fn keys(
    k: Res<ButtonInput<KeyCode>>,
    mut view: ResMut<View>,
    mut sim: ResMut<Sim>,
    net: Option<NonSendMut<Net>>,
) {
    if sim.lobby {
        return;
    }
    if k.just_pressed(KeyCode::KeyC) {
        view.hood = !view.hood;
    }
    if let Some(mut net) = net {
        net.keys(&k, &sim);
        return;
    }
    if k.just_pressed(KeyCode::KeyR) {
        restart(&mut sim, 1, &mut view);
    }
    if k.just_pressed(KeyCode::KeyT) {
        let density = (sim.density + 1) % 3;
        sim.density = density;
        sim.cfg.traffic.set_density(density);
        sim.bumps.clear();
    }
    for (level, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
        .into_iter()
        .enumerate()
    {
        if k.just_pressed(key) {
            sim.level = level;
            restart(&mut sim, 6, &mut view);
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub fn start_race(sim: &mut Sim, level: usize) {
    sim.level = level;
    restart(sim, 6, &mut View::default());
}

fn restart(sim: &mut Sim, n: usize, view: &mut View) {
    sim.racing = n > 1;
    sim.cars = world::grid(&sim.track, n);
    sim.prev = sim.cars.clone();
    sim.time = if n > 1 { -3.0 } else { 0.0 };
    sim.bumps.clear();
    sim.finish = vec![0.0; n];
    sim.seed += 1;
    view.yaw = None;
}

fn follow(
    sim: Res<Sim>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    menu: Res<Menu>,
    mut view: ResMut<View>,
    mut bodies: Query<(&CarId, &mut Transform, &mut Visibility), Without<Camera3d>>,
    mut cam: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    // interpolate between physics ticks so motion stays smooth at any frame rate
    let a = fixed.overstep_fraction();
    let lerp = |i: usize| {
        let (p, c) = (sim.prev[i], sim.cars[i]);
        let fix = if i == sim.me { sim.offset } else { Vec3::ZERO };
        (p.pos.lerp(c.pos, a) + fix, p.yaw + (c.yaw - p.yaw) * a)
    };
    for (id, mut t, mut visible) in &mut bodies {
        if id.0 >= sim.cars.len() {
            *visible = Visibility::Hidden;
            continue;
        }
        let (pos, yaw) = lerp(id.0);
        *t = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw));
        *visible = Visibility::Inherited;
    }
    let (pos, yaw) = lerp(sim.me.min(sim.cars.len() - 1));
    #[cfg(target_arch = "wasm32")]
    {
        use web_sys::wasm_bindgen::JsCast;
        let strength = if sim.lobby || menu.design || menu.paused {
            0.
        } else {
            ((sim.cars[sim.me].speed() - 26.) / 35.).clamp(0., 1.)
        };
        if let Some(w) = web_sys::window() {
            if let Ok(callback) = js_sys::Reflect::get(&w, &"lakelineSpeed".into()) {
                if let Some(f) = callback.dyn_ref::<js_sys::Function>() {
                    let _ = f.call1(&w, &strength.into());
                }
            }
        }
    }
    let cam_yaw = view.yaw.map_or(yaw, |y| {
        y + (yaw - y) * (1.0 - (-6.0 * time.delta_secs()).exp())
    });
    view.yaw = Some(cam_yaw);
    for (mut t, mut p) in &mut cam {
        let (eye, look) = if view.hood {
            let f = forward(yaw);
            (
                pos + f * 0.86 + Vec3::Y * 1.30,
                pos + f * 20.0 + Vec3::Y * 1.0,
            )
        } else {
            let f = forward(cam_yaw);
            (
                pos - f * 5.75 + Vec3::Y * 2.05,
                pos + f * 6.0 + Vec3::Y * 0.7,
            )
        };
        let (eye, look) = if sim.lobby {
            (
                pos + Vec3::new(3.7, 1.35, -5.1),
                pos + Vec3::new(1.65, 0.97, 0.85),
            )
        } else if menu.design {
            let a = time.elapsed_secs() * 0.35;
            (
                pos + Vec3::new(a.sin() * 6.0, 2.0, a.cos() * 6.0),
                pos + Vec3::Y * 0.6,
            )
        } else {
            (eye, look)
        };
        *t = Transform::from_translation(eye).looking_at(look, Vec3::Y);
        if let Projection::Perspective(p) = &mut *p {
            p.fov = if menu.design || sim.lobby {
                39.0_f32.to_radians()
            } else {
                (49.0
                    + 18.0 * sim.cars[sim.me.min(sim.cars.len() - 1)].speed()
                        / sim.cfg.car.max_speed)
                    .to_radians()
            };
        }
    }
}

fn show_traffic(
    sim: Res<Sim>,
    fixed: Res<Time<Fixed>>,
    mut q: Query<(&TrafficId, &mut Transform, &mut Visibility)>,
) {
    let time = sim.time - (1.0 - fixed.overstep_fraction()) * fixed.timestep().as_secs_f32();
    let cars = traffic::at(&sim.track, &sim.cfg.traffic, time.max(0.0), &sim.bumps);
    for (id, mut t, mut visible) in &mut q {
        let Some(car) = cars.get(id.0) else {
            *visible = Visibility::Hidden;
            continue;
        };
        if car.pos.distance_squared(sim.cars[sim.me].pos) > 380.0_f32.powi(2) {
            *visible = Visibility::Hidden;
            continue;
        }
        *t = Transform::from_translation(car.pos).with_rotation(Quat::from_rotation_y(car.yaw));
        *visible = Visibility::Inherited;
    }
}

fn hud_setup(mut c: Commands) {
    c.spawn((
        Text::new(""),
        TextFont {
            font_size: 18.0,
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(24.0),
            top: Val::Px(20.0),
            padding: UiRect::all(Val::Px(15.)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.015, 0.04, 0.055, 0.74)),
        Hud,
    ));
}

fn clock(t: f32) -> String {
    format!("{:02}:{:06.3}", (t / 60.0) as u32, t % 60.0)
}

fn hud(sim: Res<Sim>, menu: Res<Menu>, mut q: Query<(&mut Text, &mut Visibility), With<Hud>>) {
    for (_, mut v) in &mut q {
        *v = if sim.lobby || menu.design {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    let i = sim.me.min(sim.cars.len() - 1);
    let me = sim.cars[i];
    let done = |j: usize| sim.finish.get(j).copied().unwrap_or(0.0);
    let name = |j: usize| {
        sim.names.get(j).cloned().unwrap_or_else(|| {
            if j == i {
                "you".into()
            } else {
                format!("bot {j}")
            }
        })
    };

    let (checkpoint, metres) = shared::race::next(&sim.track, &me);
    let mut text = String::from("L A K E L I N E     /     LAKE ORIN\n");
    if sim.racing {
        let place = shared::race::position(&sim.track, &sim.cars, &sim.finish, i);
        if sim.time < 0.0 {
            text += &format!("GET READY  {:.0}\n", (-sim.time).ceil());
        } else if sim.time < 1.0 {
            text += "GO!\n";
        }
        text += &format!(
            "P{}/{}  {}\n",
            place,
            sim.cars.len(),
            ["easy", "medium", "hard"][sim.level]
        );
    } else {
        text += "free drive\n";
    }
    let shown = if done(i) > 0.0 {
        done(i)
    } else {
        sim.time.max(0.0)
    };
    text += &format!("{}\n", clock(shown));
    if done(i) > 0.0 {
        let mut results: Vec<(f32, usize)> = (0..sim.cars.len())
            .filter(|&j| done(j) > 0.0)
            .map(|j| (done(j), j))
            .collect();
        results.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (place, (t, j)) in results.iter().enumerate() {
            text += &format!("{}. {}  {}\n", place + 1, name(*j), clock(*t));
        }
    } else {
        let goal = if checkpoint == 4 {
            "finish".to_string()
        } else {
            format!("checkpoint {checkpoint}/3")
        };
        text += &format!("{goal} in {metres:.0} m\n");
    }
    text += &format!(
        "T   Traffic  {}      M   Sound  {}    Esc   Pause",
        ["Off", "Light", "Heavy"][sim.density as usize],
        if menu.muted { "Off" } else { "On" }
    );
    if !sim.names.is_empty() {
        text += &format!("\nRoom  /  {}", sim.names.join("  /  "));
    }
    for (mut t, _) in &mut q {
        t.0.clone_from(&text);
    }
}
