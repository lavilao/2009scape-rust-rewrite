use super::*;

fn encoded_graph(ops: &[&[u8]], color: u8, alpha: u8, transpose: bool) -> Vec<u8> {
    let mut bytes = vec![ops.len() as u8];
    for op in ops {
        bytes.extend_from_slice(op);
    }
    bytes.extend([
        color,
        alpha,
        0,
        u8::from(transpose),
        1,
        1,
        0,
        254,
        3,
        0x20,
        0,
    ]);
    bytes
}

fn graph(ops: &[&[u8]], color: u8, alpha: u8, transpose: bool) -> Graph {
    Graph::decode(&encoded_graph(ops, color, alpha, transpose)).unwrap()
}

fn render_pixels(graph: &Graph, mode: PixelMode) -> Vec<u8> {
    render_graph(None, graph, 64, true, mode, &mut Vec::new()).unwrap()
}

fn sample(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * width + x) * 4;
    pixels[i..i + 4].try_into().unwrap()
}

#[test]
fn graph_output_follows_rt4_pixel_order_and_brightness() {
    let graph = graph(&[&[0, 2, 1, 0], &[0, 0, 1, 1, 0, 128]], 0, 1, true);
    assert!(graph.flags.transpose && graph.flags.wrap_s && graph.flags.wrap_t);
    assert_eq!(
        (
            graph.flags.scroll_u,
            graph.flags.scroll_v,
            graph.flags.mipmap_mode
        ),
        (-2, 3, 2)
    );
    let rgba = render_pixels(&graph, PixelMode::Rgba);
    assert_eq!(sample(&rgba, 64, 42, 0), [252, 252, 252, 128]);
    assert_eq!(sample(&rgba, 64, 42, 31), [157, 157, 157, 128]);
    assert_eq!(sample(&rgba, 64, 42, 63), [0, 0, 0, 0]);
    let reference = render_pixels(&graph, PixelMode::Reference);
    assert_eq!(sample(&reference, 64, 42, 31), [124, 124, 124, 0]);
    assert_eq!(sample(&reference, 64, 42, 63), [252, 252, 252, 0]);
}

#[test]
fn mono_override_replicates_the_red_channel_for_color_consumers() {
    let graph = graph(
        &[
            &[0, 1, 1, 1, 0, 0x40, 0xA0, 0xE0], // color fill
            &[0, 22, 1, 1, 0, 1, 0],            // monochrome invert reads the red channel only
            &[0, 11, 1, 1, 1, 8, 0, 1],         // green multiplier = 1/2
            &[0, 26, 1, 1, 0, 0x0b, 0, 1],      // binary threshold, alpha
        ],
        2,
        3,
        false,
    );
    let rgba = render_pixels(&graph, PixelMode::Rgba);
    assert_eq!(sample(&rgba, 64, 0, 0), [209, 128, 209, 255]);
}

#[test]
fn all_rt4_operator_headers_decode() {
    for (kind, arity) in ARITY.iter().enumerate() {
        let mut bytes = vec![0, kind as u8, 255, 0];
        bytes.extend(std::iter::repeat_n(0, usize::from(*arity)));
        let mut c = Cur::new(&bytes);
        assert!(decode_op(&mut c).is_some(), "operator {kind}");
        assert_eq!(c.p, bytes.len(), "operator {kind}");
    }
    assert_eq!(ARITY[37], 0, "wave interference has no child");
    assert!(is_mono(37));
    assert!(decode_op(&mut Cur::new(&[0, 40, 1, 0])).is_none());
    let mut truncated = encoded_graph(&[&[0, 0, 1, 0]], 0, 0, false);
    truncated.pop();
    assert!(Graph::decode(&truncated).is_none());
}

#[test]
fn brickwork_and_bark_generate_expected_bands() {
    let bytes = [
        0, 4, 255, 8, 0, 2, 1, 2, 2, 0, 0, 3, 0, 0, 4, 0, 0, 5, 0, 0, 6, 2, 0, 7, 0, 0,
    ];
    let op = decode_op(&mut Cur::new(&bytes)).unwrap();
    let Node::Brickwork(op) = op.node else {
        panic!("brickwork")
    };
    let grid = op.draw(&fractions(8)).unwrap();
    for (i, pixel) in grid.iter().enumerate() {
        assert_eq!(
            *pixel,
            [if i % 4 != 0 && (i / 8) % 4 != 0 {
                ONE
            } else {
                0
            }; 3]
        );
    }
    let op = BarkPattern::default();
    let bark = op.draw(64).unwrap();
    assert!(bark.contains(&[0; 3]));
    assert!(bark.iter().any(|rgb| rgb[0] > 3000));
    assert_eq!(bark, op.draw(64).unwrap());
}

#[test]
fn line_scatter_uses_rt4_seed_and_wrapped_coordinates() {
    let mut op = LineScatter::default();
    op.decode(1, &mut Cur::new(&[0, 1])).unwrap(); // one line
    op.decode(2, &mut Cur::new(&[4])).unwrap();
    op.decode(4, &mut Cur::new(&[0, 0])).unwrap(); // horizontal, no random angle
    let (sine, cosine) = sine_cosine();
    let output = op.draw(8, &sine, &cosine);
    // java.util.Random(0) -> x=5, y=6, base=1802 (after scaling).
    for (i, pixel) in output.iter().enumerate() {
        let step = (i / 8 + 8 - 5) % 8;
        assert_eq!(
            *pixel,
            [if i % 8 == 6 && step < 4 {
                1802 + 512 * step as i32
            } else {
                0
            }; 3]
        );
    }
}

