use crate::{drive::Sim, net::Net, scene::CarMats};
use bevy::audio::{AudioSinkPlayback, Volume};
use bevy::prelude::*;
use shared::vehicle::forward;

#[derive(Resource, Default)]
pub struct Menu {
    pub paused: bool,
    pub design: bool,
    row: usize,
    pub muted: bool,
}

/// None until the player changes something.
#[derive(Resource, Default)]
struct Design(Option<[u8; 4]>);

const COLOURS: [(&str, [f32; 3]); 8] = [
    ("Silver", [0.55, 0.58, 0.63]),
    ("Red", [0.6, 0.08, 0.05]),
    ("Amber", [0.85, 0.55, 0.05]),
    ("Pine", [0.05, 0.3, 0.22]),
    ("Blue", [0.08, 0.2, 0.5]),
    ("Chalk", [0.8, 0.8, 0.76]),
    ("Ink", [0.03, 0.03, 0.05]),
    ("Plum", [0.3, 0.03, 0.18]),
];
const LIVERY: [(&str, Option<[f32; 3]>); 4] = [
    ("Plain", None),
    ("White stripes", Some([0.9, 0.9, 0.9])),
    ("Black stripes", Some([0.02, 0.02, 0.02])),
    ("Red stripes", Some([0.7, 0.05, 0.03])),
];
/// (name, roughness, metallic)
const FINISH: [(&str, f32, f32); 3] = [
    ("Gloss", 0.15, 0.1),
    ("Metallic", 0.3, 0.85),
    ("Matte", 0.95, 0.0),
];
const WHEELS: [(&str, [f32; 3]); 3] = [
    ("Silver", [0.6, 0.62, 0.65]),
    ("Black", [0.05, 0.05, 0.06]),
    ("Bronze", [0.55, 0.36, 0.15]),
];
const ROWS: [(&str, usize); 4] = [("Colour", 8), ("Livery", 4), ("Finish", 3), ("Wheels", 3)];

#[derive(Component)]
struct MapDot(usize);
#[derive(Component)]
struct Tick(usize);
#[derive(Component)]
struct SpeedText;
#[derive(Component)]
struct Overlay;
#[derive(Component)]
struct Engine;
#[derive(Component)]
struct Instrument;
fn instruments(sim: Res<Sim>, menu: Res<Menu>, mut q: Query<&mut Visibility, With<Instrument>>) {
    for mut v in &mut q {
        *v = if sim.lobby || menu.design {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}

const ROAD_DOTS: usize = 80;

pub struct UiPlugin;
impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Menu>()
            .init_resource::<Design>()
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (instruments, input, paint, overlay, minimap, tach, sound),
            );
    }
}

fn dot(x: f32, y: f32, size: f32) -> (Node, BorderRadius, BackgroundColor) {
    let node = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(x),
        top: Val::Px(y),
        width: Val::Px(size),
        height: Val::Px(size),
        ..default()
    };
    (node, BorderRadius::MAX, BackgroundColor(Color::WHITE))
}

/// A one second engine drone as an 8-bit WAV; pitch is changed at playback.
fn engine_wav() -> Vec<u8> {
    let n: u32 = 22050;
    let mut w: Vec<u8> = Vec::new();
    w.extend(b"RIFF");
    w.extend((36 + n).to_le_bytes());
    w.extend(b"WAVEfmt ");
    for v in [16u32, 0x0001_0001, n, n, 0x0008_0001] {
        w.extend(v.to_le_bytes());
    }
    w.extend(b"data");
    w.extend(n.to_le_bytes());
    w.extend((0..n).map(|i| {
        let t = i as f32 / n as f32;
        let saw = |hz: f32| (t * hz).fract() - 0.5;
        (128.0 + 70.0 * saw(55.0) + 40.0 * saw(110.0) + 20.0 * saw(27.0)) as u8
    }));
    w
}

