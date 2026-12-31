//! Crop stages, disease and harvest yields, from Patch.kt and CropGrowth.kt.
use super::{crop, Crop, Farm, Health, Kind, Plot, Site, SITES};
use rand::Rng;

pub(super) fn clear(now: u64) -> Plot {
    Plot {
        stage: 3,
        next: now + 300,
        ..Plot::default()
    }
}
pub(super) fn plant(c: &Crop, compost: u8, now: u64) -> Plot {
    let remaining = match c.kind {
        Kind::Allotment | Kind::Hops | Kind::Herb => 3 + compost,
        Kind::Mushroom => 6,
        Kind::Flower if matches!(c.seed, 5099 | 5100) => 3,
        k => k.stock().max(1),
    };
    Plot {
        seed: c.seed,
        remaining,
        compost,
        next: now + c.kind.minutes() * 60,
        ..Plot::default()
    }
}
fn interval(kind: Kind) -> u64 {
    if matches!(kind, Kind::Fruit | Kind::Calquat) {
        45 * 60
    } else {
        kind.minutes() * 60
    }
}
fn flowers(farm: &Farm, site: Site, c: &Crop) -> bool {
    if !(708..=715).contains(&site.key) {
        return false;
    }
    let key = 728 + (site.key - 708) / 2;
    farm.plots.get(&key).is_some_and(|p| {
        p.health == Health::Healthy
            && (p.seed == 14589 || p.seed == c.flower)
            && crop(p.seed).is_some_and(|flower| p.stage == flower.stages)
    })
}

// Always process the earliest deadline first. A flower protects the adjoining
// allotment only after its actual maturity, even when catching up weeks later.
pub(super) fn advance(farm: &mut Farm, now: u64, mut roll: impl FnMut() -> u8) {
    while let Some((site, mut p)) = SITES
        .iter()
        .filter_map(|site| {
            let p = *farm.plots.get(&site.key)?;
            (p.next != 0 && p.next <= now).then_some((*site, p))
        })
        .min_by_key(|(site, p)| (p.next, site.kind != Kind::Flower))
    {
        let due = p.next;
        p.next = 0;
        if p.seed == 0 {
            p.stage = p.stage.saturating_sub(1);
            if p.stage > 0 {
                p.next = due + 300;
            }
        } else if let Some(c) = crop(p.seed) {
            if p.health == Health::Diseased {
                p.health = Health::Dead;
            } else if p.health == Health::Healthy && p.stage < c.stages {
                let susceptible = p.stage > 0
                    && !p.watered
                    && !p.protected
                    && site.key != 2788
                    && !matches!(p.seed, 5106 | 12148)
                    && !flowers(farm, site, c);
                if susceptible
                    && roll()
                        < match p.compost {
                            1 => 10,
                            2 => 5,
                            _ => 18,
                        }
                {
                    p.health = Health::Diseased;
                } else {
                    p.stage += 1;
                }
                p.watered = false;
                if p.stage < c.stages {
                    p.next = due + c.kind.minutes() * 60;
                }
            } else if p.checked && p.remaining < c.kind.stock() {
                p.remaining += 1;
                if p.remaining < c.kind.stock() {
                    p.next = due + interval(c.kind);
                }
            }
        }
        farm.plots.insert(site.key, p);
    }
}

pub(super) fn pick(p: &mut Plot, c: &Crop, level: u8, magic: bool, now: u64) {
    let mut rng = rand::thread_rng();
    let consume = match c.kind {
        Kind::Herb => {
            let base = match c.seed {
                5291 => 24,
                5292 => 28,
                5293 => 31,
                5294 => 36,
                5295 | 6311 => 39,
                12176 | 5296 => 43,
                5297 => 46,
                5298 => 50,
                5299 => 54,
                5300 => 57,
                5301 => 60,
                5302 => 64,
                5303 => 67,
                _ => 71,
            };
            let mut save = (u32::from(level) + base).min(80);
            if magic {
                save = (save * 11).div_ceil(10);
            }
            rng.gen_range(0..256) > save
        }
        Kind::Allotment | Kind::Hops => {
            let chance: u32 = if c.kind == Kind::Hops { 6 } else { 8 };
            rng.gen_ratio(
                1,
                if magic {
                    chance + (chance * 11).div_ceil(10)
                } else {
                    chance
                },
            )
        }
        _ => true,
    };
    if consume {
        p.remaining = p.remaining.saturating_sub(1);
    }
    if c.kind.stock() > 0 {
        if p.next == 0 {
            p.next = now + interval(c.kind);
        }
    } else if p.remaining == 0 {
        *p = clear(now);
    }
}
