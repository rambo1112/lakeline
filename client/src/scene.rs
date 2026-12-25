use crate::drive::{CarId, Sim, TrafficId};
use crate::valley::{bridge, build};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use shared::track::Track;

fn asphalt(
    images: &mut Assets<Image>,
    mats: &mut Assets<StandardMaterial>,
) -> Handle<StandardMaterial> {
    let mut texture = |pixels: Vec<u8>, format| {
        let mut img = Image::new(
            Extent3d {
                width: 128,
                height: 128,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            format,
            RenderAssetUsages::RENDER_WORLD,
        );
        use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
        img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        images.add(img)
    };
    let wet = include_bytes!("asphalt.bin");
    let color = texture(
        wet.iter()
            .flat_map(|&v| {
                let n = 49 + v / 9;
                [n, n + 3, n + 6, 255]
            })
            .collect(),
        TextureFormat::Rgba8UnormSrgb,
    );
    let rough = texture(
        wet.iter()
            .flat_map(|&v| [255, 30 + v / 2, 255, 255])
            .collect(),
        TextureFormat::Rgba8Unorm,
    );
    mats.add(StandardMaterial {
        base_color_texture: Some(color),
        metallic_roughness_texture: Some(rough),
        perceptual_roughness: 1.,
        metallic: 0.12,
        ..default()
    })
}

/// Loft rounded, tapered cross sections in local car coordinates.
fn coachwork(sections: &[(f32, f32, f32, f32)]) -> Mesh {
    let mut pts = vec![];
    let mut indices = vec![];
    for (i, &(z, w, base, top)) in sections.iter().enumerate() {
        for (x, y) in [
            (-0.82, 0.),
            (-1., 0.24),
            (-1., 0.7),
            (-0.88, 0.94),
            (-0.65, 1.),
            (0.65, 1.),
            (0.88, 0.94),
            (1., 0.7),
            (1., 0.24),
            (0.82, 0.),
        ] {
            pts.push([w * x, base + y * (top - base), z]);
        }
        for k in 0..10 {
            let a = i as u32 * 10 + k;
            let b = i as u32 * 10 + (k + 1) % 10;
            if i > 0 {
                indices.extend([a - 10, a, b, b, b - 10, a - 10]);
            }
            if k > 0 && k < 9 {
                if i == 0 {
                    indices.extend([0, a, b]);
                }
                if i + 1 == sections.len() {
                    indices.extend([i as u32 * 10, b, a]);
                }
            }
        }
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pts)
    .with_inserted_indices(Indices::U32(indices));
    m.compute_normals();
    m
}

/// Per-car materials the design screen recolours.
#[derive(Resource, Default)]
pub struct CarMats {
    pub body: Vec<Handle<StandardMaterial>>,
    pub stripe: Vec<Handle<StandardMaterial>>,
    pub rim: Vec<Handle<StandardMaterial>>,
}

pub struct ScenePlugin;
impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.62, 0.68, 0.72)))
            .insert_resource(AmbientLight {
                brightness: 400.0,
                ..default()
            })
            .add_systems(Startup, setup)
            .add_systems(
                PostUpdate,
                crate::valley::follow_sky.before(TransformSystem::TransformPropagate),
            );
    }
}

/// Strip along the track between two (lateral offset, height) edges, left edge first.
fn ribbon(t: &Track, a: (f32, f32), b: (f32, f32), keep: impl Fn(usize) -> bool) -> Mesh {
    let mut pos = Vec::new();
    for s in &t.samples {
        for (off, h) in [a, b] {
            pos.push((s.pos + s.right * off + Vec3::Y * h).to_array());
        }
    }
    let idx = (0..t.samples.len() as u32 - 1)
        .filter(|&i| keep(i as usize))
        .flat_map(|i| {
            let v = i * 2;
            [v, v + 1, v + 2, v + 1, v + 3, v + 2]
        })
        .collect();
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_indices(Indices::U32(idx));
    m.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        (0..t.samples.len())
            .flat_map(|i| [[0., i as f32 / 5.], [1., i as f32 / 5.]])
            .collect::<Vec<_>>(),
    );
    m.compute_normals();
    m
}

fn mat(
    m: &mut Assets<StandardMaterial>,
    r: f32,
    g: f32,
    b: f32,
    rough: f32,
) -> Handle<StandardMaterial> {
    m.add(StandardMaterial {
        base_color: Color::srgb(r, g, b),
        perceptual_roughness: rough,
        double_sided: true,
        cull_mode: None,
        ..default()
    })
}

