//! Static, vertex-coloured scenery batched in road sections for frustum culling.
use bevy::{
    prelude::*,
    render::{mesh::PrimitiveTopology, render_asset::RenderAssetUsages},
};
use shared::track::Track;

pub fn bridge(i: usize) -> bool {
    (403..503).contains(&i)
}
fn hash(i: usize) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9e3779b9);
    h = (h ^ (h >> 16)).wrapping_mul(0x85ebca6b);
    (h % 10000) as f32 / 10000.
}
#[derive(Default)]
struct Batch {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}
impl Batch {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: u32) {
        self.points
            .extend([a.to_array(), b.to_array(), c.to_array()]);
        self.colors.extend(
            [Color::srgb_u8((color >> 16) as u8, (color >> 8) as u8, color as u8)
                .to_linear()
                .to_f32_array(); 3],
        );
    }
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: u32) {
        self.tri(a, b, c, col);
        self.tri(a, c, d, col);
    }
    fn beam(&mut self, a: Vec3, b: Vec3, r: f32, col: u32) {
        let axis = (b - a).normalize();
        let x = if axis.y.abs() > 0.96 {
            Vec3::X
        } else {
            axis.cross(Vec3::Y).normalize()
        } * r;
        let y = axis.cross(x);
        let corners = [x + y, x - y, -x - y, y - x, x + y];
        for e in corners.windows(2) {
            self.quad(a + e[0], a + e[1], b + e[1], b + e[0], col);
        }
        self.quad(
            b + corners[0],
            b + corners[1],
            b + corners[2],
            b + corners[3],
            col,
        );
    }
    fn pine(&mut self, p: Vec3, h: f32, seed: usize) {
        let col = [0x1b4037, 0x375343, 0x47634a, 0x294a40, 0x677344][seed % 5];
        self.beam(p, p + Vec3::Y * h * 0.58, h * 0.018, 0x49372b);
        for l in 0..3 {
            let base = p + Vec3::Y * h * (0.17 + l as f32 * 0.22);
            let top = base + Vec3::Y * h * 0.47;
            let edge = |k: usize| {
                let a = k as f32 * std::f32::consts::TAU / 7. + seed as f32 + l as f32;
                base + Vec3::new(a.cos(), hash(k % 7 + seed) * 0.29, a.sin())
                    * h
                    * (0.235 - l as f32 * 0.044)
            };
            for k in 0..7 {
                self.tri(edge(k + 1), edge(k), top, col);
            }
        }
    }
    fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        mesh.compute_flat_normals();
        mesh
    }
}

