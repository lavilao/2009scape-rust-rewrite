//! Adapter between 530 packets and the UI's existing session events.
mod zones;
use crate::{
    game::{item_name, Command, SessionEvent},
    session::{Rt4Config, SessionError},
};
use rs2009_protocol::{
    packets::{item_action, InvItemView, NpcView},
    rt4::{
        self,
        chat::Huffman,
        login,
        scene::{self, Scene},
        sizes::{FROM_CLIENT, FROM_SERVER},
    },
    DiskCache, PacketReader, PacketWriter, ProtocolError,
};
use std::{sync::mpsc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{interval, timeout},
};

#[derive(Default)]
struct State {
    zones: zones::Zones,
    chat_codec: Option<Huffman>,
    players: rt4::players::Players,
    scene: Scene,
    npcs: Vec<NpcView>,
    inventory: Vec<InvItemView>,
    equipment: Vec<InvItemView>,
    bank: Vec<InvItemView>,
}
impl State {
    fn items(
        &mut self,
        full: bool,
        mut r: PacketReader<'_>,
    ) -> Result<Option<SessionEvent>, ProtocolError> {
        let hash = r.read_i32()?;
        let id = r.read_u16()?;
        if hash < -70000 {
            return Ok(None);
        }
        let items = match id {
            93 => &mut self.inventory,
            94 => &mut self.equipment,
            95 => &mut self.bank,
            _ => return Ok(None),
        };
        let mut slots = if full {
            items.clear();
            r.read_u16()?
        } else {
            0
        };
        let total = slots;
        while if full { slots != 0 } else { r.remaining() != 0 } {
            let (slot, raw, amount) = if full {
                let slot = total - slots;
                slots -= 1;
                let amount = r.read_u8_s()?;
                let amount = if amount == 255 {
                    r.read_u32()?
                } else {
                    amount.into()
                };
                (slot, r.read_u16()?, amount)
            } else {
                let slot = r.read_smart()?;
                let raw = r.read_u16()?;
                let amount = if raw == 0 { 0 } else { r.read_u8()? };
                (
                    slot,
                    raw,
                    if amount == 255 {
                        r.read_u32()?
                    } else {
                        amount.into()
                    },
                )
            };
            let Ok(slot) = u8::try_from(slot) else {
                continue;
            };
            items.retain(|i| i.slot != slot);
            if let Some(item_id) = raw.checked_sub(1) {
                items.push(InvItemView {
                    slot,
                    item_id,
                    amount,
                    name: self
                        .zones
                        .cache
                        .as_ref()
                        .and_then(|cache| cache.item_def(item_id).ok().flatten())
                        .map(|def| def.name)
                        .filter(|name| !name.is_empty() && name != "null")
                        .unwrap_or_else(|| item_name(item_id).into()),
                });
            }
        }
        items.sort_by_key(|i| i.slot);
        Ok(Some(match id {
            93 => SessionEvent::Inventory(items.clone()),
            94 => SessionEvent::Equipment(
                items
                    .iter()
                    .filter(|i| i.amount > 0)
                    .enumerate()
                    .map(|(slot, i)| InvItemView {
                        slot: slot as u8,
                        ..i.clone()
                    })
                    .collect(),
            ),
            _ => SessionEvent::Bank(items.clone()),
        }))
    }
    fn player_events(
        &mut self,
        data: &[u8],
        username: &str,
    ) -> Result<Vec<SessionEvent>, ProtocolError> {
        let update = self
            .players
            .update(&mut self.scene, data, self.chat_codec.as_ref())?;
        let t = self.scene.tile;
        let mut events = vec![
            SessionEvent::PlayerPos {
                x: t.x,
                y: t.y,
                plane: t.plane,
            },
            SessionEvent::Nearby(update.nearby),
        ];
        if let Some(action) = update.local_animation {
            let id = action.id.unwrap_or(u16::MAX);
            events.push(if action.delay == 0 || action.id.is_none() {
                SessionEvent::PlayerSequence(id)
            } else {
                SessionEvent::PlayerSequenceDelayed(id, action.delay)
            });
        }
        for (name, action) in update.animations {
            let id = action.id.unwrap_or(u16::MAX);
            events.push(if action.delay == 0 || action.id.is_none() {
                SessionEvent::RemoteSequence(name, id)
            } else {
                SessionEvent::RemoteSequenceDelayed(name, id, action.delay)
            });
        }
        if let Some(design) = update.local {
            events.push(SessionEvent::Intro {
                step: None,
                design: Some(design),
            });
        }
        for (name, text) in update.speech {
            let label = if name.is_empty() { username } else { &name };
            events.push(SessionEvent::Message(format!("{label}: {text}")));
            events.push(SessionEvent::Speech(name, text));
        }
        Ok(events)
    }