fn setup(
    mut c: Commands,
    sim: Res<Sim>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let t = &sim.track;
    let w = t.half_width;
    let road = asphalt(&mut images, &mut mats);
    let paint = mat(&mut mats, 0.85, 0.85, 0.80, 0.5);
    let steel = mat(&mut mats, 0.55, 0.57, 0.60, 0.3);
    let grass = mat(&mut mats, 0.16, 0.26, 0.11, 0.9);

    let water = mats.add(StandardMaterial {
        base_color: Color::srgba(0.09, 0.39, 0.43, 0.79),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.14,
        ..default()
    });

    let mut add = |mesh: Mesh, m: &Handle<StandardMaterial>| {
        c.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone())));
    };
    add(ribbon(t, (-w, 0.0), (w, 0.0), |_| true), &road);
    add(
        ribbon(t, (-0.08, 0.02), (0.08, 0.02), |i| i % 3 == 0),
        &paint,
    );
    for x in [-w + 0.4, w - 0.5] {
        add(ribbon(t, (x, 0.02), (x + 0.14, 0.02), |_| true), &paint);
    }
    for x in [-w - 0.1, w + 0.1] {
        add(ribbon(t, (x, 0.53), (x, 0.81), |_| true), &steel);
        add(
            ribbon(t, (x - 0.1, 0.81), (x + 0.1, 0.81), |_| true),
            &steel,
        );
    }
    add(
        ribbon(t, (-w - 18.0, -32.0), (-w, -0.02), |i| !bridge(i)),
        &grass,
    );
    add(
        ribbon(t, (w, -0.02), (w + 2.0, 0.25), |i| !bridge(i)),
        &grass,
    );
    add(
        ribbon(t, (w + 8.0, 13.0), (w + 60.0, 22.0), |i| !bridge(i)),
        &grass,
    );
    add(
        Plane3d::default()
            .mesh()
            .size(9000.0, 9000.0)
            .build()
            .translated_by(Vec3::new(0.0, -12.0, 2000.0)),
        &water,
    );
    build(&mut c, &mut meshes, &mut mats, t);

    // our own simple coupe: body, cabin, spoiler, tail light, four wheels
    let glass = mat(&mut mats, 0.03, 0.04, 0.05, 0.05);
    let tyre = mat(&mut mats, 0.02, 0.02, 0.02, 0.8);
    let red = mats.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.1, 0.05),
        emissive: LinearRgba::rgb(4.0, 0.1, 0.0),
        ..default()
    });
    let wheel = meshes.add(Cylinder::new(0.36, 0.3));
    let shell = meshes.add(coachwork(&[
        (-2.16, 0.89, 0.29, 0.88),
        (-1.85, 1.01, 0.23, 0.95),
        (-1.28, 1.04, 0.21, 0.95),
        (0., 0.96, 0.21, 0.95),
        (1.36, 1., 0.22, 0.95),
        (2.03, 0.91, 0.26, 0.78),
        (2.2, 0.74, 0.29, 0.61),
    ]));
    let trim = meshes.add(Cuboid::new(1.72, 0.18, 0.06));
    let exhaust = meshes.add(Cuboid::new(0.29, 0.105, 0.1));
    let plate = meshes.add(Cuboid::new(0.46, 0.12, 0.05));
    let mirror = meshes.add(Cuboid::new(0.23, 0.12, 0.18));
    let support = meshes.add(Cuboid::new(0.06, 0.15, 0.15));
    let cabin = meshes.add(coachwork(&[
        (-1.63, 0.73, 0.86, 0.96),
        (-0.58, 0.78, 0.86, 1.38),
        (0.21, 0.77, 0.86, 1.38),
        (1.12, 0.8, 0.86, 0.96),
    ]));
    let wing = meshes.add(Cuboid::new(1.7, 0.08, 0.35));
    let lamp = meshes.add(Cuboid::new(1.6, 0.08, 0.05));
    let hub = meshes.add(Cylinder::new(0.22, 0.32));
    let stripe_low = meshes.add(Cuboid::new(0.16, 0.012, 3.2));
    let stripe_roof = meshes.add(Cuboid::new(0.16, 0.012, 0.79));
    let mut car_mats = CarMats::default();
    let paints = [
        (0.55, 0.58, 0.63),
        (0.6, 0.08, 0.05),
        (0.85, 0.6, 0.05),
        (0.05, 0.3, 0.22),
        (0.08, 0.2, 0.5),
        (0.8, 0.8, 0.76),
    ];
    for (id, (r, g, b)) in paints.into_iter().enumerate() {
        let body = mat(&mut mats, r, g, b, 0.2);
        let stripe = mat(&mut mats, r, g, b, 0.2);
        let rim = mat(&mut mats, 0.6, 0.62, 0.65, 0.3);
        car_mats.body.push(body.clone());
        car_mats.stripe.push(stripe.clone());
        car_mats.rim.push(rim.clone());
        c.spawn((CarId(id), Transform::default(), Visibility::default()))
            .with_children(|car| {
                for sign in [-1., 1.] {
                    for (mesh, m, x, y, z) in [
                        (&exhaust, &steel, 0.61, 0.32, -2.17),
                        (&support, &tyre, 0.52, 0.98, -1.94),
                        (&mirror, &body, 0.99, 1.01, 0.59),
                        (&exhaust, &paint, 0.59, 0.67, 2.06),
                    ] {
                        car.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(m.clone()),
                            Transform::from_xyz(sign * x, y, z),
                        ));
                    }
                }
                for x in [-0.25, 0.25] {
                    car.spawn((
                        Mesh3d(stripe_low.clone()),
                        MeshMaterial3d(stripe.clone()),
                        Transform::from_xyz(x, 0.952, -0.25),
                    ));
                    car.spawn((
                        Mesh3d(stripe_roof.clone()),
                        MeshMaterial3d(stripe.clone()),
                        Transform::from_xyz(x, 1.382, -0.185),
                    ));
                }
                for (x, z) in [(-0.92, 1.35), (0.92, 1.35), (-0.92, -1.35), (0.92, -1.35)] {
                    car.spawn((
                        Mesh3d(hub.clone()),
                        MeshMaterial3d(rim.clone()),
                        Transform::from_xyz(x, 0.36, z)
                            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                    ));
                }
                for (mesh, m, y, z) in [
                    (&shell, &body, 0., 0.),
                    (&cabin, &glass, 0., 0.),
                    (&wing, &body, 1.075, -1.97),
                    (&trim, &tyre, 0.69, -2.16),
                    (&lamp, &red, 0.715, -2.19),
                    (&plate, &paint, 0.49, -2.17),
                    (&trim, &tyre, 0.32, -2.12),
                ] {
                    car.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(m.clone()),
                        Transform::from_xyz(0.0, y, z),
                    ));
                }
                for (x, z) in [(-0.92, 1.35), (0.92, 1.35), (-0.92, -1.35), (0.92, -1.35)] {
                    car.spawn((
                        Mesh3d(wheel.clone()),
                        MeshMaterial3d(tyre.clone()),
                        Transform::from_xyz(x, 0.36, z)
                            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                    ));
                }
            });
    }

    c.insert_resource(car_mats);

    let van = meshes.add(Cuboid::new(2.0, 1.6, 4.6));
    let dull = [
        mat(&mut mats, 0.75, 0.75, 0.72, 0.6),
        mat(&mut mats, 0.3, 0.32, 0.35, 0.6),
        mat(&mut mats, 0.35, 0.22, 0.14, 0.6),
    ];
    let total = 2 * (t.length() / sim.cfg.traffic.heavy_gap.min(sim.cfg.traffic.gap)) as usize;
    for i in 0..total {
        let paint = dull[i % 3].clone();
        c.spawn((TrafficId(i), Transform::default(), Visibility::Hidden))
            .with_children(|car| {
                if i % 4 == 0 {
                    for z in [-2.3, 2.3] {
                        car.spawn((
                            Mesh3d(trim.clone()),
                            MeshMaterial3d(glass.clone()),
                            Transform::from_xyz(0., 1.47, z).with_scale(Vec3::new(1., 3., 1.)),
                        ));
                    }
                    car.spawn((
                        Mesh3d(van.clone()),
                        MeshMaterial3d(paint),
                        Transform::from_xyz(0.0, 1.15, 0.0),
                    ));
                } else {
                    car.spawn((
                        Mesh3d(shell.clone()),
                        MeshMaterial3d(paint),
                        Transform::default(),
                    ));
                    car.spawn((
                        Mesh3d(cabin.clone()),
                        MeshMaterial3d(glass.clone()),
                        Transform::default(),
                    ));
                }
                for (x, z) in [(-0.92, 1.35), (0.92, 1.35), (-0.92, -1.35), (0.92, -1.35)] {
                    car.spawn((
                        Mesh3d(wheel.clone()),
                        MeshMaterial3d(tyre.clone()),
                        Transform::from_xyz(x, 0.36, z)
                            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                    ));
                }
            });
    }

    c.spawn((
        DirectionalLight {
            illuminance: 12500.0,
            shadows_enabled: true,
            color: Color::srgb(1.0, 0.92, 0.8),
            ..default()
        },
        Transform::from_xyz(28.0, 42.0, 65.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    c.spawn((
        Camera3d::default(),
        Msaa::Off,
        DistanceFog {
            color: Color::srgb(0.62, 0.68, 0.72),
            falloff: FogFalloff::Linear {
                start: 120.0,
                end: 900.0,
            },
            ..default()
        },
    ));
}
