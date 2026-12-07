use rs2009_client::models::rs_hsl_to_rgb;
fn main() {
    for (name, c) in [
        ("green-9", 0b0_1001_110_111111u16),
        ("red-0", 0b0_0000_111_111111),
        ("hue4", 0b0_0100_110_111111),
    ] {
        println!("{name}: {:?}", rs_hsl_to_rgb(c));
    }
}
