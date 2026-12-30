//! Revision 530 extended player updates. The order follows RT4-Client
//! 5f83213, Protocol.readExtendedPlayerInfo and Buffer.igdata.

use super::chat::{decode_cp1252, Huffman, MAX_PUBLIC_CHAT_CHARS};
use super::invalid;
use crate::{PacketReader, ProtocolError};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Update {
    pub appearance: Option<Vec<u8>>,
    pub speech: Option<String>,
}

/// Read exactly one actor's mask and leave the next actor's bytes untouched.
/// Unrendered fields still need to be consumed in wire order.
pub fn read(r: &mut PacketReader<'_>, codec: Option<&Huffman>) -> Result<Update, ProtocolError> {
    let mut flags = u16::from(r.read_u8()?);
    if flags & 0x10 != 0 {
        flags |= u16::from(r.read_u8()?) << 8;
    }
    if flags & 0xf000 != 0 {
        return Err(invalid("unknown player update mask"));
    }
    let mut update = Update::default();
    if flags & 0x80 != 0 {
        let effects = r.read_u16_le()?;
        let _rights = r.read_u8()?;
        let len = usize::from(r.read_u8()?);
        let packed = r.read_bytes(len)?;
        // QuickChat is a phrase id with parameters, not a WordPack stream.
        if let Some(codec) = codec.filter(|_| effects & 0x8000 == 0) {
            let mut bytes = packed.to_vec();
            bytes.reverse();
            // RT4 method4350 substitutes Cabbage on dictionary errors. The
            // outer length has already been checked, preserving alignment.
            let text = codec
                .decode_wordpack(&bytes, MAX_PUBLIC_CHAT_CHARS)
                .unwrap_or_else(|_| "Cabbage".into());
            update.speech = Some(text.trim().to_owned());
        }
    }
    if flags & 0x1 != 0 {
        r.read_smart()?;
        r.read_bytes(2)?; // first hit type and health bar
    }
    if flags & 0x8 != 0 {
        r.read_bytes(3)?; // sequence and delay
    }
    if flags & 0x4 != 0 {
        let len = usize::from(r.read_u8_c()?);
        update.appearance = Some(r.read_bytes(len)?.to_vec());
    }
    if flags & 0x2 != 0 {
        r.read_bytes(2)?; // facing entity
    }
    if flags & 0x400 != 0 {
        r.read_bytes(9)?; // forced movement bounds, two ticks and direction
    }
    if flags & 0x20 != 0 {
        let mut text = String::new();
        loop {
            let byte = r.read_u8()?;
            if byte == 0 {
                break;
            }
            text.push(decode_cp1252(byte));
        }
        update.speech = Some(text.strip_prefix('~').unwrap_or(&text).to_owned());
    }
    if flags & 0x200 != 0 {
        r.read_smart()?;
        r.read_u8()?; // second hit type
    }
    if flags & 0x800 != 0 {
        let count = usize::from(r.read_u8_i()?);
        r.read_bytes(count * 5)?; // sequence, delay and slot mask per layer
    }
    if flags & 0x100 != 0 {
        r.read_bytes(6)?; // spot animation and timing
    }
    if flags & 0x40 != 0 {
        r.read_bytes(4)?; // facing coordinates
    }
    Ok(update)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_has_reversed_wordpack_and_forward_appearance() {
        let codec = Huffman::new(&[8; 256]).unwrap();
        let data = [0x84, 2, 11, 1, 4, 233, b'i', b'H', 3, 131, 2, 1, 0, 0];
        let mut r = PacketReader::new(&data);
        let update = read(&mut r, Some(&codec)).unwrap();
        assert_eq!(update.speech.as_deref(), Some("Hié"));
        assert_eq!(update.appearance, Some(vec![2, 1, 0]));
        assert_eq!(r.remaining(), 1);
        assert_eq!(read(&mut r, None).unwrap(), Update::default());
    }

    #[test]
    fn unavailable_chat_still_consumes_its_own_payload() {
        let codec = Huffman::new(&[8; 256]).unwrap();
        for (high, dictionary) in [(0x80, Some(&codec)), (0, None)] {
            let data = [0x84, 0, high, 0, 2, 1, 4, 129, 5];
            let mut r = PacketReader::new(&data);
            let update = read(&mut r, dictionary).unwrap();
            assert_eq!(update.speech, None);
            assert_eq!(update.appearance, Some(vec![5]));
            assert_eq!(r.remaining(), 0);
        }
        let mut r = PacketReader::new(&[0x80, 0, 0, 0, 1, 3]);
        let update = read(&mut r, Some(&codec)).unwrap();
        assert_eq!(update.speech.as_deref(), Some("Cabbage"));
    }

    #[test]
    fn combined_mask_handles_both_smart_widths_and_rejects_truncation() {
        let codec = Huffman::new(&[8; 256]).unwrap();
        let mut data = vec![0xff, 0x0f, 0, 0, 0, 2, b'A', 1];
        data.extend([0x80, 0xff, 128, 127, 0, 5, 0]); // first hit, animation
        data.extend([130, 7, 8, 0, 128]); // appearance, facing entity
        data.extend([0; 9]); // movement
        data.extend([b'~', b'B', 128, 0, 127, 128]); // forced text, second hit
        data.push(254); // two layered sequences (g1neg)
        data.extend([0; 10]);
        data.extend([0; 6]); // spot animation
        data.extend([0; 4]); // facing coordinates
        for end in 0..data.len() {
            let mut r = PacketReader::new(&data[..end]);
            assert!(read(&mut r, Some(&codec)).is_err(), "prefix {end}");
        }
        let mut r = PacketReader::new(&data);
        let update = read(&mut r, Some(&codec)).unwrap();
        assert_eq!(update.appearance, Some(vec![7, 8]));
        assert_eq!(update.speech.as_deref(), Some("B€"));
        assert_eq!(r.remaining(), 0);
        assert!(read(&mut PacketReader::new(&[0x10, 0x10]), None).is_err());
    }
}
