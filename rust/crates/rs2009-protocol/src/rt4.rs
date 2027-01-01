//! Opt-in interoperability with 2009scape's RT4 fork. Its game packets use
//! plain opcode bytes (GlobalConfig.USE_ISAAC=false) and per-opcode lengths.
pub mod actions;
pub mod broadcast;
pub mod cache;
pub mod chat;
pub mod equipment;
pub mod inventory;
pub mod item_use;
pub mod login;
pub mod look;
pub mod masks;
pub mod npc_options;
pub mod npcs;
pub mod players;
pub mod scene;
pub mod sizes;
use crate::{PacketReader, PacketWriter, ProtocolError};
use std::io::{self, ErrorKind};
use tokio::io::{AsyncRead, AsyncReadExt};

pub fn invalid(reason: &str) -> ProtocolError {
    ProtocolError::InvalidPayload(reason.into())
}

pub async fn read_frame<R: AsyncRead + Unpin>(
    input: &mut R,
    sizes: &[i16; 256],
) -> io::Result<(u8, Vec<u8>)> {
    let op = input.read_u8().await?;
    let size = match sizes[op as usize] {
        -1 => input.read_u8().await? as usize,
        -2 => input.read_u16().await? as usize,
        n if n >= 0 => n as usize,
        _ => {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("unknown 530 opcode {op}"),
            ))
        }
    };
    let mut body = vec![0; size];
    input.read_exact(&mut body).await?;
    Ok((op, body))
}

pub fn frame(op: u8, body: &[u8], sizes: &[i16; 256]) -> io::Result<Vec<u8>> {
    let mut out = vec![op];
    match sizes[op as usize] {
        -1 if body.len() <= 255 => out.push(body.len() as u8),
        -2 if body.len() <= 65535 => out.extend((body.len() as u16).to_be_bytes()),
        n if n >= 0 && body.len() == n as usize => (),
        _ => {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("invalid length for 530 opcode {op}"),
            ))
        }
    };
    out.extend(body);
    Ok(out)
}

pub fn walk(x: u16, y: u16, run: bool) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u8_c(run as u8);
    w.write_u16(x);
    w.write_u16(y ^ 128);
    w.into_bytes()
}

pub fn decode_walk(data: &[u8], mini: bool) -> Result<(u16, u16, bool), ProtocolError> {
    let len = data
        .len()
        .checked_sub(if mini { 14 } else { 0 })
        .ok_or_else(|| invalid("minimap trailer"))?;
    let mut r = PacketReader::new(&data[..len]);
    let run = r.read_u8_c()? == 1;
    let x = r.read_u16()?;
    let y = r.read_u16()? ^ 128;
    let mut end = (x, y, run);
    while r.remaining() > 0 {
        let dx = r.read_u8_c()? as i8;
        let dy = r.read_u8_s()? as i8;
        end = (
            x.checked_add_signed(dx.into())
                .ok_or_else(|| invalid("walk x"))?,
            y.checked_add_signed(dy.into())
                .ok_or_else(|| invalid("walk y"))?,
            run,
        );
    }
    Ok(end)
}

/// Skills.java has Hunter at 21 and Construction at 22, opposite the native
/// save format. The exchange is its own inverse, used at both boundaries.
pub fn swap_skill_slots(id: u8) -> u8 {
    match id {
        21 => 22,
        22 => 21,
        _ => id,
    }
}

pub fn skill(id: u8, level: u8, xp: u32) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u8_c(level);
    w.write_u32(xp.rotate_left(16));
    w.write_u8(swap_skill_slots(id));
    w.into_bytes()
}

pub fn container(id: u16, len: u16, items: &[crate::packets::InvItemView]) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_u16(if id == 93 { 149 } else { 387 });
    w.write_u16(if id == 94 { 28 } else { 0 });
    w.write_u16(id);
    w.write_u16(len);
    for slot in 0..len {
        if let Some(item) = items.iter().find(|i| u16::from(i.slot) == slot) {
            w.write_u8_s(item.amount.min(255) as u8);
            if item.amount >= 255 {
                w.write_u32(item.amount)
            }
            w.write_u16(item.item_id.saturating_add(1));
        } else {
            w.write_u8_s(0);
            w.write_u16(0);
        }
    }
    w.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sizes::*;
    #[tokio::test]
    async fn lengths_and_transforms() {
        let mut bytes = frame(93, &[], &FROM_CLIENT).unwrap();
        bytes.extend(frame(215, &walk(3222, 3218, true), &FROM_CLIENT).unwrap());
        assert_eq!(bytes, [93, 215, 5, 129, 12, 150, 12, 18]);
        let mut input = &bytes[..];
        assert_eq!(
            read_frame(&mut input, &FROM_CLIENT).await.unwrap(),
            (93, vec![])
        );
        let (_, body) = read_frame(&mut input, &FROM_CLIENT).await.unwrap();
        assert_eq!(decode_walk(&body, false).unwrap(), (3222, 3218, true));
        assert_eq!(
            decode_walk(&[128, 12, 150, 12, 18, 127, 126], false).unwrap(),
            (3221, 3220, false)
        );
        assert!(frame(70, &[0; 256], &FROM_SERVER).is_err());
        assert!(frame(38, &[], &FROM_SERVER).is_err());
        assert_eq!(skill(3, 10, 0x12345678), [138, 0x56, 0x78, 0x12, 0x34, 3]);
    }
}