    fn receive(&mut self, op: u8, data: &[u8]) -> Result<Option<SessionEvent>, ProtocolError> {
        let mut r = PacketReader::new(data);
        Ok(Some(match op {
            162 => {
                self.scene = Scene::parse(data)?;
                let t = self.scene.tile;
                SessionEvent::Region {
                    x: t.x,
                    y: t.y,
                    plane: t.plane,
                }
            }
            32 => {
                self.npcs = scene::npcs(self.scene.tile, &self.npcs, data)?;
                SessionEvent::NpcList(self.npcs.clone())
            }
            38 => {
                let level = r.read_u8_c()?;
                let xp = r.read_u32()?.rotate_left(16) as i32;
                let skill = rt4::swap_skill_slots(r.read_u8()?);
                SessionEvent::Skill { skill, level, xp }
            }
            70 => SessionEvent::Message(r.read_jagstr()?),
            234 => SessionEvent::RunEnergy(r.read_u8()?),
            105 | 22 => return self.items(op == 105, r),
            86 => SessionEvent::Disconnected("Logged out".into()),
            _ => return Ok(None),
        }))
    }
    fn npc_action(
        &self,
        index: u16,
        label: &str,
        fallback: Option<rt4::npc_options::OptionIndex>,
    ) -> Option<(u8, Vec<u8>)> {
        let option = if let Some(cache) = &self.zones.cache {
            let npc = self.npcs.iter().find(|n| n.index == index)?;
            let def = cache.npc_def(npc.npc_id).ok()??;
            npc_option(&def, label)?
        } else {
            fallback?
        };
        Some(rt4::npc_options::Action { option, index }.encode())
    }

    fn encode(&self, cmd: Command) -> Option<(u8, Vec<u8>)> {
        Some(match cmd {
            Command::Walk { x, y, run } => (215, rt4::walk(x, y, run)),
            Command::ObjectAction { x, y } => return self.zones.click(x, y),
            Command::Pickup { x, y, item_id } => {
                return rt4::actions::Target { x, y, id: item_id }.encode(rt4::actions::TAKE);
            }
            Command::NpcTalk(index) => {
                return self.npc_action(
                    index,
                    "Talk-to",
                    Some(rt4::npc_options::OptionIndex::First),
                )
            }
            Command::Pickpocket(index) => return self.npc_action(index, "Pickpocket", None),
            Command::AttackNpc(index) => {
                return self.npc_action(
                    index,
                    "Attack",
                    Some(rt4::npc_options::OptionIndex::Second),
                )
            }
            Command::Chat(text) => {
                if let Some(cmd) = text.strip_prefix("::") {
                    if cmd.len() > 254 || cmd.contains('\0') {
                        return None;
                    }
                    let mut w = PacketWriter::new();
                    w.write_jagstr(cmd);
                    (44, w.into_bytes())
                } else {
                    (
                        rt4::chat::PUBLIC_CHAT_OPCODE,
                        self.chat_codec
                            .as_ref()?
                            .encode_public_chat(&text, 0, 0)
                            .ok()?,
                    )
                }
            }
            Command::UseItem { used, target } => {
                use rt4::item_use::{ItemRef, UseWithItem, INVENTORY_HASH, OPCODE};
                if used == target || used >= 28 || target >= 28 {
                    return None;
                }
                let item = |slot| {
                    self.inventory
                        .iter()
                        .find(|i| i.slot == slot && i.amount > 0)
                };
                let used_id = item(used)?.item_id;
                let target_id = item(target)?.item_id;
                let request = UseWithItem {
                    used: ItemRef {
                        slot: u16::from(used),
                        interface_hash: INVENTORY_HASH,
                        item_id: used_id,
                    },
                    target: ItemRef {
                        slot: u16::from(target),
                        interface_hash: INVENTORY_HASH,
                        item_id: target_id,
                    },
                };
                (OPCODE, request.encode())
            }
            Command::ItemAction {
                slot,
                action: item_action::UNEQUIP,
            } => {
                let item = self
                    .equipment
                    .iter()
                    .filter(|i| i.amount > 0)
                    .nth(usize::from(slot))?;
                rt4::equipment::Remove {
                    slot: u16::from(item.slot),
                    item_id: item.item_id,
                    interface_hash: rt4::equipment::WORN_HASH,
                }
                .encode()
            }
            Command::ItemAction { slot, action } => {
                if slot >= 28 {
                    return None;
                }
                use rt4::inventory::{Action, OptionIndex};
                use rt4::item_use::{ItemRef, INVENTORY_HASH};
                let item_id = self
                    .inventory
                    .iter()
                    .find(|i| i.slot == slot && i.amount > 0)?
                    .item_id;
                let option = if let Some(cache) = &self.zones.cache {
                    let def = cache.item_def(item_id).ok()??;
                    item_option(&def, action)?
                } else {
                    match action {
                        item_action::EQUIP => OptionIndex::Second,
                        item_action::DROP => OptionIndex::Fifth,
                        item_action::EAT | item_action::BURY | item_action::CLEAN => {
                            OptionIndex::First
                        }
                        _ => return None,
                    }
                };
                Action {
                    option,
                    item: ItemRef {
                        slot: slot.into(),
                        interface_hash: INVENTORY_HASH,
                        item_id,
                    },
                }
                .encode()
            }
            Command::Logout => (10, vec![0, 182, 0, 6]),
            _ => return None,
        })
    }
}
fn item_option(
    def: &rs2009_protocol::item::ItemDef,
    action: u8,
) -> Option<rt4::inventory::OptionIndex> {
    let slot = (0..5).find(|&slot| rt4::inventory::definition_action(def, slot) == Some(action))?;
    rt4::inventory::OptionIndex::from_slot(slot)
}

