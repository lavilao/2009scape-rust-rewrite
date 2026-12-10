//! Dev tool: renders a headless snapshot of the real 3D world (terrain +
//! objects + entities) around the Lumbridge spawn to a PNG, to verify
//! model placement, scale, orientation and colours without a GPU.
//!
//! Usage: cargo run -p rs2009-client --example snapshot -- [cache-dir] [out.png]
use rs2009_client::game::GameState;

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/home/z/my-project/realcache".into());
    let out = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "/tmp/world-snapshot.png".into());

    let mut game = GameState::new(
        Some(std::path::Path::new(&dir)),
        "snapshot".into(),
        "player".into(),
    );
    // seed the world with the entities the server would spawn
    game.ground_items
        .push(rs2009_protocol::packets::GroundItemView {
            x: 3224,
            y: 3222,
            plane: 0,
            item_id: 1511,
            amount: 1,
        });

    let terrain = game.terrain_mesh();
    let objects = game.objects_mesh();
    let entities = game.marker_mesh();
    println!(
        "meshes: terrain {} verts, objects {} verts, entities {} verts",
        terrain.verts.len(),
        objects.verts.len(),
        entities.verts.len()
    );

    // camera: above and behind the player looking north over Lumbridge
    let w = 1280usize;
    let h = 720usize;
    let aspect = w as f32 / h as f32;
    game.cam3.target = [
        game.player.x as f32 + 0.5,
        game.map.corner_height(game.player.x, game.player.y, 0),
        game.player.y as f32 + 0.5,
    ];
    game.cam3.yaw = 0.0;
    game.cam3.pitch = 0.60;
    game.cam3.dist = 18.0;
    let vp = game.cam3.view_proj(aspect);

    // z-buffered triangle rasterizer
    let mut color = vec![[120u8, 170u8, 255u8]; w * h];
    let mut depth = vec![f32::INFINITY; w * h];
    // projects without frustum-culling whole triangles: vertices slightly
    // outside the frustum keep their screen position so edge-straddling
    // triangles still rasterize (the GPU clips per fragment)
    let project = |v: rs2009_client::render_gpu::GpuVertex| -> Option<([f32; 3], [f32; 3])> {
        let m = &vp;
        let x = v.pos[0];
        let y = v.pos[1];
        let z = v.pos[2];
        let cx = m[0][0] * x + m[1][0] * y + m[2][0] * z + m[3][0];
        let cy = m[0][1] * x + m[1][1] * y + m[2][1] * z + m[3][1];
        let cw = m[0][3] * x + m[1][3] * y + m[2][3] * z + m[3][3];
        if cw <= 0.1 {
            return None;
        }
        let ndc_x = cx / cw;
        let ndc_y = cy / cw;
        let ndc_z = (m[0][2] * x + m[1][2] * y + m[2][2] * z + m[3][2]) / cw;
        if !(-2.0..=2.0).contains(&ndc_x)
            || !(-2.0..=2.0).contains(&ndc_y)
            || !(0.0..=1.0).contains(&ndc_z)
        {
            return None;
        }
        let sx = (ndc_x * 0.5 + 0.5) * w as f32;
        let sy = (0.5 - ndc_y * 0.5) * h as f32;
        Some(([sx, sy, ndc_z], v.color))
    };

    let draw_mesh = |verts: &[rs2009_client::render_gpu::GpuVertex],
                     idx: &[u32],
                     color: &mut Vec<[u8; 3]>,
                     depth: &mut Vec<f32>| {
        let mut tris = 0usize;
        for tri in idx.chunks(3) {
            let (a, b, c) = match (
                project(verts[tri[0] as usize]),
                project(verts[tri[1] as usize]),
                project(verts[tri[2] as usize]),
            ) {
                (Some(a), Some(b), Some(c)) => (a, b, c),
                _ => continue,
            };
            let ([ax, ay, az], ca) = a;
            let ([bx, by, bz], cb) = b;
            let ([cx2, cy2, cz], cc) = c;
            if az > 1.0 || bz > 1.0 || cz > 1.0 {
                continue;
            }
            let min_x = ax.min(bx).min(cx2).floor().clamp(0.0, w as f32) as usize;
            let max_x = ax.max(bx).max(cx2).ceil().clamp(0.0, w as f32) as usize;
            let min_y = ay.min(by).min(cy2).floor().clamp(0.0, h as f32) as usize;
            let max_y = ay.max(by).max(cy2).ceil().clamp(0.0, h as f32) as usize;
            let area = (bx - ax) * (cy2 - ay) - (by - ay) * (cx2 - ax);
            if area.abs() < 1e-6 {
                continue;
            }
            let inv = 1.0 / area;
            for py in min_y..max_y {
                for px in min_x..max_x {
                    let fx = px as f32 + 0.5;
                    let fy = py as f32 + 0.5;
                    let w0 = ((bx - fx) * (cy2 - fy) - (by - fy) * (cx2 - fx)) * inv;
                    let w1 = ((cx2 - fx) * (ay - fy) - (cy2 - fy) * (ax - fx)) * inv;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let z = w0 * az + w1 * bz + w2 * cz;
                    let i = py * w + px;
                    if z < depth[i] {
                        depth[i] = z;
                        let c = [
                            ((w0 * ca[0] + w1 * cb[0] + w2 * cc[0]) * 255.0) as u8,
                            ((w0 * ca[1] + w1 * cb[1] + w2 * cc[1]) * 255.0) as u8,
                            ((w0 * ca[2] + w1 * cb[2] + w2 * cc[2]) * 255.0) as u8,
                        ];
                        color[i] = c;
                        tris += 1;
                    }
                }
            }
        }
        tris
    };

    let t1 = draw_mesh(&terrain.verts, &terrain.idx, &mut color, &mut depth);
    let t2 = draw_mesh(&objects.verts, &objects.idx, &mut color, &mut depth);
    let t3 = draw_mesh(&entities.verts, &entities.idx, &mut color, &mut depth);
    println!("rasterized triangles: terrain {t1}, objects {t2}, entities {t3}");

    // write PNG (uncompressed, minimal)
    let mut png = Vec::new();
    png.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let chunk = |png: &mut Vec<u8>, ty: &[u8; 4], data: &[u8]| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        png.extend_from_slice(ty);
        png.extend_from_slice(data);
        let mut crc = 0xFFFF_FFFFu32;
        for &b in ty.iter().chain(data.iter()) {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        png.extend_from_slice(&(!crc).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    let mut raw = Vec::with_capacity(h * (w * 3 + 1));
    for row in color.chunks(w) {
        raw.push(0); // filter: none
        for px in row {
            raw.extend_from_slice(px);
        }
    }
    // store with zlib store-mode blocks (no compression, valid zlib)
    let mut zdata = Vec::new();
    zdata.push(0x78);
    zdata.push(0x01);
    let mut pos = 0;
    while pos < raw.len() {
        let len = (raw.len() - pos).min(65_535);
        let last = pos + len >= raw.len();
        zdata.push(if last { 1 } else { 0 });
        zdata.extend_from_slice(&(len as u16).to_le_bytes());
        zdata.extend_from_slice(&(!(len as u16)).to_le_bytes());
        zdata.extend_from_slice(&raw[pos..pos + len]);
        pos += len;
    }
    let adler = |data: &[u8]| -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for &x in data {
            a = (a + x as u32) % 65_521;
            b = (b + a) % 65_521;
        }
        b << 16 | a
    };
    zdata.extend_from_slice(&adler(&raw).to_be_bytes());
    chunk(&mut png, b"IDAT", &zdata);
    chunk(&mut png, b"IEND", &[]);
    std::fs::write(&out, &png).expect("write png");
    println!("wrote {out} ({} bytes)", png.len());
}
