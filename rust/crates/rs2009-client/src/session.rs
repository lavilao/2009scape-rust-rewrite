//! The play session: a background thread running a tokio runtime that owns
//! the TCP connection, bridged to the UI thread via two std mpsc channels
//! (commands in, events out). Native by default, RT4 when explicitly selected.

use crate::game::{Command, SessionEvent};
use rs2009_protocol::buffer::PacketReader;
use rs2009_protocol::isaac::IsaacCipher;
use rs2009_protocol::login::LoginBlockBuilder;
use rs2009_protocol::packets;
use rs2009_protocol::{CLIENT_REVISION, OPCODE_LOGIN_HANDSHAKE, OPCODE_LOGIN_NEW};
use std::sync::mpsc as std_mpsc;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("login rejected (code {0})")]
    LoginRejected(u8),
    #[error("protocol error: {0}")]
    Protocol(#[from] rs2009_protocol::ProtocolError),
    #[error("connection lost: {0}")]
    Disconnected(String),
}

#[derive(Default, Clone, Debug)]
pub struct Rt4Config {
    pub public_key: Option<std::path::PathBuf>,
    pub cache_dir: Option<std::path::PathBuf>,
}

/// Handle to a running session; the UI thread polls `events` and sends
/// `Command`s through `send`.
pub struct SessionHandle {
    pub events: std_mpsc::Receiver<SessionEvent>,
    cmd_tx: std_mpsc::Sender<Command>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl SessionHandle {
    /// Connects and logs in on a background thread. Events arrive on the
    /// returned receiver (Connected / LoginOk / LoginFailed ...).
    pub fn spawn(host: String, port: u16, username: String, password: String) -> Self {
        Self::connect(host, port, username, password, None)
    }
    pub fn connect(
        host: String,
        port: u16,
        username: String,
        password: String,
        rt4: Option<Rt4Config>,
    ) -> Self {
        let (event_tx, event_rx) = std_mpsc::channel();
        let (cmd_tx, cmd_rx) = std_mpsc::channel();
        let join = std::thread::Builder::new()
            .name("rs2009-session".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(err) => {
                        let _ = event_tx.send(SessionEvent::Disconnected(err.to_string()));
                        return;
                    }
                };
                if let Err(err) = runtime.block_on(async {
                    if let Some(config) = rt4 {
                        crate::rt4::run(
                            &host,
                            port,
                            &username,
                            &password,
                            event_tx.clone(),
                            cmd_rx,
                            config,
                        )
                        .await
                    } else {
                        run_session(&host, port, &username, &password, event_tx.clone(), cmd_rx)
                            .await
                    }
                }) {
                    let _ = event_tx.send(SessionEvent::Disconnected(err.to_string()));
                }
            })
            .expect("spawn session thread");
        Self {
            events: event_rx,
            cmd_tx,
            join: Some(join),
        }
    }

    /// Queues a command for the server (no-op when the session is gone).
    pub fn send(&self, command: Command) {
        let _ = self.cmd_tx.send(command);
    }

    /// Drains all pending events without blocking.
    pub fn poll(&self) -> Vec<SessionEvent> {
        let mut out = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            out.push(event);
        }
        out
    }

    /// Waits up to `timeout` for one event (integration tests).
    pub fn recv_timeout(&self, timeout: std::time::Duration) -> Option<SessionEvent> {
        self.events.recv_timeout(timeout).ok()
    }
}

impl Drop for SessionHandle {
    fn drop(&mut self) {
        // Ask for a graceful logout; the thread then ends on its own once the
        // socket closes. Detach instead of join(): a wedged server must never
        // freeze the UI thread (and the OS reaps the thread at process exit).
        let _ = self.cmd_tx.send(Command::Logout);
        let _ = self.join.take();
    }
}