fn npc_option(def: &rs2009_protocol::NpcDef, label: &str) -> Option<rt4::npc_options::OptionIndex> {
    let slot = def
        .options
        .iter()
        .position(|s| s.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(label)))?;
    rt4::npc_options::OptionIndex::from_slot(slot)
}

async fn connect(
    host: &str,
    port: u16,
    username: &str,
    password: &str,
    events: &mpsc::Sender<SessionEvent>,
    config: Rt4Config,
) -> Result<(TcpStream, State), SessionError> {
    let key = login::public_key(config.public_key.as_deref())?;
    let cache = config.cache_dir.as_ref().and_then(DiskCache::open_optional);
    let chat_codec = cache
        .as_ref()
        .and_then(|cache| Huffman::from_cache(cache).ok());
    let mut crcs = cache
        .as_ref()
        .map(|c| rt4::cache::references(c).0)
        .unwrap_or_default();
    crcs[28] = 0;
    let name = login::name37(username)?;
    let mut stream = TcpStream::connect((host, port)).await?;
    stream.set_nodelay(true)?;
    let _ = events.send(SessionEvent::Connected);
    stream.write_all(&[14, ((name >> 16) & 31) as u8]).await?;
    let response = stream.read_u8().await?;
    if response != 0 {
        return Err(SessionError::LoginRejected(response));
    }
    let seed = stream.read_u64().await?;
    stream
        .write_all(&login::request(&key, username, password, seed, &crcs)?)
        .await?;
    let response = stream.read_u8().await?;
    if response != 2 {
        return Err(SessionError::LoginRejected(response));
    }
    let mut header = [0; 11];
    stream.read_exact(&mut header).await?;
    let (op, data) = rt4::read_frame(&mut stream, &FROM_SERVER).await?;
    if op != 162 {
        return Err(rt4::invalid("expected normal scene rebuild").into());
    }
    let mut state = State {
        chat_codec,
        ..State::default()
    };
    state.zones.cache = cache;
    state.zones.self_id = u16::from_be_bytes([header[7], header[8]]);
    let region = state.receive(op, &data)?;
    let _ = events.send(SessionEvent::LoginOk {
        rights: header[0],
        message: String::new(),
    });
    if let Some(event) = region {
        let _ = events.send(event);
    }
    for event in state.zones.rebuild(state.scene) {
        let _ = events.send(event);
    }
    Ok((stream, state))
}
pub(crate) async fn run(
    host: &str,
    port: u16,
    username: &str,
    password: &str,
    events: mpsc::Sender<SessionEvent>,
    commands: mpsc::Receiver<Command>,
    config: Rt4Config,
) -> Result<(), SessionError> {
    let result = timeout(
        Duration::from_secs(20),
        connect(host, port, username, password, &events, config),
    )
    .await
    .map_err(|_| SessionError::Disconnected("RT4 login timed out".into()))?;
    let (mut stream, mut state) = match result {
        Err(SessionError::LoginRejected(code)) => {
            let _ = events.send(SessionEvent::LoginFailed(code));
            return Ok(());
        }
        other => other?,
    };
    let (mut read, mut write) = stream.split();
    let mut poll = interval(Duration::from_millis(30));
    let mut ping = interval(Duration::from_secs(10));
    ping.tick().await;
    loop {
        let receive = rt4::read_frame(&mut read, &FROM_SERVER);
        tokio::pin!(receive);
        let (op, data) = loop {
            tokio::select! {
                next = &mut receive => break next?,
                _ = ping.tick() => write.write_all(&[93]).await?,
                _ = poll.tick() => match commands.try_recv() {
                    Err(mpsc::TryRecvError::Empty) => (),
                    Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                    Ok(cmd) => if let Some((op, body)) = state.encode(cmd) {
                        write.write_all(&rt4::frame(op, &body, &FROM_CLIENT)?).await?;
                    } else {
                        let _ = events.send(SessionEvent::Message("Action unavailable over RT4.".into()));
                    },
                }
            }
        };
        if matches!(op, 112 | 26 | 230 | 179 | 195 | 33 | 135 | 14 | 240 | 97) {
            for event in state.zones.receive(state.scene, op, &data)? {
                if events.send(event).is_err() {
                    return Ok(());
                }
            }
        } else if op == 225 {
            for event in state.player_events(&data, username)? {
                if events.send(event).is_err() {
                    return Ok(());
                }
            }
        } else if let Some(event) = state.receive(op, &data)? {
            if events.send(event).is_err() || op == 86 {
                return Ok(());
            }
            if op == 162 {
                for event in state.zones.rebuild(state.scene) {
                    let _ = events.send(event);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires the original chat dictionary selection"]
    fn original_chat_dictionary_encodes_public_chat_through_client_commands() {
        let cache = DiskCache::open(std::env::var("RS2009_CACHE").unwrap()).unwrap();
        let state = State {
            chat_codec: Some(Huffman::from_cache(&cache).unwrap()),
            ..Default::default()
        };
        let (op, bytes) = state.encode(Command::Chat("hello world".into())).unwrap();
        assert_eq!(op, 237);
        assert_eq!(bytes, [0, 0, 11, 131, 140, 112, 253, 149, 138, 128]);
        assert_eq!(
            state
                .chat_codec
                .as_ref()
                .unwrap()
                .decode_public_chat(&bytes)
                .unwrap()
                .text,
            "hello world"
        );
        let (op, _) = state.encode(Command::Chat("::bank".into())).unwrap();
        assert_eq!(op, 44);
    }

    #[test]
    fn npc_commands_resolve_original_metadata_slots_without_compacting_gaps() {
        for slot in 0..5 {
            for label in ["Talk-to", "Attack", "Pickpocket"] {
                let mut def = rs2009_protocol::NpcDef::default();
                def.options[slot] = Some(label.into());
                assert_eq!(npc_option(&def, label).unwrap().slot(), slot);
                assert_eq!(
                    npc_option(&def, &label.to_ascii_uppercase())
                        .unwrap()
                        .slot(),
                    slot
                );
            }
        }
        assert!(npc_option(&rs2009_protocol::NpcDef::default(), "Attack").is_none());
    }

    #[test]
    #[ignore = "requires the selected original NPC definition cache"]
    fn original_npc_metadata_selects_pickpocket_and_rejects_absent_talk() {
        let mut state = State::default();
        state.zones.cache =
            Some(DiskCache::open(std::env::var("RS2009_NPC_DEFINITION_CACHE").unwrap()).unwrap());
        state.npcs = vec![
            NpcView {
                index: 0x1234,
                npc_id: 1,
                x: 3222,
                y: 3218,
                plane: 0,
                hp_pct: 100,
                talkable: 0,
            },
            NpcView {
                index: 0x4321,
                npc_id: 41,
                x: 3223,
                y: 3218,
                plane: 0,
                hp_pct: 100,
                talkable: 0,
            },
        ];
        let (op, data) = state.encode(Command::Pickpocket(0x1234)).unwrap();
        let action = rt4::npc_options::Action::decode(op, &data).unwrap();
        assert_eq!(action.option, rt4::npc_options::OptionIndex::Third);
        assert_eq!(action.index, 0x1234);
        assert!(state.encode(Command::NpcTalk(0x4321)).is_none());
        assert!(state.encode(Command::Pickpocket(0x4321)).is_none());
        assert!(state.encode(Command::AttackNpc(65535)).is_none());
        let (op, data) = state.encode(Command::AttackNpc(0x4321)).unwrap();
        assert_eq!(
            rt4::npc_options::Action::decode(op, &data).unwrap().index,
            0x4321
        );
    }

    #[test]
    fn talk_and_attack_encode_original_npc_indices_at_all_boundaries() {
        let state = super::State::default();
        for index in [0u16, 127, 128, 255, 256, 0x1234, 65535] {
            for (command, option) in [
                (
                    crate::game::Command::NpcTalk(index),
                    rs2009_protocol::rt4::npc_options::OptionIndex::First,
                ),
                (
                    crate::game::Command::AttackNpc(index),
                    rs2009_protocol::rt4::npc_options::OptionIndex::Second,
                ),
            ] {
                let (op, bytes) = state.encode(command).unwrap();
                let action = rs2009_protocol::rt4::npc_options::Action::decode(op, &bytes).unwrap();
                assert_eq!(action.option, option);
                assert_eq!(action.index, index);
            }
        }
        assert!(state.encode(crate::game::Command::Pickpocket(1)).is_none());
    }

    use super::*;

    fn remote_sequence(id: u16, delay: u8) -> Vec<u8> {
        let mut writer = PacketWriter::new();
        writer.start_bit_access();
        writer.write_bits(0, 1);
        writer.write_bits(1, 8);
        writer.write_bits(1, 1);
        writer.write_bits(0, 2);
        writer.write_bits(2047, 11);
        writer.finish_bit_access();
        writer.write_u8(8);
        writer.write_u16(id);
        writer.write_u8(delay);
        writer.into_bytes()
    }

    #[test]
    fn remote_actions_delay_cancel_and_expire_on_departure() {
        let mut state = State::default();
        state.scene = Scene::new(scene::Tile {
            x: 3222,
            y: 3218,
            plane: 0,
        });
        let mut writer = rt4::broadcast::Broadcast::default();
        let arrival = writer
            .encode(
                &state.scene,
                false,
                None,
                &[rs2009_protocol::packets::NearbyPlayer {
                    name: "bob".into(),
                    x: 3223,
                    y: 3218,
                    plane: 0,
                    design: Default::default(),
                }],
                None,
                None,
            )
            .unwrap();
        state.player_events(&arrival, "alice").unwrap();
        let events = state
            .player_events(&remote_sequence(879, 0), "alice")
            .unwrap();
        assert!(events.contains(&SessionEvent::RemoteSequence("bob".into(), 879)));
        assert!(!events
            .iter()
            .any(|event| matches!(event, SessionEvent::PlayerSequence(_))));
        let delayed = state
            .player_events(&remote_sequence(625, 12), "alice")
            .unwrap();
        assert!(delayed.contains(&SessionEvent::RemoteSequenceDelayed("bob".into(), 625, 12)));
        assert!(!delayed.contains(&SessionEvent::RemoteSequence("bob".into(), u16::MAX)));
        // Rejected frames produce no UI events. The renderer retains its action state.
        let mut bad = remote_sequence(879, 0);
        bad.push(0);
        assert!(state.player_events(&bad, "alice").is_err());
        let events = state
            .player_events(&remote_sequence(u16::MAX, 10), "alice")
            .unwrap();
        assert!(events.contains(&SessionEvent::RemoteSequence("bob".into(), u16::MAX)));
        let departure = writer
            .encode(&state.scene, false, None, &[], None, None)
            .unwrap();
        let departed = state.player_events(&departure, "alice").unwrap();
        assert!(departed.contains(&SessionEvent::Nearby(Vec::new())));
    }

    #[test]
    fn public_chat_uses_the_original_opcode_and_cache_codec() {
        let mut state = State::default();
        assert_eq!(state.encode(Command::Chat("hello".into())), None);
        state.chat_codec = Some(Huffman::new(&[8; 256]).unwrap());
        assert_eq!(
            state.encode(Command::Chat("hello".into())),
            Some((237, vec![0, 0, 5, b'h', b'e', b'l', b'l', b'o']))
        );
        assert_eq!(
            state.encode(Command::Chat("::help".into())),
            Some((44, vec![b'h', b'e', b'l', b'p', 0]))
        );
        assert_eq!(state.encode(Command::Chat("x".repeat(81))), None);
    }

    #[test]
    fn local_actions_and_skill_slots_match_rt4() {
        let mut state = State::default();
        let writer = rt4::broadcast::Broadcast::default();
        let data = writer.local_sequence(879, 0);
        assert_eq!(data, [0x80, 0x1f, 0xfc, 8, 3, 111, 0]);
        let events = state.player_events(&data, "Test").unwrap();
        assert!(events.contains(&SessionEvent::PlayerSequence(879)));
        let delayed = state
            .player_events(&writer.local_sequence(625, 12), "Test")
            .unwrap();
        assert!(delayed.contains(&SessionEvent::PlayerSequenceDelayed(625, 12)));
        assert!(!delayed.contains(&SessionEvent::PlayerSequence(u16::MAX)));
        let cancel = state
            .player_events(&writer.local_sequence(u16::MAX, 0), "Test")
            .unwrap();
        assert!(cancel.contains(&SessionEvent::PlayerSequence(u16::MAX)));
        for (native, wire) in [(21, 22), (22, 21), (23, 23)] {
            let data = rt4::skill(native, 5, 388);
            assert_eq!(data[5], wire);
            assert_eq!(
                state.receive(38, &data).unwrap(),
                Some(SessionEvent::Skill {
                    skill: native,
                    level: 5,
                    xp: 388
                })
            );
        }
    }

    #[test]
    fn item_on_item_uses_current_slots_and_original_packet_layout() {
        let mut state = State::default();
        state.inventory = vec![
            InvItemView {
                slot: 0,
                item_id: 7810,
                amount: 1,
                name: String::new(),
            },
            InvItemView {
                slot: 1,
                item_id: 1931,
                amount: 1,
                name: String::new(),
            },
        ];
        assert_eq!(
            state.encode(Command::UseItem { used: 0, target: 1 }),
            Some((
                27,
                vec![0, 0, 0, 0, 149, 0, 1, 0, 0, 0, 149, 0, 2, 30, 11, 7]
            ))
        );
        let (op, data) = state
            .encode(Command::UseItem { used: 1, target: 0 })
            .unwrap();
        let reversed = rt4::item_use::UseWithItem::decode(&data).unwrap();
        assert_eq!(op, 27);
        assert_eq!(
            (reversed.used.item_id, reversed.target.item_id),
            (1931, 7810)
        );
        assert!(state
            .encode(Command::UseItem { used: 0, target: 0 })
            .is_none());
        assert!(state
            .encode(Command::UseItem {
                used: 0,
                target: 28
            })
            .is_none());
        state.inventory[1].amount = 0;
        assert!(state
            .encode(Command::UseItem { used: 0, target: 1 })
            .is_none());
        state.inventory.clear();
        assert!(state
            .encode(Command::UseItem { used: 0, target: 1 })
            .is_none());
    }

    #[test]
    fn item_on_item_rejects_views_outside_original_backpack() {
        let mut state = State::default();
        for outside in [28, 255] {
            state.inventory = vec![
                InvItemView {
                    slot: 0,
                    item_id: 7810,
                    amount: 1,
                    name: String::new(),
                },
                InvItemView {
                    slot: outside,
                    item_id: 1931,
                    amount: 1,
                    name: String::new(),
                },
            ];
            assert!(state
                .encode(Command::UseItem {
                    used: 0,
                    target: outside
                })
                .is_none());
            assert!(state
                .encode(Command::UseItem {
                    used: outside,
                    target: 0
                })
                .is_none());
        }
    }

    #[test]
    fn inventory_action_encoder_uses_current_positive_stacks_for_original_options() {
        use rt4::{
            inventory::{Action, OptionIndex},
            item_use::{ItemRef, INVENTORY_HASH},
        };
        let mut state = State::default();
        state.inventory = vec![InvItemView {
            slot: 4,
            item_id: 1277,
            amount: 1,
            name: String::new(),
        }];
        for (action, option) in [
            (item_action::EQUIP, OptionIndex::Second),
            (item_action::DROP, OptionIndex::Fifth),
            (item_action::EAT, OptionIndex::First),
            (item_action::BURY, OptionIndex::First),
            (item_action::CLEAN, OptionIndex::First),
        ] {
            let expected = Action {
                option,
                item: ItemRef {
                    slot: 4,
                    item_id: 1277,
                    interface_hash: INVENTORY_HASH,
                },
            };
            assert_eq!(
                state.encode(Command::ItemAction { slot: 4, action }),
                Some(expected.encode())
            );
            assert!(state
                .encode(Command::ItemAction { slot: 3, action })
                .is_none());
        }
        state.inventory[0].amount = 0;
        assert!(state
            .encode(Command::ItemAction {
                slot: 4,
                action: item_action::DROP
            })
            .is_none());
        state.inventory[0].amount = 1;
        state.inventory[0].item_id = 995;
        let (op, data) = state
            .encode(Command::ItemAction {
                slot: 4,
                action: item_action::DROP,
            })
            .unwrap();
        assert_eq!(Action::decode(op, &data).unwrap().item.item_id, 995);
        assert!(state
            .encode(Command::ItemAction {
                slot: 4,
                action: item_action::READ
            })
            .is_none());
        state.inventory[0].slot = 28;
        assert!(state
            .encode(Command::ItemAction {
                slot: 28,
                action: item_action::DROP
            })
            .is_none());
    }

    #[test]
    fn equipment_physical_slots_present_native_rows_and_encode_original_remove() {
        let mut state = State::default();
        let items = [
            InvItemView {
                slot: 5,
                item_id: 1171,
                amount: 1,
                name: String::new(),
            },
            InvItemView {
                slot: 3,
                item_id: 1277,
                amount: 1,
                name: String::new(),
            },
            InvItemView {
                slot: 9,
                item_id: 775,
                amount: 1,
                name: String::new(),
            },
        ];
        let data = rt4::container(94, 14, &items);
        let Some(SessionEvent::Equipment(rows)) = state.receive(105, &data).unwrap() else {
            panic!("equipment rows")
        };
        assert_eq!(
            rows.iter().map(|i| (i.slot, i.item_id)).collect::<Vec<_>>(),
            [(0, 1277), (1, 1171), (2, 775)]
        );
        assert_eq!(
            state.equipment.iter().map(|i| i.slot).collect::<Vec<_>>(),
            [3, 5, 9]
        );
        let (op, bytes) = state
            .encode(Command::ItemAction {
                slot: 0,
                action: item_action::UNEQUIP,
            })
            .unwrap();
        assert_eq!(op, 81);
        assert_eq!(bytes, [0, 131, 4, 253, 0, 28, 1, 131]);
        assert!(state
            .encode(Command::ItemAction {
                slot: 3,
                action: item_action::UNEQUIP
            })
            .is_none());
        let Some(SessionEvent::Equipment(rows)) =
            state.receive(22, &[1, 131, 0, 28, 0, 94, 3, 0, 0]).unwrap()
        else {
            panic!("updated equipment")
        };
        assert_eq!(
            rows.iter().map(|i| (i.slot, i.item_id)).collect::<Vec<_>>(),
            [(0, 1171), (1, 775)]
        );
        let (_, bytes) = state
            .encode(Command::ItemAction {
                slot: 0,
                action: item_action::UNEQUIP,
            })
            .unwrap();
        let request = rt4::equipment::Remove::decode(&bytes).unwrap();
        assert_eq!((request.slot, request.item_id), (5, 1171));
        state.equipment[0].amount = 0;
        let (_, bytes) = state
            .encode(Command::ItemAction {
                slot: 0,
                action: item_action::UNEQUIP,
            })
            .unwrap();
        assert_eq!(rt4::equipment::Remove::decode(&bytes).unwrap().slot, 9);
        state.equipment.clear();
        assert!(state
            .encode(Command::ItemAction {
                slot: 0,
                action: item_action::UNEQUIP
            })
            .is_none());
    }

    #[test]
    fn inventory_deltas_and_actions() {
        let mut state = State::default();
        let data = rt4::container(
            93,
            28,
            &[InvItemView {
                slot: 4,
                item_id: 995,
                amount: 1000,
                name: String::new(),
            }],
        );
        state.receive(105, &data).unwrap();
        assert_eq!(state.inventory[0].amount, 1000);
        state
            .receive(22, &[0, 149, 0, 0, 0, 93, 1, 0, 2, 7, 4, 0, 0])
            .unwrap();
        assert_eq!(state.inventory.len(), 1);
        assert_eq!(state.inventory[0].slot, 1);
        assert_eq!(
            state.encode(Command::ItemAction {
                slot: 1,
                action: item_action::DROP
            }),
            Some((135, vec![0, 129, 0, 129, 149, 0, 0, 0]))
        );
        assert!(state
            .receive(22, &[0, 149, 0, 0, 0, 93, 1, 0, 2, 255])
            .is_err());
    }
}

#[cfg(test)]
mod item_option_tests {
    use super::*;
    #[test]
    fn inventory_commands_resolve_supported_labels_and_decline_missing_actions() {
        for slot in 0..5 {
            let mut def = rs2009_protocol::item::ItemDef::default();
            def.inventory_options = Default::default();
            def.inventory_options[slot] = Some("Eat".into());
            assert_eq!(item_option(&def, item_action::EAT).unwrap().slot(), slot);
            assert!(item_option(&def, item_action::EQUIP).is_none());
            assert!(item_option(&def, item_action::DROP).is_none());
        }
    }

    #[test]
    #[ignore = "requires selected original item definition metadata"]
    fn original_item_options_encode_current_client_references() {
        let cache =
            DiskCache::open(std::env::var("RS2009_ITEM_DEFINITION_CACHE").unwrap()).unwrap();
        let mut state = State::default();
        state.zones.cache = Some(cache);
        for (id, action, option) in [
            (526, item_action::BURY, 0),
            (1277, item_action::EQUIP, 1),
            (199, item_action::CLEAN, 0),
            (379, item_action::EAT, 0),
            (995, item_action::DROP, 4),
        ] {
            state.inventory = vec![InvItemView {
                slot: 0,
                item_id: id,
                amount: 1,
                name: String::new(),
            }];
            let (op, bytes) = state
                .encode(Command::ItemAction { slot: 0, action })
                .unwrap();
            let request = rt4::inventory::Action::decode(op, &bytes).unwrap();
            assert_eq!(request.item.item_id, id);
            assert_eq!(request.item.slot, 0);
            assert_eq!(request.option.slot(), option);
        }
        state.inventory[0].amount = 0;
        assert!(state
            .encode(Command::ItemAction {
                slot: 0,
                action: item_action::DROP
            })
            .is_none());
    }
    #[test]
    #[ignore = "requires selected original item definition metadata"]
    fn original_container_names_are_available_without_models() {
        let cache =
            DiskCache::open(std::env::var("RS2009_ITEM_DEFINITION_CACHE").unwrap()).unwrap();
        let mut state = State::default();
        state.zones.cache = Some(cache);
        for id in [93, 94, 95] {
            let payload = rt4::container(
                id,
                1,
                &[InvItemView {
                    slot: 0,
                    item_id: 1277,
                    amount: 1,
                    name: String::new(),
                }],
            );
            let event = state.receive(105, &payload).unwrap().unwrap();
            let views = match event {
                SessionEvent::Inventory(views)
                | SessionEvent::Equipment(views)
                | SessionEvent::Bank(views) => views,
                other => panic!("unexpected event {other:?}"),
            };
            assert_eq!(views[0].name, "Bronze sword");
            assert_eq!(views[0].item_id, 1277);
        }
    }
}
