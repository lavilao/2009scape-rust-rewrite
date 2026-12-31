use super::*;

const OAK: u16 = 8778;
const SAW: u16 = 8794;
type Result<T> = std::result::Result<T, &'static str>;

// Hold the original pack until all ingredients AND any output fit. This
// also handles coins or nails sharing a slot in an otherwise full pack.
fn exchange(p: &mut Player, payment: &[(u16, u32)], outputs: &[(u16, u32)]) -> Result<()> {
    if payment.iter().any(|&(id, n)| pack_count(p, id) < n) {
        return Err("You don't have the required coins or materials.");
    }
    let original = p.inventory.clone();
    for &(id, n) in payment {
        remove_items(p, id, n);
    }
    for &(id, n) in outputs {
        let (times, amount) = if Player::stackable(id) {
            (1, n)
        } else {
            (n, 1)
        };
        if pack_count(p, id).checked_add(n).is_none() || !(0..times).all(|_| p.add_item(id, amount))
        {
            p.inventory = original;
            return Err("Make room in your backpack first.");
        }
    }
    Ok(())
}

fn level(p: &Player, minimum: u8) -> Result<()> {
    if p.skills.levels()[skill_id::CONSTRUCTION] < minimum {
        Err("Your Construction level is too low.")
    } else {
        Ok(())
    }
}
fn room(p: &mut Player, i: usize, choice: u8) -> Result<()> {
    let (room, req, price) = match choice {
        0 => (Room::Parlour, 1, 1000),
        1 => (Room::Garden, 1, 1000),
        2 => (Room::Workshop, 15, 10000),
        3 => (Room::Chapel, 45, 50000),
        _ => return Err("Choose a room."),
    };
    level(p, req)?;
    exchange(p, &[(ITEM_COINS, price)], &[])?;
    p.house.as_mut().unwrap().rooms[i] = Some(Cell {
        room,
        furniture: None,
    });
    Ok(())
}

fn furniture(p: &mut Player, room: Room, choice: u8, flatpack: bool) -> Result<(Furniture, f64)> {
    use Furniture::*;
    let (item, req, material, count, xp, pack) = match (room, choice) {
        (Room::Parlour, 0) => (CrudeChair, 1, ITEM_PLANK, 2, 58., Some(8496)),
        (Room::Parlour, 1) => (WoodenChair, 8, ITEM_PLANK, 3, 87., Some(8498)),
        (Room::Parlour, 2) => (OakChair, 19, OAK, 2, 120., Some(8502)),
        (Room::Workshop, 0) => (Workbench, 17, ITEM_PLANK, 5, 145., None),
        (Room::Chapel, 0) => (OakAltar, 45, OAK, 4, 240., None),
        (Room::Garden, 0) => (Portal, 1, ITEM_COINS, 1000, 0., None),
        _ => return Err("Choose a piece of furniture."),
    };
    level(p, req)?;
    if let Some(id) = pack.filter(|&id| !flatpack && pack_count(p, id) > 0) {
        remove_items(p, id, 1);
        return Ok((item, 0.));
    }
    if material != ITEM_COINS && (pack_count(p, SAW) == 0 || pack_count(p, ITEM_HAMMER) == 0) {
        return Err("Bring a hammer and saw.");
    }
    let mut costs = vec![(material, count)];
    if material == ITEM_PLANK {
        costs.push((ITEM_STEEL_NAILS, count));
    }
    let output = if flatpack {
        vec![(pack.ok_or("You can't make a flatpack of that.")?, 1)]
    } else {
        vec![]
    };
    exchange(p, &costs, &output)?;
    Ok((item, xp))
}

