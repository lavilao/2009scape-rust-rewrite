//! RT4 HD model texture projection (GlModel's cylindrical, box and spherical mappings).

use super::ModelData;

#[derive(Clone, Copy)]
pub(super) struct Projection {
    pub kind: u8,
    pub axis: [i16; 3],
    pub scale: [i16; 3],
    pub rotation: u8,
    pub direction: i8,
    pub speed: i8,
    pub translation: [i8; 2],
}

pub(super) struct Projector {
    projection: Projection,
    center: [i32; 3],
    matrix: [[f32; 3]; 3],
    scale: [f32; 3],
}

impl Projector {
    pub(super) fn new(projection: Projection, center: [i32; 3]) -> Self {
        let [sx, sy, sz] = projection.scale;
        let inverse = |v: i16| 64.0 / f32::from(v as u16);
        let scale = match projection.kind {
            1 => [
                if sx < 0 { -f32::from(sx) / 1024.0 } else { 1.0 },
                inverse(sy),
                if sx > 0 { f32::from(sx) / 1024.0 } else { 1.0 },
            ],
            2 => [inverse(sx), inverse(sy), inverse(sz)],
            _ => projection.scale.map(|v| f32::from(v) / 1024.0),
        };
        let matrix = texture_transform(projection.axis, projection.rotation, scale);
        Self {
            projection,
            center,
            matrix,
            scale,
        }
    }

    pub(super) fn uv(&self, points: [[i32; 3]; 3]) -> Option<[[f32; 2]; 3]> {
        let Projection {
            kind,
            direction,
            speed,
            translation,
            ..
        } = self.projection;
        let speed = f32::from(speed) / 256.0;
        let [u_offset, v_offset] = translation.map(|v| f32::from(v) / 256.0);
        let transform = |v| self.matrix.map(|row| dot(v, row));
        let rotate = |[u, v]: [f32; 2]| match direction {
            1 => [-v, u],
            2 => [-u, -v],
            3 => [v, -u],
            _ => [u, v],
        };
        let period = if kind == 1 {
            f32::from(self.projection.scale[2] as u16) / 1024.0
        } else {
            1.0
        };
        let axis = if kind == 2 {
            let [a, b, c] = points;
            let normal = transform(cross(difference(b, a), difference(c, a)));
            let [nx, ny, nz] = std::array::from_fn(|i| normal[i] / self.scale[i]);
            dominant_axis(nx, ny, nz)
        } else {
            0
        };
        let mut uv = points.map(|point| {
            let [x, y, z] = transform(difference(point, self.center));
            let projected = match kind {
                1 => [(longitude(x, z) + 0.5) * period, y + speed + 0.5],
                2 => match axis {
                    0 => [x + speed + 0.5, v_offset + 0.5 - z],
                    1 => [x + speed + 0.5, z + v_offset + 0.5],
                    2 => [speed + 0.5 - x, u_offset + 0.5 - y],
                    3 => [x + speed + 0.5, u_offset + 0.5 - y],
                    4 => [z + v_offset + 0.5, u_offset + 0.5 - y],
                    _ => [v_offset + 0.5 - z, u_offset + 0.5 - y],
                },
                _ => {
                    let magnitude = (x * x + y * y + z * z).sqrt();
                    let asin = if magnitude != 0.0 {
                        f64::from(y / magnitude).asin() as f32
                    } else {
                        0.0
                    };
                    [
                        longitude(x, z) + 0.5,
                        asin / std::f32::consts::PI + speed + 0.5,
                    ]
                }
            };
            rotate(projected)
        });
        if kind != 2 {
            // Split triangles that cross the cylinder/sphere seam so the
            // sampler interpolates the short way around, as the GL model does.
            let component = (direction & 1) as usize;
            let first = uv[0][component];
            for corner in &mut uv[1..] {
                let current = &mut corner[component];
                if *current - first > period / 2.0 {
                    *current -= period;
                } else if first - *current > period / 2.0 {
                    *current += period;
                }
            }
        }
        uv.iter().flatten().all(|v| v.is_finite()).then_some(uv)
    }
}

