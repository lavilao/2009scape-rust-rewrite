//! Catch levels, base XP and outputs for species in the shipped spawn data.
//! Numerical reference: 2009Scape Traps, BNetTypes and FalconCatch. Per-catch
//! XP uses the server's normal rounded XP rate, including fractional bird XP.
use rs2009_db::saves::Position;
use rs2009_protocol::hunter::{self, JADINKO, MARASAMAW, PURO_ENTER, PURO_EXIT, VINE};

pub(super) const fn tile(x: u16, y: u16) -> Position {
    Position { x, y, plane: 0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Method {
    Snare,
    Box,
    Deadfall,
    Net,
    Plant,
    Butterfly,
    Impling,
    Falcon,
}
use Method::*;

impl Method {
    pub(super) fn tools(self) -> &'static [u16] {
        match self {
            Snare => &[10006],
            Box => &[10008],
            Net => &[303, 954],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Prey {
    pub id: u16,
    pub method: Method,
    pub level: u8,
    pub xp: f64,
    pub product: u16,
}

pub(super) fn prey(id: u16) -> Option<Prey> {
    let (method, level, xp, product) = match id {
        5073 => (Snare, 1, 34., 10088),
        5075 => (Snare, 5, 48., 10090),
        5076 => (Snare, 9, 61., 10091),
        5074 => (Snare, 11, 64.7, 10089),
        5072 => (Snare, 19, 95.2, 10087),
        5081 => (Box, 27, 100., 10092),
        7021..=7023 => (Box, 48, 150., 12551),
        5079 => (Box, 53, 198., 10033),
        5080 => (Box, 63, 265., 10034),
        7012 | 7014 => (Box, 66, 400., 12535),
        5089 => (Deadfall, 23, 128., 10113),
        5088 => (Deadfall, 33, 168., 10129),
        5086 => (Deadfall, 37, 204., 10105),
        7039 => (Deadfall, 44, 200., 12567),
        5087 => (Deadfall, 51, 200., 10109),
        5117 => (Net, 29, 152., 10149),
        5114 => (Net, 47, 224., 10146),
        5115 => (Net, 59, 272., 10147),
        5116 => (Net, 67, 304., 10148),
        // Native adaptation for the requested later plant trap.
        JADINKO => (Plant, 70, 350., VINE),
        5085 => (Butterfly, 15, 24., 10020),
        5084 => (Butterfly, 25, 34., 10018),
        5083 => (Butterfly, 35, 44., 10016),
        5082 => (Butterfly, 45, 54., 10014),
        5098 => (Falcon, 43, 104., 10125),
        5099 => (Falcon, 57, 132., 10115),
        5100 => (Falcon, 69, 156., 10127),
        _ => {
            let i = hunter::impling(id)?;
            let (level, wild, puro) = [
                (17, 20., 18.),
                (22, 22., 20.),
                (28, 24., 22.),
                (36, 27., 25.),
                (42, 29., 27.),
                (50, 32., 30.),
                (58, 36., 34.),
                (65, 216., 44.),
                (74, 240., 50.),
                (83, 300., 65.),
            ][i];
            (
                Impling,
                level,
                if id >= 6055 { puro } else { wild },
                11238 + 2 * i as u16,
            )
        }
    };
    Some(Prey {
        id,
        method,
        level,
        xp,
        product,
    })
}

/// Native scenery states, ordered armed, caught, collapsed. Empty boulders
/// and young trees return to their original id once dismantled.
pub(super) fn states(id: u16) -> [u16; 3] {
    match id {
        5072..=5076 => [19175, 19178 + (id - 5072) * 2, 19174],
        5117 => [19678, 19675, 19651],
        5114 => [19650, 19654, 19665],
        5115 => [19662, 19659, 19673],
        5116 => [19670, 19667, 19681],
        5089 => [19206, 19214, 19218],
        5088 => [19206, 19212, 19217],
        5086 => [19206, 19208, 19217],
        5087 => [19206, 19210, 19216],
        7039 => [28937, 28940, 28941],
        JADINKO => [61003, 61004, 61005],
        _ => [19187, 19189, 19192],
    }
}

/// One fixed trap site beside each relevant population in npc_spawns.json.
pub(super) const SITES: &[(u16, Position, u16)] = &[
    (19679, tile(3536, 3448), 5117),
    (19652, tile(3412, 3076), 5114),
    (19663, tile(2450, 3219), 5115),
    (19671, tile(3292, 3676), 5116),
    (19205, tile(2316, 3524), 5089),
    (19205, tile(2587, 2883), 5088),
    (19205, tile(2322, 3593), 5086),
    (19205, tile(2707, 3776), 5087),
    (28935, tile(2504, 2824), 7039),
    (MARASAMAW, tile(2965, 2932), JADINKO),
];

pub(crate) fn scenery() -> impl Iterator<Item = (u16, Position)> {
    SITES.iter().map(|&(id, p, _)| (id, p)).chain([
        (PURO_ENTER, tile(3160, 3296)),
        (PURO_EXIT, tile(2592, 4320)),
    ])
}

pub(crate) fn spawns() -> impl Iterator<Item = (u16, Position)> {
    // The distributor supplies the wild implings, but no Puro-Puro population.
    [
        (5083, tile(2710, 3779)),
        (5084, tile(2723, 3761)),
        (JADINKO, tile(2967, 2932)),
    ]
    .into_iter()
    .chain(
        [
            (2592, 4318),
            (2588, 4317),
            (2594, 4323),
            (2595, 4316),
            (2585, 4322),
            (2598, 4325),
            (2586, 4311),
            (2580, 4313),
            (2604, 4327),
            (2576, 4336),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (x, y))| (6055 + i as u16, tile(x, y))),
    )
}
