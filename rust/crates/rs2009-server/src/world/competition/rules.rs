//! Private boards use their own HP. No world health or equipment is at risk.
use super::*;
pub(super) enum Outcome {
    Continue,
    Win(usize),
    Loss,
    Draw,
}
use Outcome::*;
#[derive(Clone, Copy)]
pub(super) enum Rules {
    Pest {
        portals: [u8; 4],
        knight: u8,
    },
    Assault {
        role: usize,
        wave: u8,
        health: u8,
        call: u8,
    },
    Castle {
        steps: [u8; 2],
        walls: [bool; 2],
        shots: [bool; 2],
    },
    Fight {
        hp: [u8; 2],
        guard: [bool; 2],
        heal: [bool; 2],
        mode: u8,
    },
    Bounty {
        hp: [u8; 2],
        marked: [bool; 2],
    },
    Fist {
        charge: [u8; 2],
        hp: u8,
        hunted: usize,
        round: u8,
        cover: bool,
    },
}
const CALLS: [&[&str]; 4] = [
    &["Slash fighter", "Crush ranger", "Stab queen"],
    &["Set worm bait", "Set tofu bait", "Set meat bait"],
    &["Poison with worms", "Poison with tofu", "Poison with meat"],
    &[
        "Collect red eggs",
        "Collect green eggs",
        "Collect blue eggs",
    ],
];
pub(super) const ROLES: [&str; 4] = ["Attacker", "Defender", "Healer", "Collector"];
impl Rules {
    pub(super) fn new(game: Game, mode: u8) -> Self {
        match game {
            Pest => Self::Pest {
                portals: [2; 4],
                knight: 6,
            },
            Assault => Self::Assault {
                role: mode as usize,
                wave: 1,
                health: 3,
                call: rand::thread_rng().gen_range(0..3),
            },
            Castle => Self::Castle {
                steps: [0; 2],
                walls: [false; 2],
                shots: [true; 2],
            },
            Clan | Duel => Self::Fight {
                hp: [8; 2],
                guard: [false; 2],
                heal: [true; 2],
                mode,
            },
            Bounty => Self::Bounty {
                hp: [8; 2],
                marked: [false; 2],
            },
            Fist => Self::Fist {
                charge: [0; 2],
                hp: 6,
                hunted: 0,
                round: 0,
                cover: false,
            },
        }
    }
    pub(super) fn view(self, i: usize) -> (String, Vec<&'static str>) {
        let j = 1 - i;
        match self {
            Self::Pest {
                portals: [a, b, c, d],
                knight,
            } => (
                format!("Void knight {knight} HP. Portals: {a} / {b} / {c} / {d}"),
                vec![
                    "Strike west",
                    "Strike east",
                    "Strike south-west",
                    "Strike south-east",
                    "Repair knight (+4)",
                ],
            ),
            Self::Assault {
                role,
                wave,
                health,
                call,
            } => (
                format!(
                    "Wave {wave}/5 | HP {health} | Call: {}",
                    CALLS[role][call as usize]
                ),
                CALLS[role].to_vec(),
            ),
            Self::Castle {
                steps,
                walls,
                shots,
            } => {
                let action = if walls[j] {
                    "Break their barricade"
                } else {
                    match steps[i] {
                        0 => "Cross the bridge",
                        1 => "Steal their flag",
                        2 => "Carry flag over bridge",
                        _ => "Capture at home",
                    }
                };
                let mut options = vec![action, "Build a barricade"];
                if shots[i] {
                    options.push("Fire catapult (reset enemy)");
                }
                (
                    format!("Flag route: you {}/4, them {}/4", steps[i], steps[j]),
                    options,
                )
            }
            Self::Fight {
                hp,
                guard,
                heal,
                mode,
            } => {
                let mut options = vec!["Melee (2)", "Guard next hit"];
                if mode != 1 {
                    options.extend(["Ranged (1, ignores guard)", "Magic (3, blocked by guard)"]);
                }
                if mode == 0 && heal[i] {
                    options.push("Eat once (+3 HP)");
                }
                (
                    format!(
                        "HP: you {}, rival {}. Guard: {} / {}",
                        hp[i], hp[j], guard[i], guard[j]
                    ),
                    options,
                )
            }
            Self::Bounty { hp, marked } => (
                format!("HP: you {}, target {}. Marked: {}", hp[i], hp[j], marked[i]),
                vec![
                    "Strike target (2)",
                    "Track target for ambush",
                    "Ambush marked target (5)",
                ],
            ),
            Self::Fist {
                charge,
                hp,
                hunted,
                round,
                ..
            } => {
                let options = if i == hunted {
                    vec!["Charge at centre (+3)", "Hide and charge (+1)"]
                } else {
                    vec!["Cast at centre (3)", "Search cover (2)"]
                };
                (
                    format!(
                        "{} HP {hp}. Charges {} / {}. Turn {}/4",
                        if i == hunted { "Hunted" } else { "Hunter" },
                        charge[i],
                        charge[j],
                        round + 1
                    ),
                    options,
                )
            }
        }
    }
    pub(super) fn play(&mut self, turn: &mut usize, action: usize) -> Outcome {
        let i = *turn;
        let j = 1 - i;
        if action >= self.view(i).1.len() {
            return Continue;
        }
        match self {
            Self::Pest { portals, knight } => {
                if action == 4 {
                    *knight = (*knight + 4).min(6);
                } else {
                    portals[action] = portals[action].saturating_sub(1);
                }
                if *portals == [0; 4] {
                    return Win(0);
                }
                *knight -= 1;
                if *knight == 0 {
                    return Loss;
                }
                return Continue;
            }
            Self::Assault {
                wave, health, call, ..
            } => {
                if action == usize::from(*call) {
                    if *wave == 5 {
                        return Win(0);
                    }
                    *wave += 1;
                } else {
                    *health -= 1;
                    if *health == 0 {
                        return Loss;
                    }
                }
                *call = rand::thread_rng().gen_range(0..3);
                return Continue;
            }
            Self::Castle {
                steps,
                walls,
                shots,
            } => match action {
                0 => {
                    if walls[j] {
                        walls[j] = false;
                    } else {
                        steps[i] += 1;
                    }
                    if steps[i] >= 4 {
                        return Win(i);
                    }
                }
                1 => walls[i] = true,
                _ => {
                    shots[i] = false;
                    steps[j] = 0;
                }
            },
            Self::Fight {
                hp, guard, heal, ..
            } => match action {
                1 => guard[i] = true,
                4 => {
                    heal[i] = false;
                    hp[i] = (hp[i] + 3).min(8);
                }
                _ => {
                    let blocked = std::mem::take(&mut guard[j]);
                    let damage = match action {
                        2 => 1,
                        3 if blocked => 0,
                        3 => 3,
                        _ if blocked => 1,
                        _ => 2,
                    };
                    hp[j] = hp[j].saturating_sub(damage);
                    if hp[j] == 0 {
                        return Win(i);
                    }
                }
            },
            Self::Bounty { hp, marked } => {
                let damage = match action {
                    0 => 2,
                    1 => {
                        marked[i] = true;
                        0
                    }
                    _ if std::mem::take(&mut marked[i]) => 5,
                    _ => 0,
                };
                hp[j] = hp[j].saturating_sub(damage);
                if hp[j] == 0 {
                    return Win(i);
                }
            }
            Self::Fist {
                charge,
                hp,
                hunted,
                round,
                cover,
            } => {
                if i == *hunted {
                    *cover = action == 1;
                    charge[i] += if *cover { 1 } else { 3 };
                } else {
                    let damage = match (action, *cover) {
                        (0, false) => 3,
                        (1, true) => 2,
                        _ => 0,
                    };
                    *hp = hp.saturating_sub(damage);
                    *round += 1;
                    if *hp == 0 || *round == 4 {
                        if *hunted == 1 {
                            return match charge[0].cmp(&charge[1]) {
                                std::cmp::Ordering::Greater => Win(0),
                                std::cmp::Ordering::Less => Win(1),
                                _ => Draw,
                            };
                        }
                        *hunted = 1;
                        *turn = 1;
                        *hp = 6;
                        *round = 0;
                        *cover = false;
                        return Continue;
                    }
                }
            }
        }
        *turn = j;
        Continue
    }
}