fn setup(mut c: Commands, mut audio: ResMut<Assets<AudioSource>>) {
    let drone = audio.add(AudioSource {
        bytes: engine_wav().into(),
    });
    c.spawn((
        AudioPlayer(drone),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.15)),
        Engine,
    ));

    let map = Node {
        position_type: PositionType::Absolute,
        left: Val::Px(24.0),
        bottom: Val::Px(24.0),
        width: Val::Px(180.0),
        height: Val::Px(180.0),
        ..default()
    };
    c.spawn((
        Instrument,
        map,
        BorderRadius::MAX,
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
    ))
    .with_children(|m| {
        for i in 0..ROAD_DOTS + 6 {
            m.spawn((
                dot(0.0, 0.0, if i < ROAD_DOTS { 4.0 } else { 8.0 }),
                MapDot(i),
            ));
        }
    });

    let dial = Node {
        position_type: PositionType::Absolute,
        right: Val::Px(24.0),
        bottom: Val::Px(24.0),
        width: Val::Px(200.0),
        height: Val::Px(180.0),
        ..default()
    };
    c.spawn((
        Instrument,
        dial,
        BorderRadius::MAX,
        BackgroundColor(Color::srgba(0.015, 0.04, 0.055, 0.68)),
    ))
    .with_children(|d| {
        for i in 0..24 {
            let a = (210.0 - i as f32 * 240.0 / 23.0).to_radians();
            d.spawn((
                dot(95.0 + a.cos() * 90.0, 95.0 - a.sin() * 90.0, 10.0),
                Tick(i),
            ));
        }
        d.spawn((
            Text::new(""),
            TextFont {
                font_size: 34.0,
                ..default()
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(55.0),
                top: Val::Px(65.0),
                ..default()
            },
            SpeedText,
        ));
    });

    c.spawn((
        Text::new(""),
        TextFont {
            font_size: 25.0,
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(4.0),
            top: Val::Percent(28.0),
            padding: UiRect::all(Val::Px(30.)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.015, 0.04, 0.055, 0.91)),
        TextColor(Color::srgb(1., 0.84, 0.49)),
        Overlay,
    ));
}

fn input(
    k: Res<ButtonInput<KeyCode>>,
    mut menu: ResMut<Menu>,
    mut design: ResMut<Design>,
    sim: Res<Sim>,
    net: Option<NonSendMut<Net>>,
) {
    if sim.lobby {
        return;
    }
    if k.just_pressed(KeyCode::KeyM) {
        menu.muted = !menu.muted;
    }
    if k.just_pressed(KeyCode::Tab) {
        menu.design = !menu.design;
        menu.paused = false;
    }
    if k.just_pressed(KeyCode::Escape) {
        if menu.design {
            menu.design = false
        } else {
            menu.paused = !menu.paused
        }
    }
    if !menu.design {
        return;
    }
    if k.just_pressed(KeyCode::ArrowUp) {
        menu.row = (menu.row + 3) % 4;
    }
    if k.just_pressed(KeyCode::ArrowDown) {
        menu.row = (menu.row + 1) % 4;
    }
    let len = ROWS[menu.row].1 as u8;
    let step = if k.just_pressed(KeyCode::ArrowRight) {
        1
    } else if k.just_pressed(KeyCode::ArrowLeft) {
        len - 1
    } else {
        return;
    };
    let mut d = design.0.unwrap_or([sim.me as u8, 0, 0, 0]);
    d[menu.row] = (d[menu.row] + step) % len;
    design.0 = Some(d);
    if let Some(mut net) = net {
        net.send_design(d);
    }
}

fn paint(
    sim: Res<Sim>,
    design: Res<Design>,
    mats: Res<CarMats>,
    mut assets: ResMut<Assets<StandardMaterial>>,
    mut done: Local<[Option<[u8; 4]>; 6]>,
) {
    for i in 0..6 {
        let own = design.0.filter(|_| i == sim.me);
        let d = own
            .or_else(|| sim.designs.get(i).copied())
            .unwrap_or([i as u8, 0, 0, 0]);
        if done[i] == Some(d) {
            continue;
        }
        done[i] = Some(d);
        let [c, l, f, w] = d.map(usize::from);
        let ([r, g, b], (_, rough, metal)) = (COLOURS[c % 8].1, FINISH[f % 3]);
        for (handle, [r, g, b]) in [
            (&mats.body[i], [r, g, b]),
            (&mats.stripe[i], LIVERY[l % 4].1.unwrap_or([r, g, b])),
        ] {
            if let Some(m) = assets.get_mut(handle) {
                (m.base_color, m.perceptual_roughness, m.metallic) =
                    (Color::srgb(r, g, b), rough, metal);
            }
        }
        if let Some(m) = assets.get_mut(&mats.rim[i]) {
            let [r, g, b] = WHEELS[w % 3].1;
            m.base_color = Color::srgb(r, g, b);
        }
    }
}

