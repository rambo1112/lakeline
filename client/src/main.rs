mod drive;
mod net;
mod scene;
mod ui;
mod valley;

use bevy::prelude::*;

fn game() -> drive::Sim {
    let cfg = shared::config();
    let track = shared::track::Track::new(&cfg.track);
    let cars = shared::world::grid(&track, 1);
    drive::Sim {
        lobby: cfg!(target_arch = "wasm32"),
        racing: false,
        density: 1,
        cfg,
        track,
        prev: cars.clone(),
        cars,
        level: 0,
        bumps: Default::default(),
        finish: vec![0.0],
        time: 0.0,
        seed: 1,
        me: 0,
        names: Vec::new(),
        designs: Vec::new(),
        offset: Vec3::ZERO,
    }
}

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Lakeline".into(),
            fit_canvas_to_parent: true,
            ..default()
        }),
        ..default()
    }))
    .insert_resource(Time::<Fixed>::from_hz(120.0))
    .insert_resource(game())
    .add_plugins((scene::ScenePlugin, drive::DrivePlugin, ui::UiPlugin))
    .add_systems(PreUpdate, net::receive);
    #[cfg(target_arch = "wasm32")]
    app.add_systems(PreUpdate, net::launch);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(net) = net::join_url().and_then(net::Net::connect) {
        app.insert_non_send_resource(net);
    }
    app.run();
}

#[test]
fn scene_and_keyboard() {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<AudioSource>>()
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(game())
        .add_plugins((scene::ScenePlugin, drive::DrivePlugin, ui::UiPlugin));
    app.update();
    for key in [
        KeyCode::Digit2,
        KeyCode::KeyT,
        KeyCode::KeyC,
        KeyCode::Tab,
        KeyCode::ArrowRight,
    ] {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
        app.update();
    }
    let sim = app.world().resource::<drive::Sim>();
    assert_eq!((sim.cars.len(), sim.density, sim.level), (6, 2, 1));
    assert!(app.world().resource::<ui::Menu>().design);
    assert!(app.world().resource::<Assets<Mesh>>().len() > 40);
}
