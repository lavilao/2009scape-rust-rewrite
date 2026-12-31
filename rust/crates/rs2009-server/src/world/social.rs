//! Native social channels. The owner save holds the authoritative channel
//! configuration. Only occupied channels need an offline copy in memory.
use super::WorldState;
use rs2009_db::saves::{offline_social, Clan, Social};
use rs2009_protocol::social::{ClanView, SocialEvent, SocialView, MODES, OWNER, RANKS};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Channels {
    offline: HashMap<String, Social>,
    last: HashMap<String, SocialView>,
    kicked: HashMap<(String, String), u64>,
}

fn valid_name(s: &str) -> bool {
    (1..=24).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" _-".contains(&b))
}
fn rank(owner: &str, settings: &Social, clan: &Clan, name: &str) -> u8 {
    let key = name.to_ascii_lowercase();
    if key == owner {
        OWNER
    } else {
        clan.ranks
            .get(&key)
            .copied()
            .unwrap_or(u8::from(settings.friends.contains(&key)))
            .min(OWNER - 1)
    }
}
fn rank_number(s: &str) -> Option<u8> {
    RANKS
        .iter()
        .position(|r| r.eq_ignore_ascii_case(s))
        .map(|n| n as u8)
}
fn visible_to(s: &Social, viewer: &str) -> bool {
    !s.ignored.contains(viewer)
        && (s.privacy == 0 || (s.privacy == 1 && s.friends.contains(viewer)))
}
fn split_arg(s: &str) -> (&str, &str) {
    let (a, b) = s.split_once(' ').unwrap_or((s, ""));
    (a, b.trim())
}

impl WorldState {
    fn owner_settings(&self, owner: &str) -> Option<&Social> {
        if let Some(name) = self.resolve_player(owner) {
            Some(&self.players[&name].social)
        } else {
            self.social.offline.get(owner)
        }
    }

    fn load_channel(&mut self, owner: &str) -> bool {
        if self.owner_settings(owner).is_none() {
            if let Ok(Some(settings)) = offline_social(&self.db, owner) {
                if settings.owned.is_some() {
                    self.social.offline.insert(owner.into(), settings);
                }
            }
        }
        self.owner_settings(owner)
            .is_some_and(|s| s.owned.is_some())
    }

    fn clan_view(&self, name: &str, owner: &str) -> Option<ClanView> {
        let settings = self.owner_settings(owner)?;
        let clan = settings.owned.as_ref()?;
        let mut members: Vec<_> = self
            .sessions
            .keys()
            .filter(|n| self.players[*n].social.channel.as_deref() == Some(owner))
            .map(|n| (n.clone(), rank(owner, settings, clan, n)))
            .collect();
        members.sort_by_key(|(name, _)| name.to_ascii_lowercase());
        let ranks = if name.eq_ignore_ascii_case(owner) {
            clan.ranks.iter().map(|(n, r)| (n.clone(), *r)).collect()
        } else {
            vec![]
        };
        Some(ClanView {
            owner: owner.into(),
            title: clan.title.clone(),
            talk: clan.talk,
            kick: clan.kick,
            members,
            ranks,
        })
    }

    fn social_view(&self, name: &str) -> SocialView {
        let s = &self.players[name].social;
        let key = name.to_ascii_lowercase();
        let mut friends: Vec<_> = s
            .friends
            .iter()
            .map(|friend| {
                let online = self.resolve_player(friend).filter(|n| {
                    self.sessions.contains_key(n) && visible_to(&self.players[n].social, &key)
                });
                let world = online.as_ref().map(|_| self.props.world_id);
                (online.unwrap_or_else(|| friend.clone()), world)
            })
            .collect();
        friends.sort_by_key(|(_, world)| world.is_none());
        SocialView {
            friends,
            ignored: s.ignored.iter().cloned().collect(),
            privacy: s.privacy,
            split: s.split,
            clan: s
                .channel
                .as_deref()
                .and_then(|owner| self.clan_view(name, owner)),
        }
    }

    // Recompute only on membership, contact or settings changes, never on tick.
    fn refresh_social(&mut self) {
        let occupied: HashSet<_> = self
            .players
            .values()
            .filter_map(|p| p.social.channel.as_deref())
            .collect();
        self.social
            .offline
            .retain(|owner, _| occupied.contains(owner.as_str()));
        self.social
            .kicked
            .retain(|_, until| *until > self.tick_count);
        for name in self.sessions.keys() {
            let view = self.social_view(name);
            if self.social.last.get(name) == Some(&view) {
                continue;
            }
            let event = SocialEvent::Update(view.clone());
            self.social.last.insert(name.clone(), view);
            self.send_to(name, &event.frame());
        }
    }