pub(super) fn point(model: &ModelData, index: u16) -> [i32; 3] {
    let i = usize::from(index);
    [model.vx[i], model.vy[i], model.vz[i]]
}

pub(super) fn centers(
    model: &ModelData,
    pointers: &[Option<usize>],
    mappings: usize,
) -> Vec<[i32; 3]> {
    let mut bounds = vec![([i32::MAX; 3], [i32::MIN; 3]); mappings];
    for (i, (pointer, triangle)) in pointers.iter().zip(&model.tri).enumerate() {
        if !matches!(
            model.tri_material.get(i),
            Some(super::FaceMaterial::Texture(_))
        ) {
            continue;
        }
        let Some((min, max)) = pointer.and_then(|j| bounds.get_mut(j)) else {
            continue;
        };
        for vertex in triangle.map(|v| point(model, v)) {
            for j in 0..3 {
                min[j] = min[j].min(vertex[j]);
                max[j] = max[j].max(vertex[j]);
            }
        }
    }
    bounds
        .into_iter()
        .map(|(min, max)| {
            std::array::from_fn(|i| {
                if min[i] <= max[i] {
                    ((i64::from(min[i]) + i64::from(max[i])) / 2) as i32
                } else {
                    0
                }
            })
        })
        .collect()
}

fn texture_transform([p, m, n]: [i16; 3], rotation: u8, scale: [f32; 3]) -> [[f32; 3]; 3] {
    let yaw = f64::from(f32::from(rotation) * (std::f32::consts::TAU / 256.0));
    let (sin, cos) = (yaw.sin() as f32, yaw.cos() as f32);
    let yaw = [[cos, 0.0, sin], [0.0, 1.0, 0.0], [-sin, 0.0, cos]];
    let p = i32::from(p);
    let n = i32::from(n);
    let ny = f32::from(m) / 32767.0;
    let magnitude = f64::from((p * p).wrapping_add(n * n)).sqrt() as f32;
    let basis = if magnitude == 0.0 && ny == 0.0 {
        yaw
    } else {
        let (nx, nz) = if magnitude != 0.0 {
            (p as f32 / magnitude, -n as f32 / magnitude)
        } else {
            (0.0, 1.0)
        };
        let sn = -(1.0 - ny * ny).sqrt();
        let c = 1.0 - ny;
        // Columns of the tilt matrix, for yaw * tilt.
        let columns = [
            [ny + nz * nz * c, -nx * sn, nz * nx * c],
            [nx * sn, ny, -nz * sn],
            [nx * nz * c, nz * sn, ny + nx * nx * c],
        ];
        yaw.map(|row| columns.map(|col| dot(row, col)))
    };
    std::array::from_fn(|i| basis[i].map(|v| v * scale[i]))
}

fn difference(a: [i32; 3], b: [i32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i].wrapping_sub(b[i]) as f32)
}
fn dot([a, b, c]: [f32; 3], [x, y, z]: [f32; 3]) -> f32 {
    a * x + b * y + c * z
}
fn cross([a, b, c]: [f32; 3], [x, y, z]: [f32; 3]) -> [f32; 3] {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
fn longitude(x: f32, z: f32) -> f32 {
    (f64::from(x).atan2(f64::from(z)) as f32) / std::f32::consts::TAU
}
fn dominant_axis(nx: f32, ny: f32, nz: f32) -> u8 {
    let [x, y, z] = [nx.abs(), ny.abs(), nz.abs()];
    if y > x && y > z {
        u8::from(ny <= 0.0)
    } else if z > x && z > y {
        2 + u8::from(nz <= 0.0)
    } else {
        4 + u8::from(nx <= 0.0)
    }
}