/// The full session lifecycle on the runtime thread.
async fn run_session(
    host: &str,
    port: u16,
    username: &str,
    password: &str,
    events: std_mpsc::Sender<SessionEvent>,
    cmd_rx: std_mpsc::Receiver<Command>,
) -> Result<(), SessionError> {
    let mut stream = TcpStream::connect((host, port)).await?;
    let _ = events.send(SessionEvent::Connected);

    // ---- login handshake: [14][name_hash] → [0][seed] → block 16
    let name_hash = username
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase() as u8)
        .unwrap_or(0);
    stream
        .write_all(&[OPCODE_LOGIN_HANDSHAKE, name_hash])
        .await?;
    let mut seed_reply = [0u8; 9];
    stream.read_exact(&mut seed_reply).await?;
    if seed_reply[0] != 0 {
        let _ = events.send(SessionEvent::LoginFailed(seed_reply[0]));
        return Err(SessionError::LoginRejected(seed_reply[0]));
    }
    let server_seed = u64::from_be_bytes(seed_reply[1..9].try_into().unwrap());

    let mut builder = LoginBlockBuilder::new(username, password, server_seed);
    builder.flag = OPCODE_LOGIN_NEW;
    builder.client_key = 0x5255_5354_434C_3101; // "RUSTCL1"
    let block_bytes = builder.encode();
    stream.write_all(&block_bytes).await?;

    // response: success = [2][rights][flagged], failure = single code
    let mut code = [0u8; 1];
    stream.read_exact(&mut code).await?;
    if code[0] != 2 {
        let _ = events.send(SessionEvent::LoginFailed(code[0]));
        return Err(SessionError::LoginRejected(code[0]));
    }
    let mut rest = [0u8; 2];
    stream.read_exact(&mut rest).await?;
    let rights = rest[0];

    let session_seed = server_seed ^ builder.client_key;
    let mut out_cipher = IsaacCipher::decode_cipher(session_seed);
    let mut in_cipher = IsaacCipher::encode_cipher(session_seed);
    let _ = events.send(SessionEvent::LoginOk {
        rights,
        message: String::new(),
    });

    // ---- split: async reader (this task) + async writer fed by a std
    // command thread through a tokio channel.
    let (read_half, mut write_half) = stream.into_split();
    let (frame_tx, mut frame_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    let writer_frame_tx = frame_tx.clone();
    std::thread::spawn(move || {
        while let Ok(cmd) = cmd_rx.recv() {
            let frame = match cmd {
                Command::Walk { x, y, run } => packets::encode_walk(x, y, run),
                Command::Chat(text) => packets::encode_chat(&text),
                Command::AttackNpc(index) => packets::encode_attack_npc(index),
                Command::NpcTalk(index) => packets::encode_npc_talk(index),
                Command::CapeShop(index) => rs2009_protocol::capes::open_shop(index),
                Command::Pickpocket(index) => packets::encode_pickpocket(index),
                Command::Pickup { x, y, item_id } => packets::encode_pickup(x, y, item_id),
                Command::ItemAction { slot, action } => packets::encode_item_action(slot, action),
                Command::UseItem { used, target } => packets::encode_use_item_on_item(used, target),
                Command::Options(options) => options.frame(),
                Command::BankControl(action) => {
                    rs2009_protocol::bank::frame(rs2009_protocol::bank::CONTROL, &action)
                }
                Command::BankAction { slot, action } => packets::encode_bank_action(slot, action),
                Command::DialogueChoice(option) => packets::encode_dialogue_choice(option),
                Command::CharacterDesign(design) => packets::encode_character_design(design),
                Command::TutorialInput(input) => packets::encode_tutorial_input(input),
                Command::Emote(sequence) => rs2009_protocol::trails::emote(sequence),
                // client-side only: never reaches the wire
                Command::ShopAction {
                    npc_index,
                    item,
                    amount,
                    buy,
                } => packets::encode_shop_action(npc_index, item, amount, buy),
                Command::TradeRequest(name) => packets::encode_trade_request(&name),
                Command::TradeAction {
                    action,
                    index,
                    amount,
                } => packets::encode_trade_action(action, index, amount),
                Command::ObjectAction { x, y } => packets::encode_object_action(x, y),
                Command::ClaimDiary(id) => rs2009_protocol::diary::claim(id),
                Command::Logout => packets::encode_logout(),
            };
            if writer_frame_tx.send(frame).is_err() {
                break;
            }
        }
        // graceful end: socket writer stops when the channel closes
    });
    let writer = tokio::spawn(async move {
        let mut cipher = out_cipher;
        while let Some(frame) = frame_rx.recv().await {
            if send_frame(&mut write_half, &mut cipher, &frame)
                .await
                .is_err()
            {
                break;
            }
        }
    });

    // ---- reader loop: decode frames into events
    let mut read_half = read_half;
    let result = loop {
        match read_frame(&mut read_half, &mut in_cipher).await? {
            Some((opcode, payload)) => {
                let event = decode_event(opcode, &payload);
                if let Some(event) = event {
                    let closing = matches!(event, SessionEvent::Disconnected(_));
                    if events.send(event).is_err() || closing {
                        break Ok(());
                    }
                }
            }
            None => {
                // server closed the stream
                let _ = events.send(SessionEvent::Disconnected("server closed".into()));
                break Ok(());
            }
        }
    };
    writer.abort();
    result
}

