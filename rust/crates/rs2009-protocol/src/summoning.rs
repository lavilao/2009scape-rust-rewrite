//! Shared inventory actions and labels for Summoning (#76).
pub const OBELISK: u16 = 28716;
pub const POUCH: u16 = 12155;
pub const SHARDS: u16 = 12183;
pub const GOLD: u16 = 12158;
pub const GREEN: u16 = 12159;
pub const CRIMSON: u16 = 12160;
pub const BLUE: u16 = 12163;

#[derive(Clone, Copy, Debug)]
pub struct Familiar {
    pub npc: u16,
    pub name: &'static str,
    pub pouch: u16,
    pub pouch_name: &'static str,
    pub scroll: u16,
    pub scroll_name: &'static str,
}

macro_rules! familiar {
    ($npc:literal, $name:literal, $pouch:literal, $scroll:literal, $effect:literal) => {
        Familiar {
            npc: $npc,
            name: $name,
            pouch: $pouch,
            pouch_name: concat!($name, " pouch"),
            scroll: $scroll,
            scroll_name: concat!($effect, " scroll"),
        }
    };
}

pub const WOLF: Familiar = familiar!(6829, "Spirit wolf", 12047, 12425, "Howl");
pub const FOWL: Familiar = familiar!(6825, "Dreadfowl", 12043, 12445, "Dreadfowl strike");
pub const SCORPION: Familiar = familiar!(6867, "Spirit scorpion", 12055, 12432, "Venom shot");
pub const MOUND: Familiar = familiar!(6871, "Compost mound", 12091, 12440, "Generate compost");
pub const MINOTAUR: Familiar = familiar!(6853, "Bronze minotaur", 12073, 12461, "Bronze bull rush");
pub const BIRD: Familiar = familiar!(6794, "Spirit terrorbird", 12007, 12441, "Tireless run");
pub const FAMILIARS: [Familiar; 6] = [WOLF, FOWL, SCORPION, MOUND, MINOTAUR, BIRD];
pub const KITTEN: u16 = 761;
pub const CAT: u16 = 768;
pub const PUPPY: u16 = 6962;
pub const DOG: u16 = 6895;

pub fn npc_label(id: u16) -> Option<&'static str> {
    Some(match id {
        KITTEN => "Kitten",
        CAT => "Cat",
        PUPPY => "Labrador puppy",
        DOG => "Labrador",
        _ => FAMILIARS.iter().find(|f| f.npc == id)?.name,
    })
}

pub fn item_label(id: u16) -> Option<&'static str> {
    Some(match id {
        POUCH => "Pouch",
        SHARDS => "Spirit shards",
        GOLD => "Gold charm",
        GREEN => "Green charm",
        CRIMSON => "Crimson charm",
        BLUE => "Blue charm",
        2859 => "Wolf bones",
        2138 => "Raw chicken",
        3095 => "Bronze claws",
        6032 => "Compost",
        _ => {
            let f = FAMILIARS.iter().find(|f| f.pouch == id || f.scroll == id)?;
            if id == f.pouch {
                f.pouch_name
            } else {
                f.scroll_name
            }
        }
    })
}

pub fn scroll(id: u16) -> bool {
    FAMILIARS.iter().any(|f| f.scroll == id)
}
pub fn action(id: u16) -> Option<&'static str> {
    if scroll(id) {
        Some("Cast")
    } else if (1555..=1560).contains(&id) || FAMILIARS.iter().any(|f| f.pouch == id) {
        Some("Summon")
    } else {
        None
    }
}
