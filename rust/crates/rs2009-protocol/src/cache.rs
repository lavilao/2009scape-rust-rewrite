//! On-disk RS cache reader (rev 530 layout) + map terrain decoding.
//!
//! Layout of the cache directory (`main_file_cache.dat2` + `main_file_cache.idxN`):
//! * `idx` file: 6-byte record per file id at offset `file * 6`:
//!   `[container_size u24][first_block u24]`
//! * `dat2`: 520-byte blocks; each block header is
//!   `[file id u16][chunk u16][next_block u24][index u8]` followed by up to
//!   512 data bytes
//! * container = `[compression u8][compressed_len u32][uncompressed_len u32
//!   (only when compressed)][payload...]`
//! * compression 0 = none, 1 = bzip2 (**first 4 bytes "BZh1" stripped** —
//!   the classic RS quirk, restored before decompression), 2 = gzip
//!
//! Reference tables (`main_file_cache.idx255`, file N = table for index N):
//! `[version u8][revision u32 if version >= 6][flags u8][count smart]
//! [id deltas smart][name hashes i32 if flags & 1][crcs u32]
//! [whirlpools 64B if flags & 2][revisions u32][subcounts smart]
//! [sub id deltas smart][sub name hashes i32 if named]`
//! `smart` = peek u16; high bit set => u32 & 0x7fffffff, else u16.
//!
//! All of the above was validated byte-for-byte against the real 530 cache
//! (OpenRS2 archive cache #254, build 530, 2009-02-01): ref tables parse with
//! zero leftover, `m50_50` (Lumbridge terrain) resolves via the 32-bit jag
//! name hash, and the decoded terrain matches the real map (blocked tiles
//! outline the Lumbridge castle and the river).

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use thiserror::Error;

pub const COMPRESSION_NONE: u8 = 0;
pub const COMPRESSION_BZIP2: u8 = 1;
pub const COMPRESSION_GZIP: u8 = 2;

/// 520-byte data blocks in dat2.
const BLOCK_SIZE: usize = 520;
/// Header bytes of each block: [file id u16][chunk u16][next u24][index u8].
const BLOCK_HEADER: usize = 8;
const DATA_PER_BLOCK: usize = BLOCK_SIZE - BLOCK_HEADER;

#[derive(Debug, Error)]
pub enum CacheError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("cache file {0} not found")]
    MissingCache(String),
    #[error("invalid cache structure for index {index} file {file}")]
    InvalidStructure { index: u8, file: u16 },
    #[error("unsupported compression {0}")]
    UnsupportedCompression(u8),
    #[error("corrupt container payload: {0}")]
    CorruptPayload(String),
    #[error("corrupt reference table: {0}")]
    CorruptRefTable(String),
    #[error("corrupt terrain data: {0}")]
    CorruptTerrain(String),
}

/// Read-only view over the RS cache directory.
#[derive(Debug, Clone)]
pub struct DiskCache {
    dat2: PathBuf,
    dir: PathBuf,
}

impl DiskCache {
    /// Opens the cache directory; requires `main_file_cache.dat2`.
    pub fn open(dir: impl AsRef<Path>) -> Result<Self, CacheError> {
        let dir = dir.as_ref().to_path_buf();
        let dat2 = dir.join("main_file_cache.dat2");
        if !dat2.exists() {
            return Err(CacheError::MissingCache(dat2.display().to_string()));
        }
        Ok(Self { dat2, dir })
    }

    /// Opens a cache, tolerating absence (returns None).
    pub fn open_optional(dir: impl AsRef<Path>) -> Option<Self> {
        Self::open(dir).ok()
    }

    fn idx_path(&self, index: u8) -> PathBuf {
        self.dir.join(format!("main_file_cache.idx{index}"))
    }

