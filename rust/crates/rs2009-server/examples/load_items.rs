//! Development probe: loads the vendored item definitions and prints anchors.
use rs2009_server::items::ItemDefs;

fn main() {
    let path = std::path::Path::new("game/data/item_configs.json");
    match ItemDefs::load(path) {
        Ok(defs) => {
            println!("loaded {} item definitions", defs.len());
            for id in [1277, 1359, 7158, 1171, 526, 995, 1351, 303] {
                match defs.get(id) {
                    Some(def) => println!(
                        "  {id}: {} — equipable={} slot={} str={} reqs={:?}",
                        def.name,
                        def.equipable,
                        def.equipment_slot,
                        def.melee_strength,
                        def.requirements
                    ),
                    None => println!("  {id}: MISSING"),
                }
            }
        }
        Err(err) => {
            eprintln!("load failed: {err}");
            std::process::exit(1);
        }
    }
}
