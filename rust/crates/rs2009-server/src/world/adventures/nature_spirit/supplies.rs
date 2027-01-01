//! Native CHECK maps read/cast/fill; validated scenery menus map item-on-object.
use super::*;
fn grown(id: u16) -> Option<(u16, u16)> {
    match id {
        3509 => Some((3508, 2970)),
        3511 => Some((3510, 2972)),
        3513 => Some((3512, 2974)),
        _ => None,
    }
}
impl WorldState {
    pub(in crate::world) fn nature_spirit_object(
        &mut self,
        user: &str,
        id: u16,
        pos: Position,
    ) -> bool {
        let base = grown(id).map_or(id, |v| v.0);
        if !sites(true).any(|s| s == (base, pos))
            || !self
                .objects
                .iter()
                .any(|o| o.obj_id == id && o.position == pos && o.ready())
        {
            return false;
        }
        let Some(p) = self.players.get(user) else {
            return false;
        };
        // The native furnace is shared with tutorial bronze smelting.
        if id == 11009
            && (p.tutorial_step.is_some()
                || p.inventory_count(442) == 0 && p.inventory_count(2355) == 0)
        {
            return false;
        }
        if self.approach_interaction(
            user,
            pos,
            crate::player::Interaction::Object(pos.x, pos.y),
            None,
        ) {
            return true;
        }
        if !near(&self.players[user], pos, 1) {
            return true;
        }
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        match id {
            62300=>{
                if !p.owns(2966) {
                    // The bowl pickup exposes a mirror. A repeat click recovers
                    // a dropped mirror without manufacturing extra bowls.
                    let give=if p.owns(2964) {vec![(2966,1)]} else {vec![(2964,1),(2966,1)]};
                    if self.nature_spirit_exchange(user,&[],&give) {
                        self.message(user,"You lift the washing bowl and find a mirror underneath.");
                    }
                } else {self.message(user,"You already have the mirror; withdraw it if it is in your bank.");}
            }
            3517=>{
                if !p.owns(2967) && stage<=25 {
                    if self.nature_spirit_exchange(user,&[],&[(2967,1)]) {
                        self.message(user,"In a knot in the tree you find a little tome marked 'Tarlock - journal'.");
                    }
                } else {self.message(user,"There is nothing else you need in the knot.");}
            }
            3516=>{
                if stage<55 {self.message(user,"A shifting apparition waits outside the grotto. Speak to Filliman.");}
                else {self.nature_spirit_move(user,Position{x:3442,y:9734,plane:if stage<60 {0} else {1}},"You enter Filliman's grotto.");}
            }
            3520 if stage==55=>self.nature_spirit_menu(user,u16::MAX,200,"Filliman Tarlock","I must complete the transformation now. Stand and watch the show!",&["Watch the transformation.","Leave."]),
            3527=>self.nature_spirit_menu(user,u16::MAX,201,"Nature stone","A nature symbol is scratched into the stone.",&["Offer a Mort Myre fungus.","Leave."]),
            3529=>self.nature_spirit_menu(user,u16::MAX,202,"Spirit stone","A spirit symbol is scratched into the stone.",&["Offer the used bloom spell.","Leave."]),
            3528=>self.message(user,"A faith symbol marks this stone. Stand exactly here (3440,3335) when asking Filliman to perform the ritual."),
            3521=>self.nature_spirit_menu(user,u16::MAX,203,"Altar of nature","The grotto waters can bless a replacement sickle. You can also pray here.",&["Dip a silver sickle.","Leave.","Pray at the altar."]),
            3525|3526=>self.nature_spirit_move(user,tile(3439,3337),"You leave the grotto."),
            3506=>{
                if stage<10 {self.message(user,"Ulizius says the swamp is too dangerous. Agree to Drezel's search first.");}
                else {
                    let y=if p.position.y>=3457 {3456} else {3458};
                    self.nature_spirit_move(user,tile(3444,y),"You pass through the swamp gate.");
                }
            }
            3508|3510|3512=>self.message(user,"Cast bloom beside the plant with the druidic scroll or, after learning to fight ghasts, your blessed sickle."),
            3509|3511|3513=>{
                let (base,item)=grown(id).unwrap();
                if self.nature_spirit_exchange(user,&[],&[(item,1)]) {
                    if let Some(o)=self.objects.iter_mut().find(|o|o.obj_id==id && o.position==pos && o.ready()) {
                        o.obj_id=base;let view=o.view();
                        self.broadcast(&packets::encode_object_update(&view));
                    }
                }
            }
            2100=>self.nature_spirit_mine(user,pos),
            11009=>self.nature_spirit_menu(user,u16::MAX,204,"Furnace","Smelt one silver ore (20 Smithing), or cast one silver bar into a sickle using a mould (18 Crafting).",&["Smelt silver ore.","Leave.","Cast a silver sickle.","Gold and perfect jewellery.","Smelt ordinary ores."]),
            _=>{}
        }
        true
    }
    pub(super) fn nature_spirit_object_reply(&mut self, user: &str, node: u8, choice: u8) {
        let (id, plane) = match node {
            200 => (3520, 0),
            201 => (3527, 0),
            202 => (3529, 0),
            203 => (3521, 1),
            204 => (11009, 0),
            _ => return,
        };
        let Some((s, _)) = q::OBJECTS.iter().find(|(s, z)| s.id == id && *z == plane) else {
            return;
        };
        let pos = Position {
            x: s.x,
            y: s.y,
            plane,
        };
        let p = &self.players[user];
        if !near(p, pos, 1)
            || !self
                .objects
                .iter()
                .any(|o| o.obj_id == id && o.position == pos && o.ready())
        {
            return;
        }
        let stage = p.stage(q::ID);
        match (node, choice) {
            (200, 0) if stage == 55 => {
                self.play_sequence(user, 812);
                self.nature_spirit_stage(user, 60);
                let pos = Position {
                    plane: 1,
                    ..self.players[user].position
                };
                self.nature_spirit_move(
                    user,
                    pos,
                    "Filliman becomes a nature spirit, transforming the grotto around you.",
                );
            }
            (201, 0) if matches!(stage, 45 | 50) && !p.nature_spirit.fungus_placed => {
                if self.nature_spirit_exchange(user, &[(2970, 1)], &[]) {
                    self.players
                        .get_mut(user)
                        .unwrap()
                        .nature_spirit
                        .fungus_placed = true;
                    self.message(user, "The nature stone absorbs the fungus.");
                }
            }
            (202, 0) if matches!(stage, 45 | 50) && !p.nature_spirit.card_placed => {
                if self.nature_spirit_exchange(user, &[(2969, 1)], &[]) {
                    self.players
                        .get_mut(user)
                        .unwrap()
                        .nature_spirit
                        .card_placed = true;
                    self.message(
                        user,
                        "The spirit stone absorbs the used spell, freely given by Filliman.",
                    );
                }
            }
            (203, 0) if stage >= 70 => {
                self.nature_spirit_exchange(user, &[(2961, 1)], &[(2963, 1)]);
            }
            (203, 2) if stage >= 60 => {
                let p = self.players.get_mut(user).unwrap();
                p.prayer_points = p.skills.levels()[packets::skill_id::PRAYER];
                self.play_sequence(user, 645);
                self.send_item_panels(user);
                self.message(user, "You recharge your Prayer points at the altar.");
            }
            (204, 3) => {
                if !self.family_furnace(user) {
                    self.message(
                        user,
                        "Bring gold ore or perfect gold bars for these operations.",
                    );
                }
            }
            (204, 4) => {
                if let Some(message) =
                    crate::world::smelt_backpack(self.players.get_mut(user).unwrap())
                {
                    self.message(user, &message);
                    self.send_item_panels(user);
                    self.award_xp(user, packets::skill_id::SMITHING, 6.5);
                } else {
                    self.message(user, "You have no eligible ordinary ores to smelt.");
                }
            }
            (204, 0) => self.nature_spirit_smelt(user),
            (204, 2) => {
                self.nature_spirit_cast_sickle(user);
            }
            _ => {}
        }
    }
    /// CHECK maps the three source item actions; recognize id/action before
    /// guards so unrelated and Tutorial Island item actions keep their dispatch.
    pub(in crate::world) fn nature_spirit_item(
        &mut self,
        user: &str,
        slot: u8,
        action: u8,
    ) -> bool {
        let Some(s) = self
            .players
            .get(user)
            .and_then(|p| p.inventory.get(slot as usize))
        else {
            return false;
        };
        let id = s.id;
        if action != packets::item_action::CHECK || !matches!(id, 2967 | 2968 | 2963 | 2957 | 2958)
        {
            return false;
        }
        let p = &self.players[user];
        if p.tutorial_step.is_some() || p.current_hp <= 0 || s.amount == 0 {
            return true;
        }
        self.players.get_mut(user).unwrap().dialogue = None;
        match id {
            2967=>self.message(user,"The journal describes a nature spirit: 'Something from nature', 'something with faith' and 'something of the spirit-to-become freely given'. Arrange them on the three stones, with faith to the south."),
            2968=>{self.nature_spirit_bloom(user,true);}
            2963=>{self.nature_spirit_bloom(user,false);}
            2957|2958=>self.nature_spirit_fill(user,id),
            _=>{}
        }
        true
    }
    fn nature_spirit_bloom(&mut self, user: &str, scroll: bool) -> bool {
        let p = &self.players[user];
        let stage = p.stage(q::ID);
        let held = if scroll {
            p.inventory_count(2968) > 0
        } else {
            p.count_item(2963) > 0
        };
        if !held
            || !combat::in_swamp(p.position)
            || !near(p, p.position, 0)
            || scroll && !(40..=50).contains(&stage)
            || !scroll && stage < 75
        {
            self.message(user,"You must be blessed and stand in Mort Myre. The sickle can cast bloom once the nature spirit has given you a pouch.");
            return false;
        }
        if p.prayer_points == 0 {
            self.message(user, "You do not have enough Prayer points.");
            return false;
        }
        let pos = p.position;
        let targets: Vec<_> = self
            .objects
            .iter()
            .enumerate()
            .filter(|(_, o)| {
                o.ready()
                    && matches!(o.obj_id, 3508 | 3510 | 3512)
                    && o.position.plane == pos.plane
                    && chebyshev(&o.position, &pos) <= 2
                    && sites(true).any(|s| s == (o.obj_id, o.position))
            })
            .map(|(i, _)| i)
            .collect();
        // A failed cast still drains 1..3 Prayer, but keeps the scroll.
        let drain = rand::thread_rng().gen_range(1..=3);
        if !targets.is_empty()
            && scroll
            && !self.nature_spirit_exchange(user, &[(2968, 1)], &[(2969, 1)])
        {
            return false;
        }
        let p = self.players.get_mut(user).unwrap();
        p.prayer_points = p.prayer_points.saturating_sub(drain);
        self.play_sequence(user, 9021);
        for i in &targets {
            let o = &mut self.objects[*i];
            o.obj_id += 1;
            let view = o.view();
            self.broadcast(&packets::encode_object_update(&view));
        }
        self.send_item_panels(user);
        self.message(
            user,
            if targets.is_empty() {
                "Nothing nearby responds to the bloom spell."
            } else {
                "Life blooms from the rotting swamp plants. Pick the harvest."
            },
        );
        !targets.is_empty()
    }
    fn nature_spirit_fill(&mut self, user: &str, pouch: u16) {
        let p = &self.players[user];
        if p.stage(q::ID) < 75 || p.inventory_count(pouch) == 0 {
            self.message(user, "You do not know how to fill the pouch yet.");
            return;
        }
        let Some((item, charges)) = [(2974, 9), (2972, 6), (2970, 3)]
            .into_iter()
            .find(|&(id, _)| p.inventory_count(id) >= 3)
        else {
            self.message(
                user,
                "You need three pears, three stems or three fungi to fill the pouch.",
            );
            return;
        };
        let mut take = vec![(item, 3)];
        if pouch == 2957 {
            take.push((2957, 1));
        }
        if self.nature_spirit_exchange(user, &take, &[(2958, charges)]) {
            self.message(user, "You fill the druid pouch with nature's harvest.");
        }
    }
    /// Supports only source silver-bar + mould, leaving tutorial recipes alone.
    pub(in crate::world) fn nature_spirit_items(&mut self, user: &str, a: u16, b: u16) -> bool {
        if (a.min(b), a.max(b)) != (2355, 2976) {
            return false;
        }
        let Some(p) = self.players.get(user) else {
            return false;
        };
        if p.tutorial_step.is_some() {
            return false;
        }
        if p.current_hp <= 0 {
            return true;
        }
        if p.inventory_count(a) == 0 || p.inventory_count(b) == 0 {
            return true;
        }
        self.nature_spirit_cast_sickle(user);
        true
    }
    fn nature_spirit_cast_sickle(&mut self, user: &str) -> bool {
        let p = &self.players[user];
        if !near(p, p.position, 0) {
            return false;
        }
        if !self.objects.iter().any(|o| {
            o.obj_id == crate::world::OBJECT_FURNACE && o.ready() && near(p, o.position, 1)
        }) {
            self.message(user, "Stand beside a furnace to cast the silver sickle.");
            return false;
        }
        if p.skills.levels()[packets::skill_id::CRAFTING] < 18 {
            self.message(user, "You need level 18 Crafting.");
            return false;
        }
        if p.inventory_count(2976) == 0 {
            self.message(user, "You need a sickle mould in your pack.");
            return false;
        }
        if self.nature_spirit_exchange(user, &[(2355, 1)], &[(2961, 1)]) {
            self.award_xp(user, packets::skill_id::CRAFTING, 50.0);
            true
        } else {
            false
        }
    }
    fn nature_spirit_smelt(&mut self, user: &str) {
        if self.players[user].skills.levels()[packets::skill_id::SMITHING] < 20 {
            self.message(user, "You need level 20 Smithing to smelt silver.");
            return;
        }
        if self.nature_spirit_exchange(user, &[(442, 1)], &[(2355, 1)]) {
            self.award_xp(user, packets::skill_id::SMITHING, 13.7);
        }
    }
    fn nature_spirit_mine(&mut self, user: &str, pos: Position) {
        let p = &self.players[user];
        if p.skills.levels()[packets::skill_id::MINING] < 20 {
            self.message(user, "You need level 20 Mining to mine silver.");
            return;
        }
        let picks = [
            (1265, 1),
            (1267, 1),
            (1269, 6),
            (1273, 21),
            (1271, 31),
            (1275, 41),
            (15259, 61),
        ];
        if !picks.into_iter().any(|(id, level)| {
            p.count_item(id) > 0 && p.skills.levels()[packets::skill_id::MINING] >= level
        }) {
            self.message(user, "You need a pickaxe you can use.");
            return;
        }
        if self.nature_spirit_exchange(user, &[], &[(442, 1)]) {
            if let Some(o) = self
                .objects
                .iter_mut()
                .find(|o| o.obj_id == 2100 && o.position == pos && o.ready())
            {
                o.respawn_at = Some(self.tick_count + 30);
                let view = o.view();
                self.broadcast(&packets::encode_object_update(&view));
            }
            self.award_xp(user, packets::skill_id::MINING, 40.0);
        }
    }
}