fn overlay(
    menu: Res<Menu>,
    design: Res<Design>,
    sim: Res<Sim>,
    mut q: Query<(&mut Text, &mut Visibility), With<Overlay>>,
) {
    let text = if menu.design {
        let d = design.0.unwrap_or([sim.me as u8, 0, 0, 0]).map(usize::from);
        let values = [
            COLOURS[d[0] % 8].0,
            LIVERY[d[1] % 4].0,
            FINISH[d[2] % 3].0,
            WHEELS[d[3] % 3].0,
        ];
        let rows: String = (0..4)
            .map(|i| {
                format!(
                    "{} {}:  < {} >\n",
                    if i == menu.row { ">" } else { "  " },
                    ROWS[i].0,
                    values[i]
                )
            })
            .collect();
        format!("D E S I G N    /    S 1\n\n{rows}\narrows to change, Tab to close")
    } else if menu.paused {
        "PAUSED\n\n1  /  2  /  3    Race difficulty\nR    Free drive\nT    Traffic\nC    Camera\nTab    Design\nM    Sound\n\nOnline races keep running\nEsc    Resume".into()
    } else {
        String::new()
    };
    for (mut t, mut v) in &mut q {
        *v = if text.is_empty() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        t.0.clone_from(&text);
    }
}

/// Heading-up map of the road nearby.
fn minimap(
    sim: Res<Sim>,
    mut q: Query<(&MapDot, &mut Node, &mut BackgroundColor, &mut Visibility)>,
) {
    let me = sim.cars[sim.me.min(sim.cars.len() - 1)];
    let f = forward(me.yaw);
    let right = Vec3::new(-f.z, 0.0, f.x);
    for (dot, mut node, mut colour, mut visible) in &mut q {
        let pos = if dot.0 < ROAD_DOTS {
            sim.track
                .samples
                .get((me.seg + dot.0).saturating_sub(20))
                .map(|s| s.pos)
        } else {
            sim.cars.get(dot.0 - ROAD_DOTS).map(|c| c.pos)
        };
        if dot.0 >= ROAD_DOTS {
            colour.0 = if dot.0 - ROAD_DOTS == sim.me {
                Color::srgb(1.0, 0.75, 0.1)
            } else {
                Color::srgb(0.9, 0.25, 0.2)
            };
        }
        let at = pos
            .map(|p| Vec2::new((p - me.pos).dot(right), (p - me.pos).dot(f)) * 0.35)
            .filter(|v| v.length() < 82.0);
        *visible = if at.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if let Some(v) = at {
            (node.left, node.top) = (Val::Px(87.0 + v.x), Val::Px(87.0 - v.y));
        }
    }
}

fn tach(
    sim: Res<Sim>,
    mut ticks: Query<(&Tick, &mut BackgroundColor)>,
    mut text: Query<&mut Text, With<SpeedText>>,
) {
    let me = sim.cars[sim.me.min(sim.cars.len() - 1)];
    let (gear, rpm) = me.gear_rpm(&sim.cfg.car);
    for (tick, mut colour) in &mut ticks {
        let lit = (tick.0 as f32) < rpm / 7500.0 * 24.0;
        colour.0 = match (lit, tick.0 >= 19) {
            (true, true) => Color::srgb(1.0, 0.2, 0.1),
            (true, false) => Color::WHITE,
            _ => Color::srgba(1.0, 1.0, 1.0, 0.2),
        };
    }
    for mut t in &mut text {
        t.0 = format!("{:3.0}\nkm/h  {gear}", me.speed() * 3.6);
    }
}

fn sound(sim: Res<Sim>, menu: Res<Menu>, q: Query<&AudioSink, With<Engine>>) {
    let (_, rpm) = sim.cars[sim.me.min(sim.cars.len() - 1)].gear_rpm(&sim.cfg.car);
    for sink in &q {
        sink.set_speed(0.6 + rpm / 7500.0 * 1.6);
        if sim.lobby || menu.muted || menu.paused || menu.design {
            sink.pause()
        } else {
            sink.play()
        }
    }
}
