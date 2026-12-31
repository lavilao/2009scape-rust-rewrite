use super::*;
impl WorldState {
    pub(in crate::world) fn heroes_object(&mut self, user: &str, id: u16, pos: Position) -> bool {
        if !sites(true).any(|s| s == (id, pos)) {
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
        let p = &self.players[user];
        if p.tutorial_step.is_some()
            || p.position.plane != pos.plane
            || chebyshev(&p.position, &pos) > 1
        {
            return true;
        }
        if matches!(id, 61508 | 61509) {
            if id == 61508 && p.quest_points < 32 {
                self.message(
                    user,
                    "You need 32 quest points to enter the Champions' Guild.",
                );
                return true;
            }
            self.teleport_player_plane(
                user,
                3191,
                3356,
                if id == 61508 { 1 } else { 0 },
                "You use the Champions' Guild stairs.",
            );
            return true;
        }
        let here = p.position;
        // All exits remain usable without quest flags, including migrated saves.
        let travel=match id {
            61538=>Some((3165,9618,"You descend to the H.A.M. hideout. Members may carry grimy harralander when pickpocketed.")),
            61539=>Some((3165,3252,"You climb out of the H.A.M. hideout.")),
            56=>Some((2840,3517,"You return through the ice cavern to White Wolf Mountain.")),
            669=>Some((2884,3396,"You climb out of Taverley dungeon.")),
            61504=>Some((3244,9781,"You descend into the Phoenix hideout.")),
            61505=>Some((3244,3381,"You leave the Phoenix hideout.")),
            61507=>Some((3045,3235,"You return to Port Sarim.")),
            61506=>{
                if self.heroes_entrana_allowed(user) {Some((2834,3334,"The monks sail you to Entrana."))}
                else {self.message(user,"The monks forbid weapons and armour on Entrana. Bank them first; ice gloves are permitted.");return true;}
            }
            2625=>Some((2903,3510,"You leave the Heroes' Guild.")),
            2624=>{
                if p.stage(q::ID)==STAGE_COMPLETE {Some((2900,3510,"Welcome to the Heroes' Guild."))}
                else {self.message(user,"Only heroes who have completed Heroes' Quest may enter.");return true;}
            }
            554=>Some((2884,9796,"You descend into Taverley dungeon. Follow the eastern passage south to the lava eels.")),
            _=>None,
        };
        if let Some((x, y, line)) = travel {
            self.teleport_player_plane(user, x, y, 0, line);
            return true;
        }
        let completed_ice_route = p.stage(q::ID) == STAGE_COMPLETE && matches!(id, 2634 | 55);
        if !active(p) && !completed_ice_route {
            self.message(user, "Speak to Achietties about Heroes' Quest first.");
            return true;
        }
        let state = p.heroes.clone();
        match id {
            2634=>{
                if p.skills.levels()[packets::skill_id::MINING]>=50 && [1265,1267,1269,1271,1273,1275,15259].iter().any(|id|p.count_item(*id)>0) {
                    self.players.get_mut(user).unwrap().heroes.rock_mined=true;
                    self.teleport_player_plane(user,if here.x<2839 {2840}else{2837},3517,0,"You mine through the rock slide. The ice cavern ladder is beyond it.");
                } else {self.message(user,"You need level 50 Mining and a pickaxe to clear the rock slide.");}
            }
            55 if state.rock_mined=>self.teleport_player_plane(user,2857,9957,0,"You follow the ice cavern tunnels to the Ice Queen. The ladder returns to the mountain."),
            2626 if state.grubor=>self.teleport_player_plane(user,2811,if here.y<=3168 {3169}else{3167},0,"You pass through the gang office door."),
            2627 if state.garv=>{
                self.players.get_mut(user).unwrap().heroes.mansion=true;
                self.teleport_player_plane(user,2774,if here.y<=3188 {3189}else{3187},0,"You pass Garv into the mansion as Hartigen.");
            }
            2628 if state.alfonse=>self.teleport_player_plane(user,2793,3191,0,"You enter Charlie's kitchen."),
            2629 if state.charlie=>{
                self.players.get_mut(user).unwrap().heroes.kitchen_wall=true;
                self.teleport_player_plane(user,2782,3196,0,"You push the hidden wall and follow the garden passage to the mansion side door.");
            }
            2622 if state.kitchen_wall && (state.side_door || carried(p,1586)>0)=>{
                self.players.get_mut(user).unwrap().heroes.side_door=true;
                self.teleport_player_plane(user,2780,3197,0,"The miscellaneous key opens the side door. You can shoot Grip from this room after luring him with his cupboard.");
            }
            2636 if state.mansion && state.grip_papers=>{
                self.players.get_mut(user).unwrap().heroes.cupboard=true;
                self.message(user,"Grip shouts: Stay out of my drinks cabinet! Return through the kitchen passage and use your ranged weapon from the side room.");
            }
            2621 if state.grip_defeated && (state.treasure_door || carried(p,1588)>0)=>{
                self.players.get_mut(user).unwrap().heroes.treasure_door=true;
                self.teleport_player_plane(user,2772,3200,0,"Grip's key ring opens the treasure room.");
            }
            2633 if state.treasure_door && state.grip_defeated=>{
                if !p.owns(1577) && p.stage(q::ID)<=5 && self.heroes_exchange(user,&[],&[(1577,2)]) {
                    self.heroes_stage(user,5);
                    self.message(user,"You find Pete's two candlesticks. Take one to Straven or Katrine for a master thieves' armband.");
                }
            }
            _=>self.message(user,"This route is locked. Follow the gang contacts, papers, disguise and key clues in your journal."),
        }
        true
    }
}
