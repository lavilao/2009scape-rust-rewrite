//! Complete source-only combat metadata from 2009Scape 88f3482.
//! Regenerate/audit with tests/npc-audio-audit.py. No audio assets are embedded.
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NpcCombat {
    pub npc_id: u16,
    /// Original order: attack, hurt, death. Zero is silent; absence stays absent.
    pub sounds: Option<[u16; 3]>,
    /// Zero means animation reset, not sequence zero.
    pub melee: Option<u16>,
    pub ranged: Option<u16>,
    pub magic: Option<u16>,
    pub defence: Option<u16>,
    pub death: Option<u16>,
}

pub fn all() -> &'static [NpcCombat] {
    static DATA: OnceLock<Vec<NpcCombat>> = OnceLock::new();
    DATA.get_or_init(|| {
        type Row = (
            u16,
            Option<[u16; 3]>,
            Option<u16>,
            Option<u16>,
            Option<u16>,
            Option<u16>,
            Option<u16>,
        );
        let rows: Vec<Row> = serde_json::from_str(include_str!("npc_combat_data.json"))
            .expect("audited NPC metadata");
        rows.into_iter()
            .map(
                |(npc_id, sounds, melee, ranged, magic, defence, death)| NpcCombat {
                    npc_id,
                    sounds,
                    melee,
                    ranged,
                    magic,
                    defence,
                    death,
                },
            )
            .collect()
    })
}

pub fn get(npc_id: u16) -> Option<&'static NpcCombat> {
    let rows = all();
    rows.binary_search_by_key(&npc_id, |r| r.npc_id)
        .ok()
        .map(|i| &rows[i])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_original_catalog_and_silent_resets() {
        let rows = all();
        assert_eq!(rows.len(), 8033);
        assert!(rows.windows(2).all(|p| p[0].npc_id < p[1].npc_id));
        assert_eq!(rows.iter().filter(|r| r.sounds.is_some()).count(), 1545);
        assert_eq!(
            rows.iter()
                .filter(|r| r.sounds.is_some_and(|s| s != [0; 3]))
                .count(),
            1536
        );
        for (id, sounds, sequences) in [
            (1, [511, 513, 512], [422, 404, 9055]),
            (41, [355, 357, 356], [5387, 5388, 5389]),
            (81, [369, 371, 370], [5849, 5850, 5851]),
            (100, [469, 472, 471], [6185, 6183, 6182]),
        ] {
            let row = get(id).unwrap();
            assert_eq!(row.sounds, Some(sounds));
            assert_eq!([row.melee, row.defence, row.death], sequences.map(Some));
        }
        assert_eq!(get(655).unwrap().defence, Some(0));
        let bork = get(7133).unwrap();
        assert_eq!(bork.sounds, None);
        assert_eq!((bork.melee, bork.death), (Some(8754), Some(8756)));
        assert!(get(u16::MAX).is_none());
    }
}
