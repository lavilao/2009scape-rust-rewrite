//! Headless 2009Scape protocol client (rev 530 family).
//!
//! This is NOT the graphics client — that remains the original `client.jar`
//! (launched by `rs2009-launcher`). This crate exercises the wire protocol
//! end-to-end as a smoke test of the Rust server:
//!
//! 1. JS5: handshake `[15][530]` → `[0]`, then request a few files and
//!    validate the chunked response framing.
//! 2. World list: `[255]` → parse the single-world entry.
//! 3. Login: `[14][name_hash]` → `[0][server_seed]` → login block (plain
//!    mode) → `[2][rights][flagged]` → read the ISAAC-encoded initial
//!    packets (welcome message, run energy, skills) → send logout `[104]`.
//!
//! Cipher note: the client's outgoing opcodes use the plain-seed stream
//! (`IsaacCipher::decode_cipher`) while incoming opcodes use the +50 stream
//! (`IsaacCipher::encode_cipher`) — the mirrors of the server's pair.

use rs2009_protocol::buffer::PacketReader;
use rs2009_protocol::isaac::IsaacCipher;
use rs2009_protocol::js5::{decode_js5_request, Js5Request, JS5_CHUNK_SIZE};
use rs2009_protocol::login::{HandshakeFrame, LoginBlock, LoginBlockBuilder};
use rs2009_protocol::packets;
use rs2009_protocol::{
    decode_handshake, decode_singleplayer_world_list, WorldEntry, CLIENT_REVISION,
    OPCODE_LOGIN_HANDSHAKE, OPCODE_LOGIN_NEW, OPCODE_WORLD_LIST,
};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("protocol error: {0}")]
    Protocol(#[from] rs2009_protocol::ProtocolError),
    #[error("server replied with login code {0}")]
    LoginRejected(u8),
    #[error("unexpected packet: opcode {opcode}, size {size}")]
    UnexpectedPacket { opcode: u8, size: usize },
    #[error("JS5 response malformed: {0}")]
    BadJs5(String),
    #[error("world list request rejected: status {0}")]
    WorldListRejected(u8),
}

/// Result summary of a full smoke run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmokeSummary {
    pub world: WorldEntry,
    pub login_rights: u8,
    pub login_flagged: u8,
    pub welcome_message: String,
    pub run_energy: u8,
    pub js5_files_ok: usize,
    pub skills_seen: usize,
}

/// JS5 flow: handshake, then request `count` files (index/file pairs from
/// the reference table area). Returns the number of well-framed responses.
pub async fn run_js5_flow(host: &str, js5_port: u16, count: usize) -> Result<usize, ClientError> {
    let mut stream = TcpStream::connect((host, js5_port)).await?;
    // handshake [15][revision u32]
    let mut handshake = vec![15u8];
    handshake.extend_from_slice(&CLIENT_REVISION.to_be_bytes());
    stream.write_all(&handshake).await?;
    let mut status = [0u8; 1];
    stream.read_exact(&mut status).await?;
    if status[0] != 0 {
        return Err(ClientError::BadJs5(format!(
            "handshake status {}",
            status[0]
        )));
    }

    let mut ok = 0;
    for i in 0..count {
        // request index (i % 4), file i
        let request = Js5Request {
            priority: 1,
            index: (i % 4) as u8,
            file: i as u16,
        };
        let raw = {
            let f = request.file.to_be_bytes();
            [request.priority, request.index, f[0], f[1]]
        };
        stream.write_all(&raw).await?;
        read_js5_response(&mut stream, &request).await?;
        ok += 1;
    }
    Ok(ok)
}