/// Decodes one ISAAC-framed packet: `[opcode][size][payload]` (size 0 means
/// a u16 size follows).
async fn read_frame(
    stream: &mut tokio::net::tcp::OwnedReadHalf,
    in_cipher: &mut IsaacCipher,
) -> Result<Option<(u8, Vec<u8>)>, SessionError> {
    let mut header = [0u8; 2];
    match stream.read_exact(&mut header).await {
        Ok(_) => {}
        Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(err) => return Err(err.into()),
    }
    let opcode = in_cipher.decode_opcode(header[0]);
    let mut size = header[1] as usize;
    if size == 0 {
        let mut sz = [0u8; 2];
        match stream.read_exact(&mut sz).await {
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
            Err(err) => return Err(err.into()),
        }
        size = u16::from_be_bytes(sz) as usize;
    }
    let mut payload = vec![0u8; size];
    if size > 0 {
        stream.read_exact(&mut payload).await?;
    }
    Ok(Some((opcode, payload)))
}

/// Encodes one ISAAC-framed packet (client → server).
async fn send_frame<W>(
    stream: &mut W,
    out_cipher: &mut IsaacCipher,
    frame: &[u8],
) -> std::io::Result<()>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    let opcode = frame[0];
    let payload = &frame[1..];
    let mut wire = vec![out_cipher.encode_opcode(opcode)];
    // A zero length byte is the extended-length marker, so empty payloads
    // must use the two-byte form or the reader desyncs.
    if payload.is_empty() || payload.len() >= 160 {
        wire.push(0);
        wire.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        wire.push(payload.len() as u8);
    }
    wire.extend_from_slice(payload);
    stream.write_all(&wire).await
}

