//! Native scenery IDs. Floors are non-clickable markers at room centres.
pub const ENTRANCE: u16 = 61100;
pub const PORTAL: u16 = 61101;
pub const PLOT: u16 = 61102;
pub const CHAIR_SPACE: u16 = 61103;
pub const BENCH_SPACE: u16 = 61104;
pub const ALTAR_SPACE: u16 = 61105;
pub const PORTAL_SPACE: u16 = 61106;
pub const CRUDE_CHAIR: u16 = 61107;
pub const WOODEN_CHAIR: u16 = 61108;
pub const OAK_CHAIR: u16 = 61109;
pub const BENCH: u16 = 61110;
pub const ALTAR: u16 = 61111;
pub const GARDEN: u16 = 61112;
pub const PARLOUR: u16 = 61113;
pub const WORKSHOP: u16 = 61114;
pub const CHAPEL: u16 = 61115;
pub const WIDTH: u16 = 7;

pub fn private_region(x: u16, y: u16) -> bool {
    (8192..16384).contains(&x) && (14336..16384).contains(&y)
}
pub fn label(id: u16) -> Option<(&'static str, &'static str)> {
    Some(match id {
        ENTRANCE => ("House portal", "Enter"),
        PORTAL => ("Garden portal", "Use"),
        PLOT => ("Empty room plot", "Build"),
        CHAIR_SPACE => ("Chair space", "Build"),
        BENCH_SPACE => ("Workbench space", "Build"),
        ALTAR_SPACE => ("Altar space", "Build"),
        PORTAL_SPACE => ("Portal space", "Build"),
        CRUDE_CHAIR => ("Crude wooden chair", "Rest"),
        WOODEN_CHAIR => ("Wooden chair", "Rest"),
        OAK_CHAIR => ("Oak chair", "Rest"),
        BENCH => ("Wooden workbench", "Make flatpack"),
        ALTAR => ("Oak altar", "Pray"),
        _ => return None,
    })
}
pub fn item(id: u16) -> Option<&'static str> {
    Some(match id {
        8794 => "Saw",
        2347 => "Hammer",
        960 => "Plank",
        1539 => "Steel nails",
        8778 => "Oak plank",
        8496 => "Crude wooden chair",
        8498 => "Wooden chair",
        8502 => "Oak chair",
        _ => return None,
    })
}
