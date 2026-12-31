//! Native Hunter action labels. The marasamaw patch is a native extension,
//! assigned separate ids so it doesn't replace any revision-530 definitions.
pub const MARASAMAW: u16 = 61000;
pub const JADINKO: u16 = 61001;
pub const VINE: u16 = 61002;
pub const PURO_ENTER: u16 = 24991;
pub const PURO_EXIT: u16 = 25014;
pub const MATTHIAS: u16 = 5093;
pub const ELNOCK: u16 = 6070;

pub const IMPLINGS: [&str; 10] = [
    "Baby impling",
    "Young impling",
    "Gourmet impling",
    "Earth impling",
    "Essence impling",
    "Eclectic impling",
    "Nature impling",
    "Magpie impling",
    "Ninja impling",
    "Dragon impling",
];

pub fn impling(id: u16) -> Option<usize> {
    match id {
        1028..=1035 => Some((id - 1028).into()),
        6053..=6064 => Some(if id < 6055 {
            (id - 6045).into()
        } else {
            (id - 6055).into()
        }),
        _ => None,
    }
}

pub fn npc_label(id: u16) -> Option<&'static str> {
    match id {
        MATTHIAS => Some("Matthias"),
        ELNOCK => Some("Elnock Inquisitor"),
        5109 => Some("Hunting shopkeeper"),
        5110 => Some("Aleck"),
        5083 => Some("Snowy knight"),
        5084 => Some("Sapphire glacialis"),
        7022 | 7023 => Some("Platypus"),
        JADINKO => Some("Common jadinko"),
        _ => impling(id).map(|i| IMPLINGS[i]),
    }
}

pub fn catchable(id: u16) -> bool {
    matches!(id,5082..=5085 | 5098..=5100) || impling(id).is_some()
}

pub fn filled_jar(id: u16) -> Option<u16> {
    match id {
        10014..=10020 if id % 2 == 0 => Some(10012),
        11238..=11256 if id % 2 == 0 => Some(11260),
        _ => None,
    }
}

pub fn trap_label(id: u16) -> Option<(&'static str, &'static str)> {
    Some(match id {
        19175 => ("Bird snare", "Dismantle"),
        19187 => ("Box trap", "Dismantle"),
        19174 | 19192 => ("Collapsed trap", "Take"),
        19177..=19186 | 19189 => ("Full trap", "Check"),
        19205 | 28935 => ("Boulder", "Set-trap"),
        19206 | 28937 => ("Deadfall", "Dismantle"),
        19208..=19214 | 28940 => ("Full deadfall", "Check"),
        19216..=19218 | 28941 => ("Collapsed deadfall", "Clear"),
        19652 | 19663 | 19671 | 19679 => ("Young tree", "Set-trap"),
        19650 | 19662 | 19670 | 19678 => ("Net trap", "Dismantle"),
        19654 | 19659 | 19667 | 19675 => ("Full net", "Check"),
        19651 | 19665 | 19673 | 19681 => ("Collapsed net", "Take"),
        MARASAMAW => ("Marasamaw plant", "Set-trap"),
        61003 => ("Marasamaw trap", "Dismantle"),
        61004 => ("Closed marasamaw", "Check"),
        61005 => ("Wilted marasamaw", "Clear"),
        PURO_ENTER => ("Crop circle", "Enter"),
        PURO_EXIT => ("Puro-Puro portal", "Leave"),
        _ => return None,
    })
}