    pub(super) fn social_login(&mut self, name: &str) {
        self.social.offline.remove(&name.to_ascii_lowercase());
        if let Some(owner) = self.players[name].social.channel.clone() {
            if !self.can_join(name, &owner) {
                self.players.get_mut(name).unwrap().social.channel = None;
            }
        }
        // Existing clients start with the default empty lists.
        self.social.last.insert(name.into(), SocialView::default());
        self.refresh_social();
    }
    pub(super) fn social_logout(&mut self, name: &str) {
        self.social.last.remove(name);
        let owner = name.to_ascii_lowercase();
        if self
            .players
            .values()
            .any(|p| p.social.channel.as_deref() == Some(&owner))
        {
            self.load_channel(&owner);
        }
        self.refresh_social();
    }
    fn can_join(&mut self, name: &str, owner: &str) -> bool {
        self.load_channel(owner)
            && !self
                .social
                .kicked
                .get(&(owner.into(), name.to_ascii_lowercase()))
                .is_some_and(|end| *end > self.tick_count)
            && !self
                .owner_settings(owner)
                .unwrap()
                .ignored
                .contains(&name.to_ascii_lowercase())
            && self
                .players
                .values()
                .filter(|p| p.social.channel.as_deref() == Some(owner) && p.username != name)
                .count()
                < 100
    }
    fn send_social(&self, name: &str, event: SocialEvent) {
        if self.rt4_sessions.contains(name) {
            if let Some(line) = event.line() {
                self.message(name, &line);
            }
        } else {
            self.send_to(name, &event.frame());
        }
    }
    fn private_message(&self, name: &str, arg: &str) {
        let (target, text) = arg.split_once(':').unwrap_or_else(|| split_arg(arg));
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 80 {
            self.message(name, "Use ::pm name:message (up to 80 characters).");
            return;
        }
        let Some(peer) = self.resolve_player(target.trim()).filter(|n| {
            n != name
                && self.sessions.contains_key(n)
                && visible_to(&self.players[n].social, &name.to_ascii_lowercase())
                && !self.players[name]
                    .social
                    .ignored
                    .contains(&n.to_ascii_lowercase())
        }) else {
            self.message(name, "That player is unavailable.");
            return;
        };
        for (to, other, outgoing) in [(peer.as_str(), name, false), (name, peer.as_str(), true)] {
            self.send_social(
                to,
                SocialEvent::Private {
                    outgoing,
                    peer: other.into(),
                    text: text.into(),
                },
            );
        }
    }
    fn clan_message(&self, name: &str, text: &str) {
        let Some(owner) = self.players[name].social.channel.as_deref() else {
            self.message(name, "Join a clan channel first.");
            return;
        };
        let Some(settings) = self.owner_settings(owner) else {
            return;
        };
        let Some(clan) = &settings.owned else { return };
        if rank(owner, settings, clan, name) < clan.talk {
            self.message(name, "Your rank cannot talk in this channel.");
            return;
        }
        if text.is_empty() || text.chars().count() > 80 {
            self.message(name, "Clan messages must be 1 to 80 characters.");
            return;
        }
        let key = name.to_ascii_lowercase();
        for (peer, p) in &self.players {
            if p.social.channel.as_deref() == Some(owner) && !p.social.ignored.contains(&key) {
                self.send_social(
                    peer,
                    SocialEvent::Clan {
                        title: clan.title.clone(),
                        sender: name.into(),
                        text: text.into(),
                    },
                );
            }
        }
    }
    fn kick_member(&mut self, name: &str, target: &str) -> Result<(), &'static str> {
        let owner = self.players[name]
            .social
            .channel
            .clone()
            .ok_or("Join a clan first.")?;
        let peer = self
            .resolve_player(target)
            .filter(|n| self.players[n].social.channel.as_ref() == Some(&owner))
            .ok_or("No such member.")?;
        let settings = self.owner_settings(&owner).ok_or("Channel unavailable.")?;
        let clan = settings.owned.as_ref().ok_or("Channel unavailable.")?;
        let level = rank(&owner, settings, clan, name);
        if level < clan.kick || level <= rank(&owner, settings, clan, &peer) {
            return Err("Your rank cannot kick that member.");
        }
        self.players.get_mut(&peer).unwrap().social.channel = None;
        self.social
            .kicked
            .insert((owner, peer.to_ascii_lowercase()), self.tick_count + 6000);
        self.message(&peer, "You have been kicked from the channel for an hour.");
        Ok(())
    }
    fn edit_social(&mut self, name: &str, cmd: &str, arg: &str) -> Result<(), &'static str> {
        let key = arg.to_ascii_lowercase();
        let me = name.to_ascii_lowercase();
        let s = &mut self.players.get_mut(name).unwrap().social;
        match cmd {
            "friend" | "ignore" | "unfriend" | "unignore" => {
                if !valid_name(arg) || key == me {
                    return Err("Enter another player's name.");
                }
                let (list, other, limit) = if cmd.ends_with("friend") {
                    (&mut s.friends, &mut s.ignored, 200)
                } else {
                    (&mut s.ignored, &mut s.friends, 100)
                };
                if cmd.starts_with("un") {
                    list.remove(&key);
                } else {
                    if other.contains(&key) {
                        return Err("Remove that player from the other list first.");
                    }
                    if list.len() >= limit {
                        return Err("Your list is full.");
                    }
                    list.insert(key.clone());
                    if cmd == "ignore" {
                        if let Some(peer) = self.resolve_player(arg) {
                            let channel = &mut self.players.get_mut(&peer).unwrap().social.channel;
                            if channel.as_ref() == Some(&me) {
                                *channel = None;
                            }
                        }
                    }
                }
            }
            "private" => {
                s.privacy = MODES
                    .iter()
                    .position(|m| m.eq_ignore_ascii_case(arg))
                    .ok_or("Use ::private on, friends or off.")? as u8
            }
            "split" => {
                s.split = match key.as_str() {
                    "on" => true,
                    "off" => false,
                    _ => return Err("Use ::split on or off."),
                }
            }
            "create" => {
                if !valid_name(arg) || !valid_name(name) {
                    return Err("Choose a channel name of 1-24 letters or numbers.");
                }
                if let Some(clan) = &mut s.owned {
                    clan.title = arg.into();
                } else {
                    s.owned = Some(Clan {
                        title: arg.into(),
                        talk: 0,
                        kick: 7,
                        ranks: Default::default(),
                    });
                }
                s.channel = Some(me);
            }
            "join" => {
                if !valid_name(arg) || !self.can_join(name, &key) {
                    return Err("Channel unavailable. Enter the owner's name.");
                }
                self.players.get_mut(name).unwrap().social.channel = Some(key);
            }
            "leave" => s.channel = None,
            "kick" => self.kick_member(name, arg)?,
            "rank" | "talkrank" | "kickrank" => {
                let clan = s.owned.as_mut().ok_or("You do not own a channel.")?;
                let (title, peer) = split_arg(arg);
                let level = rank_number(title).ok_or("Choose a valid clan rank.")?;
                match cmd {
                    "talkrank" => clan.talk = level,
                    "kickrank" => clan.kick = level,
                    _ => {
                        if !valid_name(peer) || peer.eq_ignore_ascii_case(name) || level == OWNER {
                            return Err("Only the creator can be Owner.");
                        }
                        let peer = peer.to_ascii_lowercase();
                        if level == 0 {
                            clan.ranks.remove(&peer);
                        } else if clan.ranks.len() < 200 || clan.ranks.contains_key(&peer) {
                            clan.ranks.insert(peer, level);
                        } else {
                            return Err("Your rank list is full.");
                        }
                    }
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }
    pub(super) fn social_chat(&mut self, name: &str, text: &str) -> bool {
        if !self.players.contains_key(name) || text.chars().any(char::is_control) {
            return true;
        }
        if let Some(body) = text.strip_prefix('/') {
            self.clan_message(name, body.trim());
            return true;
        }
        let Some(command) = text.strip_prefix("::") else {
            return false;
        };
        let (cmd, arg) = split_arg(command);
        match cmd {
            "pm" => self.private_message(name, arg),
            "clan" => self.clan_message(name, arg),
            "friend" | "unfriend" | "ignore" | "unignore" | "private" | "split" | "create"
            | "join" | "leave" | "kick" | "rank" | "talkrank" | "kickrank" => {
                match self.edit_social(name, cmd, arg) {
                    Ok(()) => self.refresh_social(),
                    Err(reason) => self.message(name, reason),
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};

    fn login(w: &mut WorldState, name: &str) -> UnboundedReceiver<Vec<u8>> {
        w.login_player(name, "pw").unwrap();
        let (tx, rx) = unbounded_channel();
        assert!(w.attach_session(name, tx));
        rx
    }
    fn drain(rx: &mut UnboundedReceiver<Vec<u8>>) -> Vec<Vec<u8>> {
        let mut frames = vec![];
        while let Ok(f) = rx.try_recv() {
            frames.push(f);
        }
        frames
    }
    fn world() -> WorldState {
        WorldState::new(Default::default(), rs2009_db::Db::open_in_memory().unwrap())
    }
    #[test]
    fn social_presence_privacy_ignore_and_relogin() {
        let mut w = world();
        let mut a = login(&mut w, "Alice");
        w.chat("Alice", "::friend BOB");
        assert_eq!(w.social_view("Alice").friends, [("bob".into(), None)]);
        let mut b = login(&mut w, "Bob");
        assert_eq!(w.social_view("Alice").friends, [("Bob".into(), Some(1))]);
        w.chat("Bob", "::private friends");
        w.chat("Bob", "::split on");
        assert_eq!(w.social_view("Alice").friends[0].1, None);
        drain(&mut b);
        w.chat("Alice", "::pm Bob:secret");
        assert!(drain(&mut b).is_empty());
        w.chat("Bob", "::friend Alice");
        w.chat("Alice", "::pm bOb:hello");
        let last = drain(&mut b).pop().unwrap();
        assert_eq!(
            SocialEvent::decode(&last[1..]).unwrap().line().unwrap(),
            "From Alice: hello"
        );
        w.chat("Bob", "::private off");
        drain(&mut b);
        w.chat("Alice", "::pm Bob:hidden");
        assert!(drain(&mut b).is_empty());
        w.chat("Bob", "::private on");
        w.chat("Alice", "::create Test");
        w.chat("Bob", "::join alice");
        w.chat("Bob", "::unfriend Alice");
        w.chat("Bob", "::ignore ALICE");
        drain(&mut b);
        w.chat("Alice", "::pm Bob:ignored");
        w.chat("Alice", "ignored");
        w.chat("Alice", "/ignored");
        assert!(!w.request_trade("Alice", "Bob"));
        assert!(drain(&mut b).is_empty());
        w.logout_player("Bob").unwrap();
        drain(&mut a);
        let mut b = login(&mut w, "bob");
        let state = w.social_view("bob");
        assert!(state.split);
        assert_eq!(state.ignored, ["alice"]);
        assert_eq!(w.social_view("Alice").friends[0].1, None);
        w.chat("bob", "::unignore Alice");
        assert_eq!(w.social_view("Alice").friends[0].1, Some(1));
        assert!(!drain(&mut a).is_empty());
        drain(&mut b);
        w.logout_player("bob").unwrap();
        assert_eq!(w.social_view("Alice").friends[0].1, None);
    }
    #[test]
    fn social_clan_ranks_offline_owner_and_kick_timeout() {
        let mut w = world();
        let mut a = login(&mut w, "Alice");
        let mut b = login(&mut w, "Bob");
        let mut c = login(&mut w, "Cat");
        for cmd in [
            "::create The Owls",
            "::talkrank Recruit",
            "::kickrank Captain",
        ] {
            w.chat("Alice", cmd);
        }
        w.chat("Bob", "::join ALICE");
        w.chat("Cat", "::join Alice");
        w.chat("Bob", "::rank Owner Bob");
        w.chat("Bob", "::kick Cat");
        assert!(w.social_view("Cat").clan.is_some());
        drain(&mut a);
        w.chat("Bob", "/denied");
        assert!(drain(&mut a).is_empty());
        w.chat("Alice", "::rank Captain bob");
        w.chat("Bob", "/allowed");
        let last = drain(&mut a).pop().unwrap();
        assert_eq!(
            SocialEvent::decode(&last[1..]).unwrap().line().as_deref(),
            Some("[The Owls] Bob: allowed")
        );
        w.chat("Bob", "::kick Alice");
        assert!(w.social_view("Alice").clan.is_some());
        w.logout_player("Alice").unwrap();
        w.chat("Bob", "::kick Cat");
        w.chat("Cat", "::join alice");
        assert!(w.social_view("Cat").clan.is_none());
        w.tick_count += 6000;
        w.chat("Cat", "::join alice");
        assert!(w.social_view("Cat").clan.is_some());
        w.logout_player("Bob").unwrap();
        w.logout_player("Cat").unwrap();
        assert!(w.social.offline.is_empty());
        b.close();
        c.close();
        let _bob = login(&mut w, "bob");
        let clan = w.social_view("bob").clan.unwrap();
        assert_eq!(clan.members, [("bob".into(), 6)]);
        assert_eq!((clan.talk, clan.kick), (2, 6));
        assert!(clan.ranks.is_empty());
    }
}