#[test]
fn heights_interference_and_fractal_render_nontrivial_pixels() {
    let graph_for = |op: &[u8]| graph(&[&[0, 2, 1, 0], op, &[0, 0, 1, 0]], 1, 2, false);
    let normal = render_pixels(&graph_for(&[0, 33, 1, 0, 0]), PixelMode::Reference);
    assert_eq!(sample(&normal, 64, 10, 20), [131, 128, 255, 0]);
    let emboss = render_pixels(
        &graph_for(&[0, 35, 1, 1, 0, 0x40, 0, 0]),
        PixelMode::Reference,
    );
    assert_eq!(sample(&emboss, 64, 2, 20), [1, 1, 1, 0]);
    assert!(sample(&emboss, 64, 0, 20)[0] > 180);
    let interference = render_pixels(&graph_for(&[0, 37, 1, 0]), PixelMode::Rgba);
    assert_eq!(sample(&interference, 64, 31, 0), [255; 4]);
    assert_eq!(sample(&interference, 64, 31, 32), [0; 4]);
    let fractal = render_pixels(&graph_for(&[0, 31, 1, 0]), PixelMode::Reference);
    assert_eq!(sample(&fractal, 64, 0, 0), [0; 4]);
    assert_eq!(sample(&fractal, 64, 32, 0), [12, 12, 12, 0]);
}

fn fingerprint(pixels: &[u8]) -> u64 {
    pixels.iter().fold(0xcbf29ce484222325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    })
}

#[test]
fn new_operators_match_java_reference_pixels() {
    // These graphs were rendered by the original RT4 Texture.generateRgbaBytes
    // at both sizes. Shape rasterization includes a clipped line and circle,
    // a cubic curve, a bordered rectangle, and an ellipse.
    let fixtures = [
        // Brickwork
        (4, "030002ff000004ff05000701050203110514000705660000ff000102000101010000000000", [0x0be5fec419cc0558, 0x24284886ce4dd202]),
        // Bark pattern
        (28, "030002ff00001cff0400250102660209990406660000ff000102000101010000000000", [0x46a4e7a2570d9c63, 0x535e79da9b83d0a6]),
        // Shape rasterizer
        (29, "030002ff00001dff02000600ff00030011000900010203010102000e0004000a000c0010000e000c002848a00102ff8001000680080012345645678902030b00070004800300e04010fad02003030c000d000300030042e01a00909902030f000300030003003456781267890201000000ff000102000101010000000000", [0xe048ed25d8949e43, 0x9c462398343aad8a]),
        // Mandelbrot
        (31, "030002ff00001fff020005550100160000ff000102000101010000000000", [0x76770bdc011eb3f2, 0xb0ec50e7bd54c035]),
        // Normal map
        (33, "030002ff000021ff01002000000000ff000102000101010000000000", [0x0296c65d012c2c25, 0x2e4bfe5ec801a725]),
        // Emboss
        (35, "030002ff000023ff01004000000000ff000102000101010000000000", [0x69e29e5649216d25, 0x19033e96581f5325]),
        // Wave interference
        (37, "030002ff000025ff01050c000000ff000102000101010000000000", [0x601bc103bc22201d, 0xc30c83f9e9c5bfad]),
        // Line scatter
        (38, "030002ff000026ff0400090100ad02090407550000ff000102000101010000000000", [0x3673f2995c869fc2, 0xe2ac5160be247b80]),
    ];
    for (kind, encoded, expected) in fixtures {
        let graph = Graph::decode(&hex::decode(encoded).unwrap()).unwrap();
        for (size, hash) in [64, 128].into_iter().zip(expected) {
            let pixels = render_graph(None, &graph, size, size == 64, PixelMode::Rgba, &mut vec![])
                .unwrap_or_else(|| panic!("failed to render operator {kind} at {size}px"));
            assert_eq!(fingerprint(&pixels), hash, "operator {kind} at {size}px");
        }
    }
}

#[test]
fn detects_graph_cycles() {
    let graph = graph(&[&[0, 22, 1, 0, 0]], 0, 0, false);
    assert!(render_graph(None, &graph, 64, true, PixelMode::Rgba, &mut Vec::new()).is_none());
}

#[test]
#[ignore = "needs the real 530 cache packaged by the release workflow"]
fn real_cache_native_texture_graphs_render_at_both_resolutions() {
    let dir = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
    let cache = DiskCache::open(dir).unwrap();
    let ids = cache.ref_table(9).unwrap();
    assert_eq!(ids.ids.len(), 680);
    let mut failures = Vec::new();
    for &id in &ids.ids {
        for size in [64, 128] {
            if !render_texture(&cache, id, size)
                .is_some_and(|pixels| pixels.len() == size * size * 4)
            {
                failures.push((id, size));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "unrenderable (texture, size): {failures:?}"
    );
}
