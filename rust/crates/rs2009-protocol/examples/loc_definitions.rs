//! Inspect metadata from selected scenery definitions in a supplied local cache.
//! Performs no network access and reads no model or sound archives.
use rs2009_protocol::cache::DiskCache;
use std::io::{Error, ErrorKind};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() < 2 {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "usage: loc_definitions CACHE_DIR OBJECT_ID ...",
        )
        .into());
    }
    let cache = DiskCache::open(&args[0])?;
    let mut rows = Vec::new();
    for arg in &args[1..] {
        let id = arg.parse::<u16>()?;
        let def = cache
            .loc_def(id)?
            .ok_or_else(|| Error::new(ErrorKind::NotFound, format!("scenery {id} is absent")))?;
        let transforms = def.transforms.as_ref().map(|t| {
            serde_json::json!({
                "varbit": t.varbit, "varp": t.varp, "children": t.children, "fallback": t.fallback,
            })
        });
        rows.push(serde_json::json!({
            "id": id, "name": def.name, "size": [def.size_x, def.size_y],
            "actions": def.actions, "transforms": transforms,
        }));
    }
    println!("{}", serde_json::to_string_pretty(&rows)?);
    Ok(())
}