    /// Reads the full (still compressed) container bytes for `file` in
    /// `index`, including the `[compression][len]` header.
    pub fn read_container(&self, index: u8, file: u16) -> Result<Vec<u8>, CacheError> {
        let idx_path = self.idx_path(index);
        if !idx_path.exists() {
            return Err(CacheError::InvalidStructure { index, file });
        }
        let idx = fs::read(&idx_path)?;
        let record_offset = file as usize * 6;
        if record_offset + 6 > idx.len() {
            return Err(CacheError::InvalidStructure { index, file });
        }
        let record = &idx[record_offset..record_offset + 6];
        let size = ((record[0] as usize) << 16) | ((record[1] as usize) << 8) | record[2] as usize;
        let mut next_block =
            ((record[3] as usize) << 16) | ((record[4] as usize) << 8) | record[5] as usize;
        if size == 0 {
            return Err(CacheError::InvalidStructure { index, file });
        }

        let mut dat = fs::File::open(&self.dat2)?;
        let mut container = Vec::with_capacity(size);
        let mut expected_chunk = 0u16;
        let mut block_buf = [0u8; BLOCK_SIZE];
        while container.len() < size {
            let block_offset = next_block as u64 * BLOCK_SIZE as u64;
            dat.seek(SeekFrom::Start(block_offset))?;
            dat.read_exact(&mut block_buf)?;
            let block_file = ((block_buf[0] as u16) << 8) | block_buf[1] as u16;
            let chunk = ((block_buf[2] as u16) << 8) | block_buf[3] as u16;
            next_block = ((block_buf[4] as usize) << 16)
                | ((block_buf[5] as usize) << 8)
                | block_buf[6] as usize;
            if block_file != file {
                return Err(CacheError::InvalidStructure { index, file });
            }
            if chunk != expected_chunk {
                return Err(CacheError::InvalidStructure { index, file });
            }
            expected_chunk = expected_chunk.wrapping_add(1);
            let take = DATA_PER_BLOCK.min(size - container.len());
            container.extend_from_slice(&block_buf[BLOCK_HEADER..BLOCK_HEADER + take]);
            if next_block == 0 && container.len() < size {
                return Err(CacheError::InvalidStructure { index, file });
            }
            if container.len() >= size {
                break;
            }
        }
        container.truncate(size);
        Ok(container)
    }

    /// Reads and decompresses a container, returning the payload.
    pub fn read_data(&self, index: u8, file: u16) -> Result<Vec<u8>, CacheError> {
        let container = self.read_container(index, file)?;
        decompress_container(&container)
    }

    /// Parses the reference table for `index` (file `index` in idx255).
    pub fn ref_table(&self, index: u8) -> Result<RefTable, CacheError> {
        let data = self.read_data(255, index as u16)?;
        RefTable::decode(&data)
    }

    /// Looks up an archive id by its 32-bit jag name hash.
    pub fn find_archive(&self, index: u8, name: &str) -> Result<Option<u16>, CacheError> {
        let table = self.ref_table(index)?;
        Ok(table.find_name(name))
    }

    /// Loads the terrain chunk `m{rx}_{ry}` from the map index (5 in rev 530)
    /// and decodes it. Returns None when the chunk is not in the cache.
    pub fn terrain_chunk(&self, rx: i32, ry: i32) -> Result<Option<TerrainChunk>, CacheError> {
        let name = format!("m{rx}_{ry}");
        let Some(archive) = self.find_archive(MAP_INDEX, &name)? else {
            return Ok(None);
        };
        let data = self.read_data(MAP_INDEX, archive)?;
        let (chunk, _trailing) = decode_terrain(&data)?;
        Ok(Some(chunk))
    }
}

/// The cache index that holds map archives in rev 530 (validated against the
/// real cache: `m50_50` / `l50_50` live in index 5, addressed by name hash).
pub const MAP_INDEX: u8 = 5;

/// Decompresses a container read from disk.
///
/// Header: `[compression u8][compressed_len u32][uncompressed_len u32 (only
/// when compression != 0)][payload...]`. bzip2 payloads have their first 4
/// bytes (`BZh1`) stripped in the RS cache; they are restored here.
pub fn decompress_container(container: &[u8]) -> Result<Vec<u8>, CacheError> {
    if container.len() < 5 {
        return Err(CacheError::CorruptPayload(
            "container shorter than header".into(),
        ));
    }
    let compression = container[0];
    let compressed_len =
        u32::from_be_bytes([container[1], container[2], container[3], container[4]]) as usize;
    match compression {
        COMPRESSION_NONE => {
            let end = (5 + compressed_len).min(container.len());
            if 5 + compressed_len > container.len() {
                return Err(CacheError::CorruptPayload(format!(
                    "uncompressed container len {compressed_len} exceeds data"
                )));
            }
            Ok(container[5..end].to_vec())
        }
        COMPRESSION_BZIP2 => {
            if container.len() < 9 + compressed_len {
                return Err(CacheError::CorruptPayload(
                    "bzip2 container truncated".into(),
                ));
            }
            let payload = &container[9..9 + compressed_len];
            // restore the stripped "BZh1" prefix
            let mut data = Vec::with_capacity(4 + payload.len());
            data.extend_from_slice(b"BZh1");
            data.extend_from_slice(payload);
            let mut out = Vec::new();
            let mut decoder = bzip2::read::BzDecoder::new(data.as_slice());
            decoder
                .read_to_end(&mut out)
                .map_err(|err| CacheError::CorruptPayload(format!("bzip2: {err}")))?;
            Ok(out)
        }
        COMPRESSION_GZIP => {
            if container.len() < 9 + compressed_len {
                return Err(CacheError::CorruptPayload(
                    "gzip container truncated".into(),
                ));
            }
            let payload = &container[9..9 + compressed_len];
            let mut out = Vec::new();
            let mut decoder = flate2::read::GzDecoder::new(payload);
            decoder
                .read_to_end(&mut out)
                .map_err(|err| CacheError::CorruptPayload(format!("gzip: {err}")))?;
            Ok(out)
        }
        other => Err(CacheError::UnsupportedCompression(other)),
    }
}

