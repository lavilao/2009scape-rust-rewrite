//! Four compost bins from CompostBins.kt and CompostBin.kt. Only the number
//! of items and resulting product are needed once a batch has been mixed.
use super::{count, remove_items, Action, Player, Position, ResultMessage, CROPS};
use rand::Rng;
use rs2009_db::farming::Bin;
use std::collections::BTreeSet;

pub(super) fn bins() -> impl Iterator<Item = (u16, Position)> {
    [
        (7836, 3056, 3312),
        (7837, 2804, 3464),
        (7838, 3604, 3523),
        (7839, 2663, 3375),
    ]
    .into_iter()
    .map(|(id, x, y)| (id, Position { x, y, plane: 0 }))
}
fn product(id: u16) -> Option<u16> {
    Some(match id {
        1982 => 2518,
        5982 | 2114 | 5980 | 6043 | 6045 | 6047 | 6049 | 6051 | 5974 | 5978 | 5972 | 247 | 239
        | 6018 | 2998 | 261 | 263 | 265 | 267 | 269 | 2481 | 3000 | 3049 | 213 | 211 | 219
        | 217 | 2485 | 3051 | 215 => 6034,
        6055 => 6032,
        _ if id != 0 && id != 6059 && CROPS.iter().any(|c| c.produce == id) => 6032,
        _ => return None,
    })
}
pub(super) fn menu(p: &Player, key: u16, time: u64) -> (String, String, Vec<Action>) {
    let bin = p.farm.bins.get(&key).copied().unwrap_or_default();
    let (line, actions) = if bin.ready > time {
        (
            format!(
                "The compost needs {} more minutes.",
                (bin.ready - time).div_ceil(60)
            ),
            vec![],
        )
    } else if bin.ready != 0 {
        (
            format!("Ready to collect ({} remaining).", bin.amount),
            vec![Action::Scoop(bin.product)],
        )
    } else if bin.amount == 15 {
        (
            "Full. Close the lid to start composting.".into(),
            vec![Action::Seal],
        )
    } else {
        let ids: BTreeSet<_> = p
            .inventory
            .iter()
            .map(|s| s.id)
            .filter(|&id| product(id).is_some())
            .collect();
        (
            format!("{}/15 full. Add weeds or produce.", bin.amount),
            ids.into_iter().map(Action::Fill).collect(),
        )
    };
    ("Compost bin".into(), line, actions)
}

pub(super) fn use_bin(
    p: &mut Player,
    key: u16,
    a: Action,
    time: u64,
) -> Result<ResultMessage, &'static str> {
    let mut bin = p.farm.bins.get(&key).copied().unwrap_or_default();
    let msg = match a {
        Action::Fill(id) => {
            let output = product(id).unwrap();
            let n = count(p, id).min(u32::from(15 - bin.amount));
            remove_items(p, id, n);
            bin.product = if bin.amount == 0 || bin.product == output {
                output
            } else {
                6032
            };
            bin.amount += n as u8;
            ResultMessage("You add material to the compost bin.", 0.0, 832)
        }
        Action::Seal => {
            bin.ready = time + rand::thread_rng().gen_range(35..50) * 60;
            ResultMessage("The contents have begun to rot.", 0.0, 0)
        }
        Action::Scoop(id) => {
            if id == 2518 {
                if !p.add_item(id, 1) {
                    return Err("Make room in your pack first.");
                }
            } else {
                let bucket = p
                    .inventory
                    .iter_mut()
                    .find(|s| s.id == 1925)
                    .ok_or("Bring an empty bucket.")?;
                bucket.id = id;
            }
            bin.amount -= 1;
            if bin.amount == 0 {
                bin = Bin::default();
            }
            ResultMessage(
                "You collect the finished product.",
                if id == 6034 { 8.5 } else { 4.5 },
                8905,
            )
        }
        _ => return Err("No such option."),
    };
    p.farm.bins.insert(key, bin);
    Ok(msg)
}