pub fn build(
    c: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    t: &Track,
) {
    let stone = mats.add(StandardMaterial {
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 0.89,
        ..default()
    });
    let sky = mats.add(StandardMaterial {
        unlit: true,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let mut dome = Sphere::new(950.).mesh().uv(64, 32);
    let sun = Vec3::new(0.45, 0.29, 1.).normalize();
    let shades: Vec<_> = dome
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap()
        .iter()
        .map(|&v| {
            let n = Vec3::from(v).normalize();
            let glow = n.dot(sun).max(0.);
            let tint = Vec3::new(0.52, 0.64, 0.67)
                .lerp(Vec3::new(0.085, 0.22, 0.39), (n.y * 1.6).clamp(0., 1.));
            (tint + Vec3::new(0.7, 0.45, 0.23) * (glow.powi(14) + glow.powi(400) * 3.))
                .extend(1.)
                .to_array()
        })
        .collect();
    dome.insert_attribute(Mesh::ATTRIBUTE_COLOR, shades);
    c.spawn((
        Sky,
        Mesh3d(meshes.add(dome)),
        MeshMaterial3d(sky),
        bevy::pbr::NotShadowCaster,
    ));
    let mut emit = |b: Batch| {
        c.spawn((Mesh3d(meshes.add(b.mesh())), MeshMaterial3d(stone.clone())));
    };
    let road = |i: usize, x: f32, y: f32| t.samples[i].pos + t.samples[i].right * x + Vec3::Y * y;
    let w = t.half_width;
    for start in (0..t.samples.len() - 1).step_by(32) {
        let mut batch = Batch::default();
        for i in start..(start + 32).min(t.samples.len() - 1) {
            for side in [-1., 1.] {
                let p = road(i, side * (w + 0.13), 0.);
                batch.beam(p - Vec3::Y * 0.35, p + Vec3::Y * 0.86, 0.074, 0x535a56);
                if i % 3 == 0 {
                    batch.beam(
                        p + Vec3::Y * 0.83,
                        p + Vec3::Y * 1.08,
                        0.09,
                        if side > 0. { 0xe55325 } else { 0xffedbd },
                    );
                }
                if bridge(i) {
                    batch.beam(
                        road(i, side * w, -0.48),
                        road(i + 1, side * w, -0.48),
                        0.5,
                        0x737875,
                    );
                    batch.beam(
                        road(i, side * w, 1.12),
                        road(i + 1, side * w, 1.12),
                        0.055,
                        0xd8ded7,
                    );
                }
            }
            if bridge(i) {
                continue;
            }
            let forest = (220..380).contains(&i) || (670..810).contains(&i);
            let cliff = |j: usize, k: usize| {
                let n = hash(j + 432 * k);
                let (x, y) = [
                    (1.8, 0.2),
                    (2.1 + n * 3., 3. + n * 2.),
                    (3.0 + n * 5., 8. + n * 3.),
                    (9. + n, 13.),
                ][k];
                road(j, w + x, y)
            };
            for k in 0..3 {
                let col = [0x51514b, 0x68695e, 0x717065, 0x494f48, 0x78796c]
                    [(hash(i + 37 * k) * 5.) as usize];
                batch.quad(
                    cliff(i, k),
                    cliff(i + 1, k),
                    cliff(i + 1, k + 1),
                    cliff(i, k + 1),
                    col,
                );
            }
            if i % 2 == 0 || forest {
                batch.pine(road(i, w + 1.65, 0.1), 4. + hash(i) * 9., i);
            }
            if forest || i % 11 == 0 {
                batch.pine(road(i, -w - 2.3, -2.6), 8. + hash(i + 2) * 11., i + 3);
            }
            if i % 2 == 0 {
                batch.pine(road(i, w + 10., 12.6), 8. + hash(i + 15) * 14., i + 5);
            }
        }
        emit(batch);
    }
    let mut spans = Batch::default();
    for center in [428usize, 478] {
        for side in [-1., 1.] {
            let tower = road(center, side * 2.0, 49.);
            spans.beam(road(center, side * 7.7, -28.), tower, 1., 0xe2ded0);
            for j in 1..=10 {
                for direction in [-1, 1] {
                    let foot = road(
                        (center as i32 + direction * (3 + j * 2)) as usize,
                        side * 6.65,
                        0.,
                    );
                    spans.beam(
                        foot,
                        tower - Vec3::Y * (15. - j as f32 * 1.4),
                        0.085,
                        0xf6f0dd,
                    );
                }
            }
        }
        spans.beam(road(center, -4., 36.), road(center, 4., 36.), 1.1, 0xddd8cc);
    }
    for gate in 1..=4 {
        let i = shared::race::gate(t, gate);
        for side in [-1., 1.] {
            spans.beam(
                road(i, side * 6.6, 0.),
                road(i, side * 6.6, 6.3),
                0.2,
                0xffae26,
            );
        }
        spans.beam(road(i, -7., 6.2), road(i, 7., 6.2), 0.32, 0x142935);
        for j in -6..6 {
            spans.beam(
                road(i, j as f32, 6.2),
                road(i, j as f32 + 0.98, 6.2),
                0.34,
                if j % 2 == 0 { 0xffb52c } else { 0xf7f1de },
            );
        }
    }
    emit(spans);
    // Serrated ridgelines on the far shore. Vary the height at several scales.
    for z in (-600..4600).step_by(400) {
        let mut ridge = Batch::default();
        let peak = |j: i32, k: usize| {
            let h = (j + 128) as usize;
            let height = 110. + (j as f32 * 0.31).sin() * 61. + hash(h) * 54.;
            let x = [236., 320., 391., 458., 546.][k] + hash(h + k) * 61.;
            let y = [-20., height * 0.27, height * 0.6, height * 0.82, height][k];
            Vec3::new(x, y, j as f32 * 25.)
        };
        for i in z / 25..z / 25 + 16 {
            for k in 0..4 {
                let col = [0x325952, 0x456256, 0x606c72, 0xdde3da][k];
                ridge.quad(
                    peak(i, k),
                    peak(i + 1, k),
                    peak(i + 1, k + 1),
                    peak(i, k + 1),
                    col,
                );
            }
        }
        // Flattened mirror of the distant shore below the translucent water.
        let mirror = Batch {
            points: ridge
                .points
                .iter()
                .map(|&[x, y, z]| [x, -24. - y.max(-12.) * 0.85, z])
                .collect(),
            colors: ridge.colors.clone(),
        };
        emit(mirror);
        emit(ridge);
    }
}

#[derive(Component)]
pub struct Sky;
pub fn follow_sky(
    camera: Query<&Transform, With<Camera3d>>,
    mut sky: Query<&mut Transform, (With<Sky>, Without<Camera3d>)>,
) {
    if let Ok(camera) = camera.single() {
        for mut transform in &mut sky {
            transform.translation = camera.translation;
        }
    }
}