/// Reads one full chunked JS5 response and validates the framing.
async fn read_js5_response(
    stream: &mut TcpStream,
    request: &Js5Request,
) -> Result<Vec<u8>, ClientError> {
    let mut header = [0u8; 7];
    stream.read_exact(&mut header).await?;
    let index = header[0];
    let file = u16::from_be_bytes([header[1], header[2]]);
    let compression = header[3];
    let length = ((header[4] as usize) << 16) | ((header[5] as usize) << 8) | header[6] as usize;
    if index != request.index || file != request.file {
        return Err(ClientError::BadJs5(format!(
            "index/file mismatch: got {index}/{file}, want {}/{}",
            request.index, request.file
        )));
    }
    if compression > 2 {
        return Err(ClientError::BadJs5(format!("compression {compression}")));
    }
    // payload arrives in chunks: [chunk_idx u8] + <=512 bytes each
    let mut body = Vec::with_capacity(length);
    let mut expected_chunk = 0u8;
    while body.len() < length {
        let mut chunk_header = [0u8; 1];
        stream.read_exact(&mut chunk_header).await?;
        if chunk_header[0] != expected_chunk {
            return Err(ClientError::BadJs5(format!(
                "chunk index {} != {expected_chunk}",
                chunk_header[0]
            )));
        }
        expected_chunk = expected_chunk.wrapping_add(1);
        let take = JS5_CHUNK_SIZE.min(length - body.len());
        let mut chunk = vec![0u8; take];
        stream.read_exact(&mut chunk).await?;
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// World list flow: `[255]` → parsed world entry.
pub async fn run_worldlist_flow(host: &str, wl_port: u16) -> Result<WorldEntry, ClientError> {
    let mut stream = TcpStream::connect((host, wl_port)).await?;
    stream.write_all(&[OPCODE_WORLD_LIST]).await?;
    // response: [status u8][payload_len u16][payload]
    let mut header = [0u8; 3];
    stream.read_exact(&mut header).await?;
    let payload_len = u16::from_be_bytes([header[1], header[2]]) as usize;
    let mut payload = vec![0u8; payload_len];
    stream.read_exact(&mut payload).await?;
    let mut full = Vec::with_capacity(3 + payload_len);
    full.extend_from_slice(&header);
    full.extend_from_slice(&payload);
    if header[0] != 0 {
        return Err(ClientError::WorldListRejected(header[0]));
    }
    let (status, entry) = decode_singleplayer_world_list(&full)?;
    if status != 0 {
        return Err(ClientError::WorldListRejected(status));
    }
    Ok(entry)
}

/// Summary of a completed login session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginSummary {
    pub rights: u8,
    pub flagged: u8,
    pub welcome_message: String,
    pub run_energy: u8,
    pub skills_seen: usize,
}

/// Login flow (plain mode): handshake → seed → block → initial packets →
/// logout. Returns what the client saw.
pub async fn run_login_flow(
    host: &str,
    game_port: u16,
    username: &str,
    password: &str,
) -> Result<LoginSummary, ClientError> {
    let mut stream = TcpStream::connect((host, game_port)).await?;

    // step 1: [14][name_hash]
    let name_hash = name_hash_of(username);
    stream
        .write_all(&[OPCODE_LOGIN_HANDSHAKE, name_hash])
        .await?;
    // step 2: server [0][server_seed]
    let mut seed_reply = [0u8; 9];
    stream.read_exact(&mut seed_reply).await?;
    if seed_reply[0] != 0 {
        return Err(ClientError::LoginRejected(seed_reply[0]));
    }
    let server_seed = u64::from_be_bytes(seed_reply[1..9].try_into().unwrap());

    // step 3: login block (plain mode)
    let mut builder = LoginBlockBuilder::new(username, password, server_seed);
    builder.flag = OPCODE_LOGIN_NEW;
    builder.client_key = 0x0A11_0B22_0C33_0D44; // arbitrary client seed
    let block_bytes = builder.encode();
    stream.write_all(&block_bytes).await?;

    // step 4: [response]; success = [2][rights][flagged], failure = single code byte
    let mut code = [0u8; 1];
    stream.read_exact(&mut code).await?;
    if code[0] != 2 {
        return Err(ClientError::LoginRejected(code[0]));
    }
    let mut rest = [0u8; 2];
    stream.read_exact(&mut rest).await?;
    let rights_byte = rest[0];
    let flagged = rest[1];

    // session ciphers: out = plain seed, in = +50 seed
    let client_key = builder.client_key;
    let session_seed = server_seed ^ client_key;
    let mut out_cipher = IsaacCipher::decode_cipher(session_seed);
    let mut in_cipher = IsaacCipher::encode_cipher(session_seed);

    // step 5: read the initial packet burst
    let mut summary = LoginSummary {
        rights: rights_byte,
        flagged,
        welcome_message: String::new(),
        run_energy: 0,
        skills_seen: 0,
    };
    for _ in 0..32 {
        match read_frame(&mut stream, &mut in_cipher).await? {
            Some((opcode, payload)) => match opcode {
                packets::OPCODE_MESSAGE => {
                    let mut r = PacketReader::new(&payload);
                    if let Ok(text) = r.read_jagstr10() {
                        summary.welcome_message = text;
                    }
                }
                packets::OPCODE_RUN_ENERGY => {
                    if let Some(&energy) = payload.first() {
                        summary.run_energy = energy;
                    }
                }
                packets::OPCODE_SKILLS => {
                    summary.skills_seen += 1;
                }
                _ => {}
            },
            None => break, // connection closed
        }
        if summary.skills_seen >= 24 && !summary.welcome_message.is_empty() {
            break;
        }
    }

    // step 6: logout [104] via the outgoing cipher
    send_frame(&mut stream, &mut out_cipher, &packets::encode_logout()).await?;
    // server saves and closes
    let _ = stream.shutdown().await;

    Ok(summary)
}

/// Decodes one ISAAC-framed packet: `[opcode][size][payload]` with size 0
/// meaning a u16 size follows. Returns None on EOF.
async fn read_frame(
    stream: &mut TcpStream,
    in_cipher: &mut IsaacCipher,
) -> Result<Option<(u8, Vec<u8>)>, ClientError> {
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
async fn send_frame(
    stream: &mut TcpStream,
    out_cipher: &mut IsaacCipher,
    frame: &[u8],
) -> Result<(), ClientError> {
    let opcode = frame[0];
    let payload = &frame[1..];
    let mut wire = vec![out_cipher.encode_opcode(opcode)];
    if payload.len() >= 160 {
        wire.push(0);
        wire.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        wire.push(payload.len() as u8);
    }
    wire.extend_from_slice(payload);
    stream.write_all(&wire).await?;
    Ok(())
}

/// Username hash: first char uppercased, as u8 (classic RS2 convention).
pub fn name_hash_of(username: &str) -> u8 {
    username
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase() as u8)
        .unwrap_or(0)
}

/// Convenience: verifies the handshake decoder agrees with the JS5 flow.
pub fn handshake_frame_is_js5(bytes: &[u8]) -> Result<bool, ClientError> {
    match decode_handshake(bytes)? {
        HandshakeFrame::Js5Update { .. } => Ok(true),
        _ => Ok(false),
    }
}

/// Verifies a decoded login block against a builder (test helper used by
/// the integration flow).
pub fn block_matches(block: &LoginBlock, username: &str, password: &str) -> bool {
    block.username == username && block.password == password
}

#[allow(unused_imports)]
use decode_js5_request as _decode_js5_request_unused;