/// The RS 32-bit string name hash: `hash = (byte + (hash << 5)) - hash`
/// with 32-bit wraparound (Java int arithmetic in the original).
pub fn jag_name_hash(name: &str) -> i32 {
    let mut hash: i32 = 0;
    for byte in name.bytes() {
        let byte = byte as i32;
        hash = byte.wrapping_add(hash.wrapping_shl(5)).wrapping_sub(hash);
    }
    hash
}

/// Cursor with the JS5 "smart" integer used by reference tables:
/// peek u16; high bit set => u32 & 0x7fffffff (4 bytes), else u16.
struct SmartReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SmartReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn u8(&mut self) -> Result<u8, CacheError> {
        if self.pos >= self.data.len() {
            return Err(CacheError::CorruptRefTable("unexpected end".into()));
        }
        let v = self.data[self.pos];
        self.pos += 1;
        Ok(v)
    }

    fn u32(&mut self) -> Result<u32, CacheError> {
        if self.pos + 4 > self.data.len() {
            return Err(CacheError::CorruptRefTable("unexpected end".into()));
        }
        let v = u32::from_be_bytes([
            self.data[self.pos],
            self.data[self.pos + 1],
            self.data[self.pos + 2],
            self.data[self.pos + 3],
        ]);
        self.pos += 4;
        Ok(v)
    }

    fn i32(&mut self) -> Result<i32, CacheError> {
        Ok(self.u32()? as i32)
    }

    fn smart(&mut self) -> Result<u32, CacheError> {
        if self.pos + 2 > self.data.len() {
            return Err(CacheError::CorruptRefTable(
                "unexpected end in smart".into(),
            ));
        }
        let peek = i16::from_be_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        if peek < 0 {
            Ok(self.u32()? & 0x7fff_ffff)
        } else {
            let v = peek as u16 as u32;
            self.pos += 2;
            Ok(v)
        }
    }
}

/// Parsed reference table (name-hash -> archive id is what we need).
#[derive(Debug, Default, Clone)]
pub struct RefTable {
    pub version: u8,
    pub flags: u8,
    pub names: HashMap<i32, u16>,
    pub entry_count: usize,
}

impl RefTable {
    /// Decodes a reference table payload (already decompressed).
    pub fn decode(data: &[u8]) -> Result<Self, CacheError> {
        let mut r = SmartReader::new(data);
        let version = r.u8()?;
        if !(5..=7).contains(&version) {
            return Err(CacheError::CorruptRefTable(format!(
                "unsupported ref table version {version}"
            )));
        }
        if version >= 6 {
            let _revision = r.u32()?;
        }
        let flags = r.u8()?;
        let named = flags & 0x01 != 0;
        let whirlpool = flags & 0x02 != 0;
        let count = r.smart()? as usize;

        let mut ids = Vec::with_capacity(count);
        let mut acc = 0u32;
        for _ in 0..count {
            acc = acc.wrapping_add(r.smart()?);
            ids.push(acc as u16);
        }
        let mut names = HashMap::with_capacity(count);
        if named {
            for id in &ids {
                let hash = r.i32()?;
                names.insert(hash, *id);
            }
        }
        for _ in 0..count {
            r.u32()?; // crc
        }
        if whirlpool {
            if r.remaining() < 64 * count {
                return Err(CacheError::CorruptRefTable("truncated whirlpools".into()));
            }
            for _ in 0..count {
                for _ in 0..64 {
                    r.u8()?;
                }
            }
        }
        for _ in 0..count {
            r.u32()?; // revision
        }
        let mut subcounts = Vec::with_capacity(count);
        for _ in 0..count {
            subcounts.push(r.smart()? as usize);
        }
        for sub in &subcounts {
            for _ in 0..*sub {
                r.smart()?; // sub id deltas
            }
        }
        if named {
            for sub in &subcounts {
                for _ in 0..*sub {
                    r.i32()?; // sub name hashes
                }
            }
        }

        Ok(Self {
            version,
            flags,
            names,
            entry_count: count,
        })
    }

