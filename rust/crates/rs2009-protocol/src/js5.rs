//! JS5 update server protocol (the cache file server, port 43593).
//!
//! Layout followed (508 family, self-consistent; 530 descends from it —
//! every assumption is marked):
//! * handshake: client `[15][revision u32]` → server `[0]` (status OK)
//! * request:  `[priority u8][index u8][file u16 BE]`
//! * response: `[index u8][file u16 BE][compression u8][length u24 BE]`
//!   followed by the compressed payload split into chunks: each chunk is
//!   `[chunk_index u8]` + up to 512 payload bytes.
//!
//! Compression codes: 0 = none, 1 = BZIP2, 2 = GZIP.

use super::ProtocolError;

pub const JS5_COMPRESSION_NONE: u8 = 0;
pub const JS5_COMPRESSION_BZIP2: u8 = 1;
pub const JS5_COMPRESSION_GZIP: u8 = 2;

/// Maximum payload bytes per JS5 chunk.
pub const JS5_CHUNK_SIZE: usize = 512;

/// A decoded JS5 file request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Js5Request {
    /// 0 = low priority (preload), 1..=255 high priority.
    pub priority: u8,
    /// Archive/index id (255 = reference table requests).
    pub index: u8,
    /// File id inside the index.
    pub file: u16,
}

/// Parses a raw 4-byte JS5 request.
pub fn decode_js5_request(bytes: &[u8]) -> Result<Js5Request, ProtocolError> {
    if bytes.len() < 4 {
        return Err(ProtocolError::BufferUnderflow {
            needed: 4,
            available: bytes.len(),
        });
    }
    Ok(Js5Request {
        priority: bytes[0],
        index: bytes[1],
        file: u16::from_be_bytes([bytes[2], bytes[3]]),
    })
}

/// Encodes a JS5 file request (client side).
pub fn encode_js5_request(priority: u8, index: u8, file: u16) -> [u8; 4] {
    let f = file.to_be_bytes();
    [priority, index, f[0], f[1]]
}

/// Encodes an unchunked JS5 response header + payload.
pub fn encode_js5_response(index: u8, file: u16, compression: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.push(index);
    out.extend_from_slice(&file.to_be_bytes());
    out.push(compression);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes()[1..4]); // u24
    out.extend_from_slice(payload);
    out
}

/// Encodes a JS5 response split into 512-byte chunks, each prefixed with a
/// 1-byte chunk index. This is the shape the real update server streams.
pub fn encode_js5_response_chunked(
    index: u8,
    file: u16,
    compression: u8,
    payload: &[u8],
) -> Vec<u8> {
    let mut out = encode_js5_response(index, file, compression, payload);
    // Remove the 7-byte header; chunking applies to the payload portion only.
    let payload = out.split_off(7);
    let mut chunked = out;
    let mut chunk_idx: u8 = 0;
    for chunk in payload.chunks(JS5_CHUNK_SIZE) {
        chunked.push(chunk_idx);
        chunked.extend_from_slice(chunk);
        chunk_idx = chunk_idx.wrapping_add(1);
    }
    chunked
}

/// Decodes an unchunked JS5 response (for client-side tests).
/// Header is 7 bytes: `[index u8][file u16][compression u8][length u24]`.
pub fn decode_js5_response(bytes: &[u8]) -> Result<(u8, u16, u8, Vec<u8>), ProtocolError> {
    if bytes.len() < 7 {
        return Err(ProtocolError::BufferUnderflow {
            needed: 7,
            available: bytes.len(),
        });
    }
    let index = bytes[0];
    let file = u16::from_be_bytes([bytes[1], bytes[2]]);
    let compression = bytes[3];
    let length = ((bytes[4] as usize) << 16) | ((bytes[5] as usize) << 8) | bytes[6] as usize;
    let payload = bytes[7..7 + length].to_vec();
    Ok((index, file, compression, payload))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_round_trip() {
        let raw = encode_js5_request(1, 255, 0x1A2B);
        let req = decode_js5_request(&raw).unwrap();
        assert_eq!(
            req,
            Js5Request {
                priority: 1,
                index: 255,
                file: 0x1A2B
            }
        );
    }

    #[test]
    fn response_header_layout_is_exact() {
        let payload = [0xAA, 0xBB];
        let out = encode_js5_response(5, 0x0102, JS5_COMPRESSION_NONE, &payload);
        // header: index(1) + file(2) + compression(1) + u24 length(3)
        assert_eq!(out, vec![5, 0x01, 0x02, 0x00, 0x00, 0x00, 0x02, 0xAA, 0xBB]);
        let (idx, file, comp, decoded) = decode_js5_response(&out).unwrap();
        assert_eq!(idx, 5);
        assert_eq!(file, 0x0102);
        assert_eq!(comp, JS5_COMPRESSION_NONE);
        assert_eq!(decoded, payload);
    }

    #[test]
    fn chunked_response_splits_at_512() {
        // 1000 bytes -> 2 chunks (512 + 488), each with a 1-byte index prefix
        let payload: Vec<u8> = (0..1000).map(|i| (i % 256) as u8).collect();
        let out = encode_js5_response_chunked(1, 2, JS5_COMPRESSION_NONE, &payload);
        assert_eq!(out.len(), 7 + 1 + 512 + 1 + 488);
        assert_eq!(out[7], 0); // first chunk index
        assert_eq!(out[7 + 1 + 512], 1); // second chunk index
                                         // payload integrity
        assert_eq!(&out[8..8 + 512], &payload[..512]);
        assert_eq!(&out[8 + 512 + 1..], &payload[512..]);
    }

    #[test]
    fn chunk_indices_wrap_at_256() {
        // 512*300 bytes -> 300 chunks -> indices wrap around u8
        let payload = vec![0u8; 512 * 300];
        let out = encode_js5_response_chunked(0, 0, JS5_COMPRESSION_NONE, &payload);
        assert_eq!(out[7], 0);
        assert_eq!(out[7 + 513 * 255], 255);
        assert_eq!(out[7 + 513 * 256], 0); // wrapped
    }
}
