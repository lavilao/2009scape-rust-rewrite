//! TCP layer: the three listeners and per-connection flows.
//!
//! * game port (43594): login handshake → login block → session loop
//! * world list port (5555): single request/response (opcode 255)
//! * JS5 port (43593): see [`crate::js5_fileserver`]
//!
//! Post-login frame format (rev 530 family, plain mode):
//! incoming `[opcode(decipher)][size u8]` where size 0 means the real size
//! is a u16 following; outgoing `[opcode(encipher, +50 rule)][size u8][payload]`.
//!
//! Each session splits its socket into a reader half (this task) and a
//! writer task fed by an unbounded channel. The world tick loop pushes
//! frames (NPC updates, positions, chat) into every player's channel, the
//! writer task applies the ISAAC opcode obfuscation and flushes the socket.

use crate::login_service::{
    encode_login_failure, encode_login_success, failure_code_for, LoginAttempt, LoginSession,
};
use crate::world::WorldStateHandle;
use crate::SKILL_COUNT;
use rand::Rng;
use rs2009_config::ClientConfig;
use rs2009_db::accounts::LoginResult;
use rs2009_protocol::isaac::IsaacCipher;
use rs2009_protocol::login::{
    decode_handshake, encode_server_seed_reply, response_code, HandshakeFrame,
};
use rs2009_protocol::packets;
use rs2009_protocol::{
    decode_singleplayer_world_list, encode_singleplayer_world_list, PacketReader,
};
use std::io::ErrorKind;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tracing::{info, warn};