    /// Finds an archive id by name; None when absent.
    pub fn find_name(&self, name: &str) -> Option<u16> {
        self.names.get(&jag_name_hash(name)).copied()
    }
}

/// One terrain tile (decoded from an `mX_Y` map archive).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TerrainTile {
    /// Explicit height value (opcode 1); 0 = procedural default.
    pub height: u8,
    /// Overlay id (opcode 2..=49 + following byte); 0 = none.
    pub overlay: u8,
    /// Underlay id (opcode 82..); 0 = none.
    pub underlay: u8,
    /// Terrain flag (opcode 50..=81 minus 49): bit 0 = blocked,
    /// bit 1 on plane 1 = bridge.
    pub flag: u8,
}

impl TerrainTile {
    /// Tile blocks movement (water, cliffs...).
    pub fn blocked(&self) -> bool {
        self.flag & 0x01 != 0
    }

    /// Plane-1 bridge tile: entities stand on the plane below.
    pub fn bridge(&self) -> bool {
        self.flag & 0x02 != 0
    }
}

/// A decoded 64x64x4 terrain chunk. Index as `tiles[plane][x][y]`.
#[derive(Debug, Clone)]
pub struct TerrainChunk {
    pub tiles: [[[TerrainTile; 64]; 64]; 4],
}

impl Default for TerrainChunk {
    fn default() -> Self {
        Self {
            tiles: [[[TerrainTile::default(); 64]; 64]; 4],
        }
    }
}

impl TerrainChunk {
    /// Effective collision plane for a tile on `plane` (bridges pull entities
    /// down a plane, matching the period clients).
    pub fn collision_plane(&self, x: usize, y: usize, plane: u8) -> u8 {
        if plane > 0 && self.tiles[1][x][y].bridge() {
            plane - 1
        } else {
            plane
        }
    }

    /// True when the tile blocks movement on its effective plane.
    pub fn is_walkable(&self, x: usize, y: usize, plane: u8) -> bool {
        if x >= 64 || y >= 64 {
            return false;
        }
        let effective = self.collision_plane(x, y, plane);
        !self.tiles[effective as usize][x][y].blocked()
    }
}

/// Decodes an `mX_Y` terrain payload using the RS2 terrain opcode table
/// (identical in the 317 line and rev 530 — validated against both the
/// Resizeable317Client deob and the real 530 cache):
///
/// ```text
/// per tile (planes 0..3, x 0..64, y 0..64), repeat:
///   opcode u8:
///     0        -> end of tile
///     1        -> height u8, end of tile
///     2..=49   -> overlay u8 (shape=(op-2)/4, rotation=(op-2)&3)
///     50..=81  -> terrain flag (op-49)
///     >= 82    -> underlay (op-81)
/// ```
///
/// Real 530 map files carry a small trailing section the period clients
/// ignore; the decoder does the same (the byte count is returned for
/// diagnostics).
pub fn decode_terrain(data: &[u8]) -> Result<(TerrainChunk, usize), CacheError> {
    let mut chunk = TerrainChunk::default();
    let mut pos = 0usize;
    for plane in 0..4usize {
        for x in 0..64usize {
            for y in 0..64usize {
                let tile = &mut chunk.tiles[plane][x][y];
                loop {
                    if pos >= data.len() {
                        return Err(CacheError::CorruptTerrain(format!(
                            "ran out of data at plane {plane} ({},{y})",
                            x
                        )));
                    }
                    let opcode = data[pos];
                    pos += 1;
                    match opcode {
                        0 => break,
                        1 => {
                            if pos >= data.len() {
                                return Err(CacheError::CorruptTerrain("truncated height".into()));
                            }
                            tile.height = data[pos];
                            pos += 1;
                            break;
                        }
                        2..=49 => {
                            if pos >= data.len() {
                                return Err(CacheError::CorruptTerrain("truncated overlay".into()));
                            }
                            tile.overlay = data[pos];
                            pos += 1;
                        }
                        50..=81 => {
                            tile.flag = opcode - 49;
                        }
                        _ => {
                            tile.underlay = opcode - 81;
                        }
                    }
                }
            }
        }
    }
    let trailing = data.len() - pos;
    Ok((chunk, trailing))
}