/// Maps a wire frame to a UI event (None = ignored opcode).
fn decode_event(opcode: u8, payload: &[u8]) -> Option<SessionEvent> {
    match opcode {
        rs2009_protocol::exchange::OPCODE_EXCHANGE => serde_json::from_slice(payload)
            .ok()
            .map(SessionEvent::Exchange),
        rs2009_protocol::social::OPCODE_SOCIAL => {
            rs2009_protocol::social::SocialEvent::decode(payload).map(SessionEvent::Social)
        }
        packets::OPCODE_NEARBY => packets::decode_nearby(payload).map(SessionEvent::Nearby),
        packets::OPCODE_SPEECH => {
            packets::decode_speech(payload).map(|(name, text)| SessionEvent::Speech(name, text))
        }
        packets::OPCODE_MESSAGE => {
            let mut r = PacketReader::new(payload);
            r.read_jagstr10().ok().map(SessionEvent::Message)
        }
        rs2009_protocol::magic::OPCODE_BOOK => match payload {
            &[book] if usize::from(book) < rs2009_protocol::magic::BOOKS.len() => {
                Some(SessionEvent::Spellbook(book))
            }
            _ => None,
        },
        packets::OPCODE_COMBAT_SETTINGS => {
            packets::CombatSettings::decode(payload).map(SessionEvent::CombatSettings)
        }
        packets::OPCODE_RUN_ENERGY => payload.first().map(|&e| SessionEvent::RunEnergy(e)),
        packets::OPCODE_OVERLAY => packets::decode_overlay(payload)
            .ok()
            .map(SessionEvent::Overlay),
        packets::OPCODE_SKILLS => {
            let mut r = PacketReader::new(payload);
            let skill = r.read_u8().ok()?;
            let level = r.read_u8().ok()?;
            let xp = r.read_i32().ok()?;
            Some(SessionEvent::Skill { skill, level, xp })
        }
        rs2009_protocol::adventures::rag_and_bone_man::OPCODE_VIEW => {
            rs2009_protocol::adventures::rag_and_bone_man::View::decode(payload)
                .map(SessionEvent::RagAndBoneManView)
        }
        rs2009_protocol::adventures::tribal_totem::OPCODE_VIEW => {
            rs2009_protocol::adventures::tribal_totem::View::decode(payload)
                .map(SessionEvent::TribalTotemView)
        }
        packets::OPCODE_CURSE_OF_ZAROS_VIEW => {
            packets::CurseOfZarosView::decode(payload).map(SessionEvent::CurseOfZarosView)
        }
        packets::OPCODE_DIGSITE_VIEW => {
            packets::DigsiteView::decode(payload).map(SessionEvent::DigsiteView)
        }
        rs2009_protocol::adventures::barbarian_training::OPCODE_VIEW => {
            rs2009_protocol::adventures::barbarian_training::View::decode(payload)
                .map(SessionEvent::BarbarianTrainingView)
        }
        packets::OPCODE_GOLEM_VIEW => {
            packets::GolemView::decode(payload).map(SessionEvent::GolemView)
        }
        packets::OPCODE_TEARS_VIEW => {
            packets::TearsView::decode(payload).map(SessionEvent::TearsView)
        }
        packets::OPCODE_POSITIONAL_EFFECT => {
            packets::PositionalEffect::decode(payload).map(SessionEvent::PositionalEffect)
        }
        packets::OPCODE_SPELL_ANIMATION => packets::decode_player_sequence(payload)
            .ok()
            .map(SessionEvent::SpellAnimation),
        packets::OPCODE_SPELL_SEQUENCE => {
            packets::SpellSequence::decode(payload).map(SessionEvent::SpellSequence)
        }
        packets::OPCODE_PLAYER_SEQUENCE => packets::decode_player_sequence(payload)
            .ok()
            .map(SessionEvent::PlayerSequence),
        packets::OPCODE_INTRO => packets::decode_intro(payload)
            .ok()
            .map(|(step, design)| SessionEvent::Intro { step, design }),
        packets::OPCODE_REGION => {
            let mut r = PacketReader::new(payload);
            Some(SessionEvent::Region {
                x: r.read_u16().ok()?,
                y: r.read_u16().ok()?,
                plane: r.read_u8().ok()?,
            })
        }
        packets::OPCODE_PLAYER_POS => {
            let mut r = PacketReader::new(payload);
            Some(SessionEvent::PlayerPos {
                x: r.read_u16().ok()?,
                y: r.read_u16().ok()?,
                plane: r.read_u8().ok()?,
            })
        }
        packets::OPCODE_NPC_LIST => packets::decode_npc_list(payload)
            .ok()
            .map(SessionEvent::NpcList),
        packets::OPCODE_NPC_UPDATE => packets::decode_npc_update(payload)
            .ok()
            .map(SessionEvent::NpcUpdate),
        packets::OPCODE_NPC_REMOVE => packets::decode_npc_remove(payload)
            .ok()
            .map(SessionEvent::NpcRemove),
        packets::OPCODE_NPC_HIT => packets::NpcHit::decode(payload).map(SessionEvent::NpcHit),
        packets::OPCODE_NPC_SEQUENCE => {
            packets::NpcSequence::decode(payload).map(SessionEvent::NpcSequence)
        }
        packets::OPCODE_GROUND_ITEM_LIST => packets::decode_ground_item_list(payload)
            .ok()
            .map(SessionEvent::GroundItemList),
        packets::OPCODE_GROUND_ITEM_SPAWN => packets::decode_ground_item_spawn(payload)
            .ok()
            .map(SessionEvent::GroundItemSpawn),
        packets::OPCODE_GROUND_ITEM_REMOVE => packets::decode_ground_item_remove(payload)
            .ok()
            .map(|(x, y, item_id)| SessionEvent::GroundItemRemove { x, y, item_id }),
        packets::OPCODE_INVENTORY => packets::decode_inventory(payload)
            .ok()
            .map(SessionEvent::Inventory),
        packets::OPCODE_EQUIPMENT => packets::decode_equipment(payload)
            .ok()
            .map(SessionEvent::Equipment),
        packets::OPCODE_OPEN_BANK if payload.is_empty() => Some(SessionEvent::OpenBank),
        rs2009_protocol::music_tracks::UNLOCKS => {
            rs2009_protocol::music_tracks::decode(payload).map(SessionEvent::Music)
        }
        rs2009_protocol::options::OPCODE => {
            rs2009_protocol::options::Options::decode(payload).map(SessionEvent::Options)
        }
        rs2009_protocol::bank::STATUS => serde_json::from_slice(payload)
            .ok()
            .map(SessionEvent::BankStatus),
        packets::OPCODE_BANK => packets::decode_bank(payload).ok().map(SessionEvent::Bank),
        packets::OPCODE_DIALOGUE => packets::decode_dialogue(payload)
            .ok()
            .map(SessionEvent::Dialogue),
        packets::OPCODE_SHOP => packets::decode_shop(payload)
            .ok()
            .map(|(npc_index, entries)| SessionEvent::Shop { npc_index, entries }),
        packets::OPCODE_TRADE_REQUEST_IN => packets::decode_trade_request_in(payload)
            .ok()
            .map(SessionEvent::TradeRequest),
        packets::OPCODE_TRADE_UPDATE => packets::decode_trade_update(payload)
            .ok()
            .map(SessionEvent::Trade),
        packets::OPCODE_TRADE_CLOSE => Some(SessionEvent::TradeClose),
        rs2009_protocol::diary::JOURNAL => serde_json::from_slice(payload)
            .ok()
            .map(SessionEvent::Diaries),
        packets::OPCODE_QUEST_LIST => packets::decode_quest_list(payload)
            .ok()
            .map(SessionEvent::QuestList),
        packets::OPCODE_OBJECTS => packets::decode_object_list(payload)
            .ok()
            .map(SessionEvent::ObjectList),
        packets::OPCODE_OBJECT_UPDATE => packets::decode_object_update(payload)
            .ok()
            .map(SessionEvent::ObjectUpdate),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_protocol::packets::NpcView;

    #[test]
    fn npc_sequence_event_requires_exact_valid_payload() {
        let action = packets::NpcSequence {
            index: 7,
            npc_id: 7133,
            generation: 123,
            sequence: 8754,
            delay: 2,
            x: 3200,
            y: 3201,
            plane: 1,
            death: false,
        };
        let frame = action.frame();
        assert_eq!(
            decode_event(frame[0], &frame[1..]),
            Some(SessionEvent::NpcSequence(action))
        );
        assert_eq!(decode_event(frame[0], &frame[1..21]), None);
        let mut invalid = frame[1..].to_vec();
        invalid[20] = 2;
        assert_eq!(decode_event(frame[0], &invalid), None);
    }

    #[test]
    fn magic_book_event_requires_a_known_book() {
        use rs2009_protocol::magic::{LUNAR, OPCODE_BOOK};
        assert_eq!(
            decode_event(OPCODE_BOOK, &[LUNAR]),
            Some(SessionEvent::Spellbook(LUNAR))
        );
        for payload in [&[][..], &[3], &[1, 0]] {
            assert_eq!(decode_event(OPCODE_BOOK, payload), None);
        }
    }

    #[test]
    fn event_decoding_of_all_frame_kinds() {
        let frame = packets::encode_message("hi there");
        let msg = decode_event(packets::OPCODE_MESSAGE, &frame[1..]).unwrap();
        assert_eq!(msg, SessionEvent::Message("hi there".into()));

        let energy = decode_event(packets::OPCODE_RUN_ENERGY, &[77]).unwrap();
        assert_eq!(energy, SessionEvent::RunEnergy(77));

        let overlay = decode_event(packets::OPCODE_OVERLAY, &[96]).unwrap();
        assert_eq!(overlay, SessionEvent::Overlay(96));

        let skill = decode_event(
            packets::OPCODE_SKILLS,
            &packets::encode_skill_update(0, 9, 1234)[1..],
        )
        .unwrap();
        assert_eq!(
            skill,
            SessionEvent::Skill {
                skill: 0,
                level: 9,
                xp: 1234
            }
        );

        let region = decode_event(
            packets::OPCODE_REGION,
            &packets::encode_region(3222, 3218, 0)[1..],
        )
        .unwrap();
        assert_eq!(
            region,
            SessionEvent::Region {
                x: 3222,
                y: 3218,
                plane: 0
            }
        );

        let npcs = vec![NpcView {
            index: 1,
            npc_id: 1,
            x: 3218,
            y: 3242,
            plane: 0,
            hp_pct: 100,
            talkable: 0,
        }];
        let list = decode_event(
            packets::OPCODE_NPC_LIST,
            &packets::encode_npc_list(&npcs)[1..],
        )
        .unwrap();
        assert_eq!(list, SessionEvent::NpcList(npcs));

        let view = packets::TradeView {
            stage: 0,
            partner: "bob".into(),
            my_offers: vec![packets::TradeItemView {
                item_id: 995,
                amount: 10,
                name: "Coins".into(),
            }],
            their_offers: Vec::new(),
            my_accepted: false,
            their_accepted: false,
        };
        let trade = decode_event(
            packets::OPCODE_TRADE_UPDATE,
            &packets::encode_trade_update(&view)[1..],
        )
        .unwrap();
        assert_eq!(trade, SessionEvent::Trade(view));
        assert_eq!(
            decode_event(packets::OPCODE_TRADE_CLOSE, &[]).unwrap(),
            SessionEvent::TradeClose
        );
        assert_eq!(
            decode_event(
                packets::OPCODE_TRADE_REQUEST_IN,
                &packets::encode_trade_request_in("alice")[1..]
            )
            .unwrap(),
            SessionEvent::TradeRequest("alice".into())
        );
    }

    #[test]
    fn ground_item_event_decoding() {
        let item = rs2009_protocol::packets::GroundItemView {
            x: 3222,
            y: 3219,
            plane: 0,
            item_id: 526,
            amount: 1,
        };
        let list = decode_event(
            packets::OPCODE_GROUND_ITEM_LIST,
            &packets::encode_ground_item_list(&[item])[1..],
        )
        .unwrap();
        assert_eq!(list, SessionEvent::GroundItemList(vec![item]));

        let spawn = decode_event(
            packets::OPCODE_GROUND_ITEM_SPAWN,
            &packets::encode_ground_item_spawn(&item)[1..],
        )
        .unwrap();
        assert_eq!(spawn, SessionEvent::GroundItemSpawn(item));

        let remove = decode_event(
            packets::OPCODE_GROUND_ITEM_REMOVE,
            &packets::encode_ground_item_remove(3222, 3219, 526)[1..],
        )
        .unwrap();
        assert_eq!(
            remove,
            SessionEvent::GroundItemRemove {
                x: 3222,
                y: 3219,
                item_id: 526
            }
        );
    }

    #[test]
    fn spell_action_preserves_server_sounds_and_delays() {
        let action = packets::SpellSequence {
            sequence: 711,
            cast_sound: 160,
            impact_sound: 161,
            cast_delay: 20,
            impact_delay: 320,
            repeats: 1,
        };
        assert_eq!(
            decode_event(packets::OPCODE_SPELL_SEQUENCE, &action.frame()[1..]),
            Some(SessionEvent::SpellSequence(action))
        );
        assert!(decode_event(packets::OPCODE_SPELL_SEQUENCE, &[0; 11]).is_none());
    }

    #[test]
    fn positional_effect_and_silent_spell_animation_decode_strictly() {
        let effect = packets::PositionalEffect {
            sound: 227,
            x: 3200,
            y: 3201,
            plane: 2,
            radius: 8,
            repeats: 1,
            delay: 320,
        };
        assert_eq!(
            decode_event(packets::OPCODE_POSITIONAL_EFFECT, &effect.frame()[1..]),
            Some(SessionEvent::PositionalEffect(effect))
        );
        for payload in [&[][..], &[0; 10], &[0; 11], &[0; 12]] {
            assert!(decode_event(packets::OPCODE_POSITIONAL_EFFECT, payload).is_none());
        }
        let mut bad = effect.frame()[1..].to_vec();
        bad[6] = 4;
        assert!(decode_event(packets::OPCODE_POSITIONAL_EFFECT, &bad).is_none());
        assert_eq!(
            decode_event(packets::OPCODE_SPELL_ANIMATION, &[2, 199]),
            Some(SessionEvent::SpellAnimation(711))
        );
        for payload in [&[][..], &[2], &[2, 199, 0]] {
            assert!(decode_event(packets::OPCODE_SPELL_ANIMATION, payload).is_none());
        }
    }

    #[test]
    fn unknown_opcode_is_ignored() {
        assert!(decode_event(200, &[1, 2, 3]).is_none());
    }
}

#[cfg(test)]
mod curse_of_zaros_tests {
    use super::*;
    #[test]
    fn curse_of_zaros_packet_dispatch() {
        assert!(matches!(
            decode_event(packets::OPCODE_CURSE_OF_ZAROS_VIEW, &[3, 7]),
            Some(SessionEvent::CurseOfZarosView(packets::CurseOfZarosView {
                path: 3,
                spoken: 7
            }))
        ));
        assert!(decode_event(packets::OPCODE_CURSE_OF_ZAROS_VIEW, &[4, 0]).is_none());
    }
}

#[test]
fn npc_hit_decodes_explicit_transport() {
    let hit = packets::NpcHit {
        index: 7,
        npc_id: 1,
        generation: 8,
        serial: 17,
        x: 3200,
        y: 3200,
        plane: 0,
        primary: (0, 0),
        secondary: Some((2, 2)),
        health: 127,
    };
    let frame = hit.frame();
    assert!(
        matches!(decode_event(frame[0], &frame[1..]), Some(SessionEvent::NpcHit(h)) if h == hit)
    );
}