#[derive(Debug, Error)]
pub enum NetError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol error: {0}")]
    Protocol(#[from] rs2009_protocol::ProtocolError),
    #[error("db error: {0}")]
    Db(#[from] rs2009_db::DbError),
    #[error("server error: {0}")]
    Server(String),
}

/// The three bound listeners.
pub struct Listeners {
    pub game: TcpListener,
    pub wl: TcpListener,
    pub js5: TcpListener,
    pub(crate) rt4: Option<crate::rt4::Endpoint>,
}

impl Listeners {
    pub async fn bind(cfg: &ClientConfig) -> std::io::Result<Self> {
        Self::bind_address([0, 0, 0, 0], cfg).await
    }

    /// The bundled singleplayer launcher never exposes no-auth accounts on the LAN.
    pub async fn bind_local(cfg: &ClientConfig) -> std::io::Result<Self> {
        Self::bind_address([127, 0, 0, 1], cfg).await
    }

    async fn bind_address(address: [u8; 4], cfg: &ClientConfig) -> std::io::Result<Self> {
        let bind = |port| std::net::SocketAddr::from((address, port));
        let game = TcpListener::bind(bind(cfg.server_port)).await?;
        let wl = TcpListener::bind(bind(cfg.wl_port)).await?;
        let js5 = TcpListener::bind(bind(cfg.js5_port)).await?;
        Ok(Self {
            game,
            wl,
            js5,
            rt4: None,
        })
    }
    pub async fn enable_rt4(
        &mut self,
        port: u16,
        key_path: &std::path::Path,
    ) -> Result<(), NetError> {
        let key = rs2009_protocol::rt4::login::private_key(key_path)?;
        let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
        info!(
            port = listener.local_addr()?.port(),
            "RT4 game and JS5 listening on loopback"
        );
        self.rt4 = Some(crate::rt4::Endpoint {
            listener,
            key: std::sync::Arc::new(key),
        });
        Ok(())
    }

    /// Binds all three on ephemeral ports (tests).
    pub async fn bind_ephemeral() -> std::io::Result<Self> {
        let cfg = ClientConfig {
            server_port: 0,
            wl_port: 0,
            js5_port: 0,
            ..Default::default()
        };
        Self::bind(&cfg).await
    }

    /// Actual bound ports (game, world list, JS5).
    pub fn local_ports(&self) -> (u16, u16, u16) {
        (
            self.game.local_addr().expect("game listener addr").port(),
            self.wl.local_addr().expect("wl listener addr").port(),
            self.js5.local_addr().expect("js5 listener addr").port(),
        )
    }
}

/// World list port: read `[255]`, answer the single-world list.
pub async fn handle_wl_connection(
    mut stream: TcpStream,
    world: WorldStateHandle,
) -> Result<(), NetError> {
    let mut buf = [0u8; 1];
    match stream.read_exact(&mut buf).await {
        Ok(_) => {}
        Err(err) if err.kind() == ErrorKind::UnexpectedEof => return Ok(()),
        Err(err) => return Err(err.into()),
    }
    if buf[0] != 255 {
        stream.write_all(&[6]).await?;
        return Ok(());
    }
    let (world_id, activity, members, players) = {
        let w = world.read().await;
        (
            w.props.world_id,
            w.props.activity.clone(),
            w.props.members,
            w.player_count(),
        )
    };
    let bytes = encode_singleplayer_world_list(world_id, &activity, members, players as u16);
    stream.write_all(&bytes).await?;
    Ok(())
}

/// Game port: handshake → seed → login block → session loop.
pub async fn handle_game_connection(
    stream: TcpStream,
    world: WorldStateHandle,
) -> Result<(), NetError> {
    let mut stream = stream;

    // ---- step 1: handshake [14][name_hash]
    let mut header = [0u8; 2];
    match stream.read_exact(&mut header).await {
        Ok(_) => {}
        Err(err) if err.kind() == ErrorKind::UnexpectedEof => return Ok(()),
        Err(err) => return Err(err.into()),
    }
    match decode_handshake(&header)? {
        HandshakeFrame::LoginChallenge => {}
        HandshakeFrame::Js5Update { .. } => {
            stream.write_all(&[0]).await?;
            return Ok(());
        }
        HandshakeFrame::WorldListQuery => {
            let (world_id, activity, members, players) = {
                let w = world.read().await;
                (
                    w.props.world_id,
                    w.props.activity.clone(),
                    w.props.members,
                    w.player_count(),
                )
            };
            let bytes =
                encode_singleplayer_world_list(world_id, &activity, members, players as u16);
            stream.write_all(&bytes).await?;
            return Ok(());
        }
    }

    // ---- step 2: exchange session keys [0][server_seed]
    let server_seed: u64 = rand::thread_rng().gen();
    stream
        .write_all(&encode_server_seed_reply(server_seed))
        .await?;

    // ---- step 3: login block [flag][size][block]
    let mut flag = [0u8; 1];
    stream.read_exact(&mut flag).await?;
    let size = match flag[0] {
        16 => {
            let mut sz = [0u8; 2];
            stream.read_exact(&mut sz).await?;
            u16::from_be_bytes(sz) as usize
        }
        18 => {
            let mut sz = [0u8; 1];
            stream.read_exact(&mut sz).await?;
            sz[0] as usize
        }
        other => {
            warn!(flag = other, "invalid login flag");
            stream
                .write_all(&encode_login_failure(response_code::INVALID_USERNAME))
                .await?;
            return Ok(());
        }
    };
    let mut block_bytes = vec![0u8; size];
    stream.read_exact(&mut block_bytes).await?;
    let block = match rs2009_protocol::login::LoginBlock::decode_block(flag[0], &block_bytes) {
        Ok(block) => block,
        Err(err) => {
            warn!(error = %err, "undecodable login block");
            stream
                .write_all(&encode_login_failure(response_code::INVALID_USERNAME))
                .await?;
            return Ok(());
        }
    };
    // client must echo our server seed
    if block.server_key != server_seed {
        warn!("server seed mismatch; dropping login");
        stream
            .write_all(&encode_login_failure(response_code::LOGIN_SERVER_OFFLINE))
            .await?;
        return Ok(());
    }
    let attempt = LoginAttempt { block };
    if let Err(err) = attempt.validate() {
        warn!(error = %err, "invalid login attempt");
        stream
            .write_all(&encode_login_failure(response_code::INVALID_USERNAME))
            .await?;
        return Ok(());
    }

    // ---- step 4: authenticate via db
    let (result, message) = {
        let mut w = world.write().await;
        if w.players
            .keys()
            .any(|n| n.eq_ignore_ascii_case(&attempt.block.username))
        {
            drop(w);
            stream.write_all(&[5]).await?;
            return Ok(());
        }
        w.login_player(&attempt.block.username, &attempt.block.password)
            .map_err(|e| NetError::Server(e.to_string()))?
    };
    let account = match &result {
        LoginResult::LoggedIn(a) => a.clone(),
        LoginResult::AutoCreated(a) => a.clone(),
        LoginResult::Failed(_) => {
            let missing = matches!(
                result,
                LoginResult::Failed(rs2009_db::accounts::AuthOutcome::NoSuchUser)
            );
            stream
                .write_all(&encode_login_failure(failure_code_for(missing)))
                .await?;
            return Ok(());
        }
    };

    // ---- step 5: success frame + session setup
    let rights_byte = match account.rights {
        rs2009_db::accounts::Rights::Admin => 2,
        rs2009_db::accounts::Rights::Moderator => 1,
        rs2009_db::accounts::Rights::Player => 0,
    };
    stream
        .write_all(&encode_login_success(rights_byte, 0))
        .await?;

    let session = LoginSession {
        username: account.username.clone(),
        password: attempt.block.password.clone(),
        server_seed,
        client_key: attempt.block.client_key,
    };
    let mut decode_cipher = session.decode_cipher();
    let mut encode_cipher = session.encode_cipher();

    info!(username = %session.username, "player logged in");

    // ---- step 6: initial packets (welcome, energy, skills, region, NPCs)
    send_frame(
        &mut stream,
        &mut encode_cipher,
        &packets::encode_message(&message),
    )
    .await?;
    send_frame(
        &mut stream,
        &mut encode_cipher,
        &packets::encode_run_energy(100),
    )
    .await?;
    let (position, npc_list, ground_list, object_list, intro_frame, overlay) = {
        let w = world.read().await;
        let player = w
            .players
            .get(&session.username)
            .expect("player just logged in");
        (
            player.position,
            w.npc_list_frame_for(player.position),
            w.ground_item_list_frame(),
            w.object_list_frame(),
            crate::world::WorldState::intro_frame(player),
            crate::lights::overlay(player.position, &player.inventory, &player.equipment),
        )
    };
    send_frame(
        &mut stream,
        &mut encode_cipher,
        &packets::encode_region(position.x, position.y, position.plane),
    )
    .await?;
    send_frame(
        &mut stream,
        &mut encode_cipher,
        &packets::encode_overlay(overlay),
    )
    .await?;
    send_frame(&mut stream, &mut encode_cipher, &intro_frame).await?;
    send_frame(&mut stream, &mut encode_cipher, &npc_list).await?;
    send_frame(&mut stream, &mut encode_cipher, &ground_list).await?;
    send_frame(&mut stream, &mut encode_cipher, &object_list).await?;
    let (inv_frame, equip_frame) = {
        let w = world.read().await;
        let player = w
            .players
            .get(&session.username)
            .expect("player just logged in");
        let inv = crate::world::WorldState::inventory_views(player, &w.item_defs);
        let equip = crate::world::WorldState::equipment_views(player, &w.item_defs);
        (
            packets::encode_inventory(&inv),
            packets::encode_equipment(&equip),
        )
    };
    send_frame(&mut stream, &mut encode_cipher, &inv_frame).await?;
    send_frame(&mut stream, &mut encode_cipher, &equip_frame).await?;
    for skill in 0..SKILL_COUNT {
        let (level, xp) = {
            let w = world.read().await;
            let player = w
                .players
                .get(&session.username)
                .expect("player just logged in");
            (
                player.skills.levels()[skill],
                player.skills.xp[skill] as i32,
            )
        };
        send_frame(
            &mut stream,
            &mut encode_cipher,
            &packets::encode_skill_update(skill, level, xp),
        )
        .await?;
    }
    // quest journal snapshot on login
    {
        let w = world.read().await;
        let player = w
            .players
            .get(&session.username)
            .expect("player just logged in");
        let mut options = player.client_options.unwrap_or_default();
        options.one_button = player.appearance.one_button_mouse;
        send_frame(&mut stream, &mut encode_cipher, &options.frame()).await?;
        let views: Vec<packets::QuestView> = crate::quests::QUESTS
            .iter()
            .map(|q| packets::QuestView {
                quest: q.id,
                stage: *player.quests.get(&q.id).unwrap_or(&0),
                name: q.name.to_string(),
            })
            .collect();
        send_frame(
            &mut stream,
            &mut encode_cipher,
            &packets::encode_quest_list(&views),
        )
        .await?;
    }

    // ---- step 7: register the outbound channel + writer task, then the
    // session read loop.
    let (tx, rx) = mpsc::unbounded_channel::<Vec<u8>>();
    {
        let mut w = world.write().await;
        if !w.attach_session(&session.username, tx.clone()) {
            warn!(username = %session.username, "player vanished before session attach");
            return Ok(());
        }
        w.send_diaries(&session.username);
    }
    let (read_half, write_half) = stream.into_split();
    let writer = tokio::spawn(async move {
        let mut write_half = write_half;
        let mut cipher = encode_cipher;
        let mut rx = rx;
        while let Some(frame) = rx.recv().await {
            if send_frame(&mut write_half, &mut cipher, &frame)
                .await
                .is_err()
            {
                break;
            }
        }
    });

    let result = session_loop(read_half, &mut decode_cipher, &session.username, &world).await;

    // teardown: writer ends when every sender drops (world + local tx)
    drop(tx);
    {
        let mut w = world.write().await;
        let _ = w.logout_player(&session.username);
    }
    writer.abort();
    info!(username = %session.username, "session closed");
    result
}

/// Reads and dispatches frames until the client disconnects or logs out.
async fn session_loop(
    mut stream: tokio::net::tcp::OwnedReadHalf,
    decode_cipher: &mut IsaacCipher,
    username: &str,
    world: &WorldStateHandle,
) -> Result<(), NetError> {
    loop {
        // [opcode(decipher)][size u8] (0 => u16 size follows)
        let mut header = [0u8; 2];
        match stream.read_exact(&mut header).await {
            Ok(_) => {}
            Err(err) if err.kind() == ErrorKind::UnexpectedEof => break,
            Err(err) => return Err(err.into()),
        }
        let opcode = decode_cipher.decode_opcode(header[0]);
        let mut size = header[1] as usize;
        if size == 0 {
            let mut sz = [0u8; 2];
            stream.read_exact(&mut sz).await?;
            size = u16::from_be_bytes(sz) as usize;
        }
        let mut payload = vec![0u8; size];
        if size > 0 {
            stream.read_exact(&mut payload).await?;
        }

        match opcode {
            rs2009_protocol::diary::CLAIM => {
                if let [tier] = payload.as_slice() {
                    world.write().await.claim_diary(username, *tier);
                }
            }
            packets::OPCODE_LOGOUT => {
                // the teardown in handle_game_connection saves the player
                info!(username, "player logged out");
                return Ok(());
            }
            rs2009_protocol::trails::OPCODE_EMOTE => {
                match rs2009_protocol::trails::decode_emote(&payload) {
                    Ok(sequence) => world.write().await.trail_emote(username, sequence),
                    Err(err) => warn!(username, err, "bad emote"),
                }
            }
            packets::OPCODE_TUTORIAL_INPUT => match packets::decode_tutorial_input(&payload) {
                Ok(input) => world.write().await.tutorial_input(username, input),
                Err(err) => warn!(username, err, "bad tutorial input"),
            },
            packets::OPCODE_CHARACTER_DESIGN => match packets::decode_character_design(&payload) {
                Ok(design) => world
                    .write()
                    .await
                    .finish_character_design(username, design),
                Err(err) => warn!(username, err, "bad character design"),
            },
            packets::OPCODE_WALK => match packets::decode_walk(&payload) {
                Ok((x, y, run)) => {
                    let mut w = world.write().await;
                    w.set_walk_target(username, x, y, run);
                }
                Err(err) => warn!(username, err, "bad walk payload"),
            },
            packets::OPCODE_CHAT => match packets::decode_chat(&payload) {
                Ok(text) => {
                    let mut w = world.write().await;
                    w.chat(username, &text);
                }
                Err(err) => warn!(username, err, "bad chat payload"),
            },
            packets::OPCODE_ATTACK_NPC => match packets::decode_attack_npc(&payload) {
                Ok(index) => {
                    let mut w = world.write().await;
                    // attack clicks on sheep/cows convert to shear/milk when
                    // the player carries the tool; other talkables never
                    // receive attacks from a matching client
                    w.attack_npc(username, index);
                }
                Err(err) => warn!(username, err, "bad attack payload"),
            },
            rs2009_protocol::capes::OPEN_SHOP => {
                if let Ok(bytes) = payload.as_slice().try_into() {
                    world
                        .write()
                        .await
                        .cape_shop(username, u16::from_be_bytes(bytes));
                }
            }
            packets::OPCODE_NPC_TALK => match packets::decode_npc_talk(&payload) {
                Ok(index) => {
                    let mut w = world.write().await;
                    if !w.talk_to(username, index) {
                        tracing::debug!(username, index, "talk target missing");
                    }
                }
                Err(err) => warn!(username, err, "bad npc talk payload"),
            },
            packets::OPCODE_PICKPOCKET => match packets::decode_pickpocket(&payload) {
                Ok(index) => {
                    let mut w = world.write().await;
                    if !w.pickpocket(username, index) {
                        tracing::debug!(username, index, "pickpocket missed");
                    }
                }
                Err(err) => warn!(username, err, "bad pickpocket payload"),
            },
            packets::OPCODE_PICKUP => match packets::decode_pickup(&payload) {
                Ok((x, y, item_id)) => {
                    let mut w = world.write().await;
                    if !w.pickup_item(username, x, y, item_id) {
                        tracing::debug!(username, x, y, item_id, "pickup missed");
                    } else {
                        w.send_item_panels(username);
                    }
                }
                Err(err) => warn!(username, err, "bad pickup payload"),
            },
            packets::OPCODE_ITEM_ACTION => match packets::decode_item_action(&payload) {
                Ok((slot, action)) => {
                    let mut w = world.write().await;
                    w.item_action(username, slot, action);
                }
                Err(err) => warn!(username, err, "bad item action payload"),
            },
            packets::OPCODE_USE_ITEM_ON_ITEM => match packets::decode_use_item_on_item(&payload) {
                Ok((used, target)) => {
                    let mut w = world.write().await;
                    if !w.use_item_on_item(username, used, target) {
                        tracing::debug!(username, used, target, "item-on-item refused");
                    }
                }
                Err(err) => warn!(username, err, "bad item-on-item payload"),
            },
            rs2009_protocol::options::OPCODE => {
                if let Some(options) = rs2009_protocol::options::Options::decode(&payload) {
                    if let Some(player) = world.write().await.players.get_mut(username) {
                        player.client_options = Some(options);
                        player.appearance.one_button_mouse = options.one_button;
                    }
                }
            }
            rs2009_protocol::bank::CONTROL => {
                if let Ok(action) = serde_json::from_slice(&payload) {
                    world.write().await.bank_control(username, action);
                }
            }
            packets::OPCODE_BANK_ACTION => match packets::decode_bank_action(&payload) {
                Ok((slot, action)) => {
                    let mut w = world.write().await;
                    w.bank_action(username, slot, action);
                }
                Err(err) => warn!(username, err, "bad bank action payload"),
            },
            packets::OPCODE_DIALOGUE_CHOICE => match packets::decode_dialogue_choice(&payload) {
                Ok(option) => {
                    let mut w = world.write().await;
                    w.dialogue_choice(username, option);
                }
                Err(err) => warn!(username, err, "bad dialogue choice payload"),
            },
            packets::OPCODE_SHOP_ACTION => match packets::decode_shop_action(&payload) {
                Ok((npc_index, item, amount, buy)) => {
                    let mut w = world.write().await;
                    if !w.shop_action(username, npc_index, item, amount, buy) {
                        tracing::debug!(username, npc_index, item, "shop action refused");
                    }
                }
                Err(err) => warn!(username, err, "bad shop action payload"),
            },
            packets::OPCODE_OBJECT_ACTION => match packets::decode_object_action(&payload) {
                Ok((x, y)) => {
                    let mut w = world.write().await;
                    if !w.object_action(username, x, y) {
                        tracing::debug!(username, x, y, "object action missed");
                    }
                }
                Err(err) => warn!(username, err, "bad object action payload"),
            },
            packets::OPCODE_TRADE_REQUEST => match packets::decode_trade_request(&payload) {
                Ok(target) => {
                    let mut w = world.write().await;
                    if !w.request_trade(username, &target) {
                        tracing::debug!(username, %target, "trade request refused");
                    }
                }
                Err(err) => warn!(username, err, "bad trade request payload"),
            },
            packets::OPCODE_TRADE_ACTION => match packets::decode_trade_action(&payload) {
                Ok((action, index, amount)) => {
                    let mut w = world.write().await;
                    if !w.trade_action(username, action, index, amount) {
                        tracing::debug!(username, action, index, "trade action refused");
                    }
                }
                Err(err) => warn!(username, err, "bad trade action payload"),
            },
            _ => {
                tracing::debug!(opcode, size, "unhandled opcode");
            }
        }
    }
    Ok(())
}

/// Sends one frame with the ISAAC-encrypted opcode.
pub async fn send_frame<W>(
    stream: &mut W,
    encode_cipher: &mut IsaacCipher,
    frame: &[u8],
) -> std::io::Result<()>
where
    W: tokio::io::AsyncWrite + Unpin,
{
    use tokio::io::AsyncWriteExt;
    let opcode = frame[0];
    let payload = &frame[1..];
    let mut wire = vec![encode_cipher.encode_opcode(opcode)];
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

/// Convenience used by tests/smoke: decode a whole world-list response buffer.
pub fn parse_world_list(bytes: &[u8]) -> Result<rs2009_protocol::WorldEntry, NetError> {
    let (_, entry) = decode_singleplayer_world_list(bytes).map_err(NetError::from)?;
    Ok(entry)
}

#[allow(dead_code)]
fn _touch_reader() {
    let _ = PacketReader::new(&[]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn frame_encoding_over_loopback() {
        // Bind an ephemeral listener, connect, send one frame, read it back.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let mut client = TcpStream::connect(addr).await.unwrap();
        let (server, _) = listener.accept().await.unwrap();

        let frame = packets::encode_message("hi");
        tokio::spawn(async move {
            let mut server = server;
            let mut cipher = IsaacCipher::new([1, 2, 3, 4]);
            send_frame(&mut server, &mut cipher, &frame).await.unwrap();
        });

        let mut buf = Vec::new();
        client.read_to_end(&mut buf).await.unwrap();
        // opcode obfuscated with cipher [1,2,3,4]
        let mut cipher = IsaacCipher::new([1, 2, 3, 4]);
        let wire_opcode = buf[0];
        assert_eq!(cipher.decode_opcode(wire_opcode), packets::OPCODE_MESSAGE);
        // frame = [opcode][payload jagstr "hi" + 10] -> wrapper size byte = 3
        assert_eq!(buf[1], 3, "payload len ('h','i',terminator)");
        assert_eq!(&buf[2..], &[b'h', b'i', 10]);
    }

    #[tokio::test]
    async fn empty_payload_uses_extended_length() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let mut client = TcpStream::connect(addr).await.unwrap();
        let (server, _) = listener.accept().await.unwrap();

        let frame = packets::encode_trade_close();
        tokio::spawn(async move {
            let mut server = server;
            let mut cipher = IsaacCipher::new([1, 2, 3, 4]);
            send_frame(&mut server, &mut cipher, &frame).await.unwrap();
        });

        let mut buf = Vec::new();
        client.read_to_end(&mut buf).await.unwrap();
        assert_eq!(buf.len(), 4);
        assert_eq!(buf[1], 0, "zero byte selects the extended length");
        assert_eq!(&buf[2..], &[0, 0], "empty two-byte length");
        let mut cipher = IsaacCipher::new([1, 2, 3, 4]);
        assert_eq!(cipher.decode_opcode(buf[0]), packets::OPCODE_TRADE_CLOSE);
    }

    #[test]
    fn world_list_parse_helper() {
        let bytes = encode_singleplayer_world_list(1, "2009Scape Classic.", true, 2);
        let entry = parse_world_list(&bytes).unwrap();
        assert_eq!(entry.players, 2);
    }
}