/// Deterministic fallback color for terrain layers when the `flo` color
/// definitions cannot be read (palette approximation, kept stable so the
/// map looks the same across sessions).
pub fn terrain_palette_color(underlay: u8, overlay: u8) -> (u8, u8, u8) {
    let id = if overlay != 0 { overlay } else { underlay } as u32;
    if id == 0 {
        // uncoloured ground: neutral green-grey
        return (86, 104, 66);
    }
    let hue = (id * 47) % 360;
    let sat = if overlay != 0 { 34 } else { 26 };
    let light = 38 + (id % 7) * 3;
    hsl_to_rgb(hue, sat, light)
}

/// HSL (h 0..360, s/l 0..100) to RGB.
pub fn hsl_to_rgb(h: u32, s: u32, l: u32) -> (u8, u8, u8) {
    let s = s.min(100) as f64 / 100.0;
    let l = l.min(100) as f64 / 100.0;
    let h = (h % 360) as f64 / 60.0;
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |v: f64| ((v + m) * 255.0).clamp(0.0, 255.0) as u8;
    (to(r), to(g), to(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jag_hash_matches_real_cache_vectors() {
        // Verified against the real 530 cache: these names resolve to the
        // Lumbridge terrain/loc archives in index 5.
        assert_eq!(jag_name_hash("m50_50"), -1_123_920_270);
        assert_eq!(jag_name_hash("l50_50"), -1_152_549_421);
        assert_eq!(jag_name_hash(""), 0);
    }

    #[test]
    fn smart_reader_switches_width() {
        // u16 below 0x8000, then a u32 with the high bit set
        let data = [0x00, 0x05, 0x80, 0x00, 0x00, 0x09];
        let mut r = SmartReader::new(&data);
        assert_eq!(r.smart().unwrap(), 5);
        assert_eq!(r.smart().unwrap(), 9);
    }

    #[test]
    fn ref_table_round_trip_with_names() {
        // hand-built table: version 6, named, 2 archives (ids 3 and 7).
        // smart values < 0x8000 encode as u16; fixed-width fields as u32.
        let mut b: Vec<u8> = vec![6];
        b.extend_from_slice(&1u32.to_be_bytes()); // revision (version >= 6)
        b.push(0x01); // named
        b.extend_from_slice(&2u16.to_be_bytes()); // count (smart)
        b.extend_from_slice(&3u16.to_be_bytes()); // id delta 1 -> 3 (smart)
        b.extend_from_slice(&4u16.to_be_bytes()); // id delta 2 -> 7 (smart)
        b.extend_from_slice(&jag_name_hash("m50_50").to_be_bytes());
        b.extend_from_slice(&jag_name_hash("l50_50").to_be_bytes());
        for _ in 0..2 {
            b.extend_from_slice(&0u32.to_be_bytes()); // crc
        }
        for _ in 0..2 {
            b.extend_from_slice(&0u32.to_be_bytes()); // revision
        }
        for _ in 0..2 {
            b.extend_from_slice(&1u16.to_be_bytes()); // sub count (smart)
        }
        for _ in 0..2 {
            b.extend_from_slice(&0u16.to_be_bytes()); // sub id delta (smart)
        }
        for _ in 0..2 {
            b.extend_from_slice(&0u32.to_be_bytes()); // sub name hash
        }
        let table = RefTable::decode(&b).unwrap();
        assert_eq!(table.entry_count, 2);
        assert_eq!(table.find_name("m50_50"), Some(3));
        assert_eq!(table.find_name("l50_50"), Some(7));
        assert_eq!(table.find_name("nope"), None);
    }

    #[test]
    fn terrain_round_trip_all_opcodes() {
        let mut b: Vec<u8> = Vec::new();
        // plane 0, tile (0,0): overlay + flag + underlay + height (height ends
        // the tile)
        b.extend_from_slice(&[2, 100]); // overlay id 100
        b.extend_from_slice(&[51]); // flag = 2 (bridge, not blocked)
        b.extend_from_slice(&[90]); // underlay 9
        b.extend_from_slice(&[1, 30]); // height 30, ends the tile
                                       // tile (0,1): flag blocked (50 -> 1) then end
        b.extend_from_slice(&[50]);
        b.extend_from_slice(&[0]);
        // all remaining tiles: single 0
        for _ in 0..(4 * 64 * 64 - 2) {
            b.push(0);
        }
        let (chunk, trailing) = decode_terrain(&b).unwrap();
        assert_eq!(trailing, 0);
        let t = chunk.tiles[0][0][0];
        assert_eq!(t.overlay, 100);
        assert_eq!(t.underlay, 9);
        assert_eq!(t.height, 30);
        assert_eq!(t.flag, 2);
        assert!(t.bridge());
        assert!(!t.blocked());
        assert!(chunk.tiles[0][0][1].blocked());
        // walkability consults the effective (bridge-adjusted) plane
        assert!(chunk.is_walkable(0, 0, 0));
    }

    #[test]
    fn terrain_trailing_bytes_are_ignored() {
        let mut b: Vec<u8> = vec![0; 4 * 64 * 64];
        b.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        let (chunk, trailing) = decode_terrain(&b).unwrap();
        assert_eq!(trailing, 8);
        assert_eq!(chunk.tiles[3][63][63], TerrainTile::default());
    }

    #[test]
    fn terrain_truncated_data_is_an_error() {
        assert!(decode_terrain(&[0; 10]).is_err());
    }

    #[test]
    fn container_bzip2_restores_stripped_header() {
        // compress a payload, strip the 4-byte BZh header, embed it in a
        // container, then decompress via the public API
        let payload: Vec<u8> = (0..=255u8).cycle().take(4096).collect();
        let mut encoder = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::new(1));
        use std::io::Write;
        encoder.write_all(&payload).unwrap();
        let compressed_full = encoder.finish().unwrap();
        assert_eq!(&compressed_full[..3], b"BZh"); // sanity
        let stripped = &compressed_full[4..];

        let mut container = vec![COMPRESSION_BZIP2];
        container.extend_from_slice(&(stripped.len() as u32).to_be_bytes());
        container.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        container.extend_from_slice(stripped);
        let out = decompress_container(&container).unwrap();
        assert_eq!(out, payload);
    }

    #[test]
    fn container_gzip_round_trip() {
        let payload = b"hello 2009scape terrain".to_vec();
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        use std::io::Write;
        encoder.write_all(&payload).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut container = vec![COMPRESSION_GZIP];
        container.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
        container.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        container.extend_from_slice(&compressed);
        assert_eq!(decompress_container(&container).unwrap(), payload);
    }

    #[test]
    fn container_none_reads_from_offset_five() {
        let mut container = vec![COMPRESSION_NONE];
        container.extend_from_slice(&3u32.to_be_bytes());
        container.extend_from_slice(&[1, 2, 3]);
        assert_eq!(decompress_container(&container).unwrap(), vec![1, 2, 3]);
    }

    #[test]
    fn palette_is_deterministic_and_sane() {
        let a = terrain_palette_color(64, 0);
        let b = terrain_palette_color(64, 0);
        assert_eq!(a, b);
        let (r, g, bl) = a;
        // u8 bounds are guaranteed by the type; just make sure it renders something
        assert!(r <= 255 && g <= 255 && bl <= 255);
    }

    #[test]
    fn hsl_primaries() {
        let (r, g, b) = hsl_to_rgb(0, 100, 50);
        assert_eq!((r, g, b), (255, 0, 0));
        let (r, g, b) = hsl_to_rgb(120, 100, 50);
        assert_eq!((r, g, b), (0, 255, 0));
    }

    /// End-to-end against the real 530 cache when it has been downloaded
    /// locally (ignored otherwise). Run with:
    /// `RS2009_CACHE_DIR=... cargo test -p rs2009-protocol -- --ignored`
    #[test]
    #[ignore]
    fn real_cache_lumbridge_decodes() {
        let dir = std::env::var("RS2009_CACHE_DIR")
            .unwrap_or_else(|_| "/home/z/my-project/cache-dl/cache".to_string());
        let Ok(cache) = DiskCache::open(&dir) else {
            eprintln!("cache not present; skipping");
            return;
        };
        let table = cache.ref_table(MAP_INDEX).unwrap();
        assert!(table.find_name("m50_50").is_some());
        let chunk = cache
            .terrain_chunk(50, 50)
            .expect("Lumbridge terrain must exist in the real cache")
            .expect("chunk present");
        let blocked = (0..64)
            .flat_map(|x| (0..64).map(move |y| (x, y)))
            .filter(|&(x, y)| !chunk.is_walkable(x, y, 0))
            .count();
        // real Lumbridge plane 0: ~13% blocked (castle + river), sanity band
        assert!((300..=900).contains(&blocked), "blocked={blocked}");
    }
}
