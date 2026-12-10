//! RS-style 3D camera: yaw/pitch orbit around a target (the local player),
//! perspective projection and ground-plane picking. Pure math, fully
//! unit-testable headless (see ADR 001).

/// Column-major 4x4 matrix: `m[col][row]`. `clip = proj * view * pos`.
pub type Mat4 = [[f32; 4]; 4];

pub fn mat_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] =
                a[0][r] * b[c][0] + a[1][r] * b[c][1] + a[2][r] * b[c][2] + a[3][r] * b[c][3];
        }
    }
    out
}

/// Full 4x4 matrix inverse via the adjugate (cofactor) method.
/// Indexing: `m[col][row]`; `inverse[c][r] = cofactor(r, c) / det`.
pub fn mat_invert(m: &Mat4) -> Mat4 {
    // 3x3 minors of the 4x4 built from dropping row `skip_r` and col `skip_c`.
    let minor = |skip_r: usize, skip_c: usize| -> f32 {
        let mut rows = [0usize; 3];
        let mut ri = 0;
        for r in 0..4 {
            if r != skip_r {
                rows[ri] = r;
                ri += 1;
            }
        }
        let mut cols = [0usize; 3];
        let mut ci = 0;
        for c in 0..4 {
            if c != skip_c {
                cols[ci] = c;
                ci += 1;
            }
        }
        let at = |r: usize, c: usize| m[c][r];
        at(rows[0], cols[0])
            * (at(rows[1], cols[1]) * at(rows[2], cols[2])
                - at(rows[1], cols[2]) * at(rows[2], cols[1]))
            - at(rows[0], cols[1])
                * (at(rows[1], cols[0]) * at(rows[2], cols[2])
                    - at(rows[1], cols[2]) * at(rows[2], cols[0]))
            + at(rows[0], cols[2])
                * (at(rows[1], cols[0]) * at(rows[2], cols[1])
                    - at(rows[1], cols[1]) * at(rows[2], cols[0]))
    };

    let det = m[0][0] * minor(0, 0) - m[1][0] * minor(0, 1) + m[2][0] * minor(0, 2)
        - m[3][0] * minor(0, 3);
    let inv_det = 1.0 / det;

    let mut out = [[0.0f32; 4]; 4];
    for (c, col) in out.iter_mut().enumerate() {
        for (r, cell) in col.iter_mut().enumerate() {
            let sign = if (r + c) % 2 == 0 { 1.0 } else { -1.0 };
            *cell = sign * minor(c, r) * inv_det;
        }
    }
    out
}

/// Right-handed look-at view matrix (up = +Y).
pub fn look_at(eye: [f32; 3], target: [f32; 3]) -> Mat4 {
    let f = normalize([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]]);
    let r = normalize(cross(f, [0.0, 1.0, 0.0]));
    let u = cross(r, f);
    [
        [r[0], u[0], -f[0], 0.0],
        [r[1], u[1], -f[1], 0.0],
        [r[2], u[2], -f[2], 0.0],
        [-dot(r, eye), -dot(u, eye), dot(f, eye), 1.0],
    ]
}

/// WebGPU-style perspective: NDC Y points up, z is in [0, 1]. The viewport
/// maps positive NDC Y to the top of the framebuffer.
pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let f = 1.0 / (fov_y / 2.0).tan();
    [
        [f / aspect, 0.0, 0.0, 0.0],
        [0.0, f, 0.0, 0.0],
        [0.0, 0.0, far / (near - far), -1.0],
        [0.0, 0.0, (far * near) / (near - far), 0.0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = dot(v, v).sqrt();
    if len < f32::EPSILON {
        [0.0, 0.0, 0.0]
    } else {
        [v[0] / len, v[1] / len, v[2] / len]
    }
}

fn mul_point(m: &Mat4, p: [f32; 3]) -> [f32; 4] {
    let x = m[0][0] * p[0] + m[1][0] * p[1] + m[2][0] * p[2] + m[3][0];
    let y = m[0][1] * p[0] + m[1][1] * p[1] + m[2][1] * p[2] + m[3][1];
    let z = m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2];
    let w = m[0][3] * p[0] + m[1][3] * p[1] + m[2][3] * p[2] + m[3][3];
    [x, y, z, w]
}

/// Orbiting camera around `target`. Angles in radians; `dist` in world units
/// (tiles). `yaw = 0` looks north (camera south of the target), exactly like
/// the classic client default. `pitch` is the elevation of the camera above
/// the horizon; the RS range is roughly 0.35..1.5 (20°..85°).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3 {
    pub target: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    /// Vertical field of view (RS uses a narrow lens, ~34°).
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for Camera3 {
    fn default() -> Self {
        // Lumbridge spawn (see `GameState::new`).
        Self {
            target: [3222.5, 0.0, 3218.5],
            yaw: 0.0,
            pitch: 0.7,
            dist: 14.0,
            fov_y: 0.6,
            near: 0.1,
            far: 200.0,
        }
    }
}

impl Camera3 {
    pub fn clamped(mut self) -> Self {
        self.pitch = self.pitch.clamp(0.35, 1.5);
        self.dist = self.dist.clamp(4.0, 40.0);
        self.yaw = self.yaw.rem_euclid(std::f32::consts::TAU);
        self
    }

    /// Camera eye position: `target + dist * offset(yaw, pitch)`.
    pub fn eye(&self) -> [f32; 3] {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        [
            self.target[0] + self.dist * sy * cp,
            self.target[1] + self.dist * sp,
            self.target[2] + self.dist * cy * cp,
        ]
    }

