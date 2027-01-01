//! Inspect scenery placements from an explicitly supplied local map square.
//! Uses DiskCache and its existing configured keys. Performs no network access.
use rs2009_protocol::cache::DiskCache;
use std::collections::BTreeSet;
use std::io::{Error, ErrorKind};

fn world_tile(region: u16, local: u8) -> Option<u16> {
    if local >= 64 {
        return None;
    }
    region.checked_mul(64)?.checked_add(u16::from(local))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() < 3 {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "usage: map_locations CACHE_DIR RX RY [OBJECT_ID ...]",
        )
        .into());
    }
    let rx = args[1].parse::<u16>()?;
    let ry = args[2].parse::<u16>()?;
    let wanted = args[3..]
        .iter()
        .map(|arg| arg.parse::<u16>())
        .collect::<Result<BTreeSet<_>, _>>()?;
    let cache = DiskCache::open(&args[0])?;
    let locations = cache
        .locs_chunk(i32::from(rx), i32::from(ry))?
        .ok_or_else(|| Error::new(ErrorKind::NotFound, "selected scenery archive is absent"))?;
    let mut rows = Vec::new();
    for loc in locations {
        if !wanted.is_empty() && !wanted.contains(&loc.obj_id) {
            continue;
        }
        let x = world_tile(rx, loc.x);
        let y = world_tile(ry, loc.y);
        let (Some(x), Some(y)) = (x, y) else {
            return Err(Error::new(ErrorKind::InvalidData, "world tile overflows u16").into());
        };
        rows.push((loc.obj_id, x, y, loc.plane, loc.loc_type, loc.rotation));
    }
    rows.sort_unstable();
    println!("{}", serde_json::to_string_pretty(&rows)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_coordinates_respect_map_square_and_world_bounds() {
        assert_eq!(world_tile(52, 31), Some(3359));
        assert_eq!(world_tile(54, 49), Some(3505));
        assert_eq!(world_tile(1023, 63), Some(u16::MAX));
        assert_eq!(world_tile(1024, 0), None);
        assert_eq!(world_tile(0, 64), None);
    }
}