impl WorldState {
    pub(in crate::world) fn house_choice(&mut self, name: &str, index: u16, page: u8, choice: u8) {
        if let Some(user) = self.players.get_mut(name) {
            user.dialogue = None;
        } else {
            return;
        }
        if let Err(line) = self.house_decision(name, usize::from(index), page, choice) {
            self.message(name, line);
        }
    }
    fn house_decision(&mut self, name: &str, i: usize, page: u8, choice: u8) -> Result<()> {
        let p = self.players.get_mut(name).unwrap();
        if matches!(page, ENTRY | SUPPLIES) {
            if p.tutorial_step.is_some()
                || !PORTALS.get(i).is_some_and(|&pos| near(p.position, pos))
            {
                return Err("Move next to the house portal.");
            }
            match (page, choice) {
                (ENTRY, 0) if p.house.is_none() => {
                    exchange(p, &[(ITEM_COINS, 1000)], &[])?;
                    let mut house = House::default();
                    house.rooms[CENTRE] = Some(Cell {
                        room: Room::Garden,
                        furniture: Some(Furniture::Portal),
                    });
                    p.house = Some(house);
                    self.send_item_panels(name);
                    self.message(
                        name,
                        "You own a house! Click the portal to enter in building mode.",
                    );
                }
                (ENTRY, 1) => self.house_menu(
                    name,
                    i,
                    SUPPLIES,
                    "Construction supplies. Ordinary planks need one steel nail each.",
                    &[
                        "Hammer and saw (200 coins)",
                        "5 planks and 5 steel nails (500 coins)",
                        "5 oak planks (1,250 coins)",
                    ],
                ),
                (ENTRY, 0 | 2) if p.house.is_some() => self.enter_house(name, choice == 2),
                (SUPPLIES, 0..=2) => {
                    let (price, items): (_, &[(u16, u32)]) = match choice {
                        0 => (200, &[(ITEM_HAMMER, 1), (SAW, 1)]),
                        1 => (500, &[(ITEM_PLANK, 5), (ITEM_STEEL_NAILS, 5)]),
                        _ => (1250, &[(OAK, 5)]),
                    };
                    exchange(p, &[(ITEM_COINS, price)], items)?;
                    self.send_item_panels(name);
                    self.message(name, "You buy construction supplies.");
                }
                _ => {}
            }
            return Ok(());
        }
        let map = inside(p).ok_or("Enter your house first.")?;
        let v = map.visit;
        if page == OPTIONS {
            match choice {
                0 => {
                    p.house_visit.as_mut().unwrap().building = !v.building;
                    self.house_scene(name);
                    self.message(
                        name,
                        if v.building {
                            "Building mode off."
                        } else {
                            "Building mode on."
                        },
                    );
                }
                1 => self.leave_house(name),
                _ => {}
            }
            return Ok(());
        }
        let cell = *map.house.rooms.get(i).ok_or("Choose a valid room.")?;
        if page == BUILD {
            if !v.building
                || cell.is_some()
                || !v
                    .sign(map.house, i)
                    .is_some_and(|sign| near(p.position, sign))
            {
                return Err("Stand beside an empty room plot in building mode.");
            }
            room(p, i, choice)?;
            let built = p.house.as_ref().unwrap().rooms[i].unwrap();
            self.message(
                name,
                &format!("You build a {}.", title(built.room).to_lowercase()),
            );
        } else {
            let cell = cell.ok_or("Build a room first.")?;
            if !near(p.position, v.hotspot(i)) {
                return Err("Move next to the furniture.");
            }
            let mut xp = 0.;
            match (page, v.building, cell.furniture) {
                (INSTALL, true, None) => {
                    let (built, reward) = furniture(p, cell.room, choice, false)?;
                    p.house.as_mut().unwrap().rooms[i]
                        .as_mut()
                        .unwrap()
                        .furniture = Some(built);
                    xp = reward;
                    self.message(name, "You finish building the furniture.");
                }
                (REMOVE, true, Some(item)) if choice == 0 && item != Furniture::Portal => {
                    p.house.as_mut().unwrap().rooms[i]
                        .as_mut()
                        .unwrap()
                        .furniture = None;
                    self.message(name, "You remove the furniture.");
                }
                (WORK, false, Some(Furniture::Workbench)) => {
                    xp = furniture(p, Room::Parlour, choice, true)?.1;
                    self.message(name, "You make a furniture flatpack.");
                }
                (OFFER, false, Some(Furniture::OakAltar)) => match choice {
                    0 => {
                        p.prayer_points = p.skills.levels()[skill_id::PRAYER];
                        self.message(name, "You restore your Prayer points.");
                    }
                    1 | 2 => {
                        let (bone, reward) = if choice == 1 { (526, 4.5) } else { (532, 15.) };
                        exchange(p, &[(bone, 1)], &[])?;
                        self.award_xp(name, skill_id::PRAYER, reward * 1.5);
                        self.message(name, "You offer the bones at the altar.");
                    }
                    _ => return Ok(()),
                },
                _ => return Ok(()),
            }
            if xp > 0. {
                self.award_xp(name, skill_id::CONSTRUCTION, xp);
            }
        }
        self.send_item_panels(name);
        self.house_scene(name);
        Ok(())
    }
}
