// Dump one interface group as a component tree summary.
use rs2009_protocol::cache::DiskCache;
use rs2009_protocol::interfaces::decode_interface;
fn main() {
    let cache = DiskCache::open(std::env::args().nth(1).expect("cache")).unwrap();
    let group: i32 = std::env::args().nth(2).expect("group").parse().unwrap();
    let files = cache.group_files(3, group as u16).unwrap();
    let mut comps: Vec<_> = files
        .iter()
        .map(|(file, data)| {
            let id = (group << 16) | *file as i32;
            decode_interface(id, data).ok()
        })
        .collect();
    comps.sort_by_key(|c| c.as_ref().map(|d| d.child()).unwrap_or(0));
    for d in comps.iter().flatten().take(14) {
        println!(
            "child {:3}: kind={} parent={:4} pos=({},{}) size=({}x{}) modes=(w{},h{},x{},y{}) name={:?} text={:?} color={:06x} ops={:?}",
            d.child(), d.kind, d.parent_id,
            d.original_x, d.original_y, d.original_width, d.original_height,
            d.width_mode, d.height_mode, d.x_mode, d.y_mode,
            d.name.as_deref().unwrap_or(""), d.text.as_deref().unwrap_or(""),
            d.text_color & 0xFFFFFF, d.ops
        );
    }
    println!("total components: {}", comps.len());
}
