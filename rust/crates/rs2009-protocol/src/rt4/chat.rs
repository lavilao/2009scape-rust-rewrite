//! Revision-530 WordPack and public chat, using the user's cache dictionary.
//! Source references are RT4-Client 5f83213ebb08288c65f56ca64312ed628d86d1c5,
//! `HuffmanCodec`, `WordPack`, `ScriptRunner` opcode 5008 and client loading
//! stage 120. The server reference is 2009scape-rs
//! 5740022364c92af0c6b9eb763d927e78bce16862, `Decoders530.CHAT_MESSAGE`
//! and `StringUtils`' CP1252 Huffman chat functions.

use super::invalid;
use crate::{DiskCache, PacketReader, PacketWriter, ProtocolError};

pub const PUBLIC_CHAT_OPCODE: u8 = 237;
pub const MAX_PUBLIC_CHAT_CHARS: usize = 80;

#[derive(Clone, Debug, Default)]
struct Node {
    children: [Option<usize>; 2],
    symbol: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct Huffman {
    lengths: [u8; 256],
    codes: [u32; 256],
    nodes: Vec<Node>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PublicChat {
    pub color: u8,
    pub effect: u8,
    pub text: String,
}

impl Huffman {
    /// Archive 10's named `huffman` group has one file, addressed by the
    /// empty file name in the original loading sequence. Resolve its real
    /// sub-id through the reference table instead of assuming a group id.
    pub fn from_cache(cache: &DiskCache) -> Result<Self, ProtocolError> {
        let group = cache
            .find_archive(10, "huffman")
            .map_err(|e| invalid(&format!("chat dictionary: {e}")))?
            .ok_or_else(|| invalid("missing chat dictionary group"))?;
        let files = cache
            .group_files(10, group)
            .map_err(|e| invalid(&format!("chat dictionary: {e}")))?;
        if files.len() != 1 {
            return Err(invalid("chat dictionary must have one file"));
        }
        Self::new(&files[0].1)
    }

    pub fn new(lengths: &[u8]) -> Result<Self, ProtocolError> {
        let lengths: [u8; 256] = lengths
            .try_into()
            .map_err(|_| invalid("chat dictionary must contain 256 code lengths"))?;
        if lengths.iter().any(|&n| n > 32) || lengths.iter().all(|&n| n == 0) {
            return Err(invalid("invalid chat code length"));
        }
        let mut codec = Self {
            lengths,
            codes: [0; 256],
            nodes: vec![Node::default()],
        };
        let mut next = [0u32; 33];
        // RT4 assigns the next available prefix in symbol order. Sorting
        // the symbols by code length changes the wire dictionary.
        for symbol in 0..256 {
            let length = usize::from(lengths[symbol]);
            if length == 0 {
                continue;
            }
            let code = next[length];
            codec.codes[symbol] = code;
            let bit = 1u32 << (32 - length);
            let following = if code & bit != 0 {
                next[length - 1]
            } else {
                for shorter in (1..length).rev() {
                    if next[shorter] != code {
                        break;
                    }
                    let carry = 1u32 << (32 - shorter);
                    if next[shorter] & carry != 0 {
                        next[shorter] = next[shorter - 1];
                        break;
                    }
                    next[shorter] |= carry;
                }
                code | bit
            };
            next[length] = following;
            for longer in next.iter_mut().skip(length + 1) {
                if *longer == code {
                    *longer = following;
                }
            }
            let mut node = 0;
            for depth in 0..length {
                if codec.nodes[node].symbol.is_some() {
                    return Err(invalid("overlapping chat codes"));
                }
                let branch = ((code >> (31 - depth)) & 1) as usize;
                node = match codec.nodes[node].children[branch] {
                    Some(child) => child,
                    None => {
                        let child = codec.nodes.len();
                        codec.nodes.push(Node::default());
                        codec.nodes[node].children[branch] = Some(child);
                        child
                    }
                };
            }
            if codec.nodes[node].symbol.is_some()
                || codec.nodes[node].children.iter().any(Option::is_some)
            {
                return Err(invalid("overlapping chat codes"));
            }
            codec.nodes[node].symbol = Some(symbol as u8);
        }
        Ok(codec)
    }

    pub fn encode_wordpack(&self, text: &str) -> Result<Vec<u8>, ProtocolError> {
        let bytes: Vec<u8> = text.chars().map(encode_cp1252).collect();
        if bytes.len() > 32767 {
            return Err(invalid("chat text exceeds smart length"));
        }
        let mut writer = PacketWriter::new();
        writer.write_smart(bytes.len() as u16);
        let mut out = writer.into_bytes();
        let mut bit_position = out.len() * 8;
        for byte in bytes {
            let length = self.lengths[usize::from(byte)];
            if length == 0 {
                return Err(invalid("chat character has no code"));
            }
            let code = self.codes[usize::from(byte)];
            for depth in 0..length {
                if bit_position / 8 == out.len() {
                    out.push(0);
                }
                out[bit_position / 8] |=
                    (((code >> (31 - depth)) & 1) as u8) << (7 - bit_position % 8);
                bit_position += 1;
            }
        }
        Ok(out)
    }

    /// Check the advertised output bound before allocating. Consume whole
    /// bytes through the last decoded symbol and reject trailing payload.
    pub fn decode_wordpack(&self, data: &[u8], max_chars: usize) -> Result<String, ProtocolError> {
        let mut reader = PacketReader::new(data);
        let count = usize::from(reader.read_smart()?);
        if count > max_chars {
            return Err(invalid("chat text exceeds character limit"));
        }
        let header = data.len() - reader.remaining();
        let mut position = header * 8;
        let mut text = String::with_capacity(count);
        for _ in 0..count {
            let mut node = 0;
            loop {
                let byte = *data
                    .get(position / 8)
                    .ok_or_else(|| invalid("truncated chat code"))?;
                let branch = ((byte >> (7 - position % 8)) & 1) as usize;
                position += 1;
                node = self.nodes[node].children[branch]
                    .ok_or_else(|| invalid("unknown chat code"))?;
                if let Some(symbol) = self.nodes[node].symbol {
                    text.push(decode_cp1252(symbol));
                    break;
                }
            }
        }
        if position.div_ceil(8) != data.len() {
            return Err(invalid("trailing chat payload"));
        }
        Ok(text)
    }

    pub fn encode_public_chat(
        &self,
        text: &str,
        color: u8,
        effect: u8,
    ) -> Result<Vec<u8>, ProtocolError> {
        validate_public_chat(text, color, effect)?;
        let mut out = vec![color, effect];
        out.extend(self.encode_wordpack(text)?);
        if out.len() > 255 {
            return Err(invalid("public chat exceeds packet length"));
        }
        Ok(out)
    }

    pub fn decode_public_chat(&self, data: &[u8]) -> Result<PublicChat, ProtocolError> {
        let mut reader = PacketReader::new(data);
        let color = reader.read_u8()?;
        let effect = reader.read_u8()?;
        let text = self.decode_wordpack(
            reader.read_bytes(reader.remaining())?,
            MAX_PUBLIC_CHAT_CHARS,
        )?;
        validate_public_chat(&text, color, effect)?;
        Ok(PublicChat {
            color,
            effect,
            text,
        })
    }
}

fn validate_public_chat(text: &str, color: u8, effect: u8) -> Result<(), ProtocolError> {
    if color > 11
        || effect > 5
        || text.trim().is_empty()
        || text.chars().count() > MAX_PUBLIC_CHAT_CHARS
        || text.chars().any(char::is_control)
    {
        return Err(invalid("invalid public chat"));
    }
    Ok(())
}

const CP1252_EXTENSION: [char; 32] = [
    '€', '?', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '?', 'Ž', '?', '?', '‘', '’',
    '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '?', 'ž', 'Ÿ',
];

pub(super) fn encode_cp1252(ch: char) -> u8 {
    if (1..128).contains(&(ch as u32)) || (160..=255).contains(&(ch as u32)) {
        ch as u8
    } else {
        CP1252_EXTENSION
            .iter()
            .position(|&c| c == ch)
            .map(|i| i as u8 + 128)
            .unwrap_or(b'?')
    }
}

pub(super) fn decode_cp1252(byte: u8) -> char {
    if (128..160).contains(&byte) {
        CP1252_EXTENSION[usize::from(byte - 128)]
    } else {
        char::from(byte)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_order_and_msb_bits_match_rt4() {
        let mut lengths = [0; 256];
        lengths[b'A' as usize] = 2;
        lengths[b'B' as usize] = 1;
        lengths[b'C' as usize] = 2;
        let codec = Huffman::new(&lengths).unwrap();
        assert_eq!(codec.encode_wordpack("ABC").unwrap(), [3, 0x28]);
        assert_eq!(codec.decode_wordpack(&[3, 0x28], 3).unwrap(), "ABC");
    }

    #[test]
    fn public_chat_frames_cp1252_and_bounds() {
        let codec = Huffman::new(&[8; 256]).unwrap();
        let bytes = codec.encode_public_chat("café €", 11, 5).unwrap();
        assert_eq!(bytes, [11, 5, 6, b'c', b'a', b'f', 233, 32, 128]);
        assert_eq!(
            codec.decode_public_chat(&bytes).unwrap(),
            PublicChat {
                color: 11,
                effect: 5,
                text: "café €".into(),
            }
        );
        assert!(codec.encode_public_chat(&"x".repeat(81), 0, 0).is_err());
        for text in ["", " ", "line\nbreak", "nul\0"] {
            assert!(codec.encode_public_chat(text, 0, 0).is_err());
        }
        assert!(codec.encode_public_chat("hello", 12, 0).is_err());
        assert!(codec.encode_public_chat("hello", 0, 6).is_err());
        assert!(codec.decode_public_chat(&[0, 0, 81]).is_err());
        assert!(codec.decode_public_chat(&[0, 0, 2, b'a']).is_err());
        assert!(codec.decode_public_chat(&[0, 0, 1, b'a', 0]).is_err());
        assert!(codec.decode_public_chat(&[0]).is_err());
    }

    #[test]
    fn invalid_dictionaries_and_missing_codes_are_rejected() {
        assert!(Huffman::new(&[1; 255]).is_err());
        assert!(Huffman::new(&[0; 256]).is_err());
        assert!(Huffman::new(&[33; 256]).is_err());
        assert!(Huffman::new(&[1; 256]).is_err());
        let mut lengths = [0; 256];
        lengths[b'A' as usize] = 1;
        let codec = Huffman::new(&lengths).unwrap();
        assert!(codec.encode_wordpack("B").is_err());
        assert!(codec.decode_wordpack(&[1, 128], 1).is_err());
    }

    #[test]
    #[ignore = "needs the user's revision-530 cache"]
    fn real_cache_chat_matches_original_java_huffman_vector() {
        let path = std::env::var_os("RS2009_CACHE").expect("RS2009_CACHE");
        let cache = DiskCache::open(path).unwrap();
        let codec = Huffman::from_cache(&cache).unwrap();
        // Independently calculated from StringUtils' original codewords
        // and bit lengths at server revision 5740022364c92af0c6b9eb763d927e78bce16862.
        let vector = [0, 0, 11, 131, 140, 112, 253, 149, 138, 128];
        assert_eq!(
            codec.encode_public_chat("hello world", 0, 0).unwrap(),
            vector
        );
        assert_eq!(
            codec.decode_public_chat(&vector).unwrap().text,
            "hello world"
        );
    }
}