    pub fn view(&self) -> Mat4 {
        look_at(self.eye(), self.target)
    }

    pub fn proj(&self, aspect: f32) -> Mat4 {
        perspective(self.fov_y, aspect, self.near, self.far)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        mat_mul(&self.proj(aspect), &self.view())
    }

    /// Projects a world point to screen pixels. `None` when behind the camera.
    pub fn world_to_screen(&self, w: f32, h: f32, p: [f32; 3]) -> Option<(f32, f32)> {
        let aspect = w / h;
        let clip = mul_point(&self.view_proj(aspect), p);
        if clip[3] <= f32::EPSILON {
            return None;
        }
        let ndc_x = clip[0] / clip[3];
        let ndc_y = clip[1] / clip[3];
        if !(-1.0..=1.0).contains(&ndc_x) || !(-1.0..=1.0).contains(&ndc_y) {
            // on-screen only; callers fall back to edge clamping
            return None;
        }
        Some(((ndc_x + 1.0) * 0.5 * w, (1.0 - ndc_y) * 0.5 * h))
    }

    /// Casts the ray through a screen pixel and intersects it with the
    /// horizontal plane at `ground_y` (the walking surface). Returns the
    /// world hit point; `None` when the ray never descends to the plane.
    pub fn screen_to_ground(
        &self,
        w: f32,
        h: f32,
        sx: f32,
        sy: f32,
        ground_y: f32,
    ) -> Option<[f32; 3]> {
        let aspect = w / h;
        let inv = mat_invert(&self.view_proj(aspect));
        let ndc_x = 2.0 * sx / w - 1.0;
        let ndc_y = 1.0 - 2.0 * sy / h;
        // far-plane corner and eye in world space define the picking ray
        let far_pt = mul_point(&inv, [ndc_x, ndc_y, 1.0]);
        let eye = self.eye();
        let dir = normalize([
            far_pt[0] / far_pt[3] - eye[0],
            far_pt[1] / far_pt[3] - eye[1],
            far_pt[2] / far_pt[3] - eye[2],
        ]);
        if dir[1] >= -1e-5 {
            return None; // looking up: no ground hit
        }
        let t = (ground_y - eye[1]) / dir[1];
        Some([eye[0] + dir[0] * t, ground_y, eye[2] + dir[2] * t])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) -> bool {
        // f32 through view/proj round trips: half-pixel tolerance is plenty
        (a - b).abs() < 0.5
    }

    #[test]
    fn invert_round_trips() {
        let m = mat_mul(
            &perspective(0.6, 1.5, 0.1, 200.0),
            &look_at([1.0, 20.0, -5.0], [5.0, 0.0, 5.0]),
        );
        let inv = mat_invert(&m);
        let id = mat_mul(&m, &inv);
        for c in 0..4 {
            for r in 0..4 {
                let expect = if c == r { 1.0 } else { 0.0 };
                assert!(approx(id[c][r], expect), "id[{c}][{r}] = {}", id[c][r]);
            }
        }
    }

    #[test]
    fn default_eye_is_south_and_above_target() {
        let cam = Camera3::default();
        let eye = cam.eye();
        assert!(eye[1] > cam.target[1], "camera above ground");
        assert!(
            eye[2] > cam.target[2],
            "camera south of target (looks north)"
        );
        assert!(approx(eye[0], cam.target[0]));
    }

    #[test]
    fn target_projects_to_screen_center() {
        let cam = Camera3::default();
        let (sx, sy) = cam
            .world_to_screen(800.0, 600.0, cam.target)
            .expect("target in view");
        assert!(approx(sx, 400.0), "sx={sx}");
        assert!(approx(sy, 300.0), "sy={sy}");
    }

    #[test]
    fn up_is_up_on_screen() {
        let cam = Camera3::default();
        let above = [cam.target[0], cam.target[1] + 3.0, cam.target[2]];
        let (_, sy) = cam.world_to_screen(800.0, 600.0, above).expect("in view");
        let (_, center_y) = cam.world_to_screen(800.0, 600.0, cam.target).unwrap();
        assert!(
            sy < center_y,
            "world +Y must render above the center (sy={sy})"
        );
    }

    #[test]
    fn screen_center_picks_the_target_tile() {
        let cam = Camera3 {
            pitch: 0.7,
            target: [3222.5, 7.0, 3218.5],
            ..Camera3::default()
        };
        let hit = cam
            .screen_to_ground(800.0, 600.0, 400.0, 300.0, 7.0)
            .expect("center ray hits ground");
        assert!(approx(hit[0], cam.target[0]), "x={}", hit[0]);
        assert!(approx(hit[2], cam.target[2]), "z={}", hit[2]);
    }

    #[test]
    fn picking_moves_with_the_cursor() {
        let cam = Camera3::default();
        // a pixel below center must pick a tile closer to the camera (south)
        let below = cam
            .screen_to_ground(800.0, 600.0, 400.0, 450.0, cam.target[1])
            .expect("ground hit");
        assert!(
            below[2] > cam.target[2],
            "south of target, got z={}",
            below[2]
        );
    }

    #[test]
    fn clamps_match_rs_limits() {
        let mut cam = Camera3::default();
        cam.pitch = 3.0;
        cam.dist = 900.0;
        let c = cam.clamped();
        assert!((c.pitch - 1.5).abs() < 1e-6);
        assert_eq!(c.dist, 40.0);
    }
}
