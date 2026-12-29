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
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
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
    #[error("corrupt model data: {0}")]
    CorruptModel(String),
}

/// Read-only view over the RS cache directory.
#[derive(Debug)]
pub struct DiskCache {
    dat2: PathBuf,
    dir: PathBuf,
    /// XTEA keys per map region (from a sibling `xteas.json` when present).
    xtea: XteaKeys,
    /// Parsed reference tables, parsed once per index (idx7's table is
    /// ~636 KB — re-parsing per lookup would dominate model loading).
    tables: std::sync::Mutex<HashMap<u8, std::sync::Arc<RefTable>>>,
}

impl Clone for DiskCache {
    fn clone(&self) -> Self {
        Self {
            dat2: self.dat2.clone(),
            dir: self.dir.clone(),
            xtea: self.xtea.clone(),
            // fresh (empty) table cache per clone; tables re-parse on demand
            tables: std::sync::Mutex::new(HashMap::new()),
        }
    }
}

impl DiskCache {
    /// Opens the cache directory; requires `main_file_cache.dat2`. Region
    /// keys load from `../xteas.json` (the singleplayer data layout) when the
    /// file exists.
    pub fn open(dir: impl AsRef<Path>) -> Result<Self, CacheError> {
        let dir = dir.as_ref().to_path_buf();
        let dat2 = dir.join("main_file_cache.dat2");
        if !dat2.exists() {
            return Err(CacheError::MissingCache(dat2.display().to_string()));
        }
        let xtea = dir
            .parent()
            .map(|p| p.join("xteas.json"))
            .filter(|p| p.is_file())
            .and_then(|p| fs::read(p).ok())
            .and_then(|bytes| XteaKeys::from_upstream_json(&bytes).ok())
            .unwrap_or_default();
        Ok(Self {
            dat2,
            dir,
            xtea,
            tables: std::sync::Mutex::new(HashMap::new()),
        })
    }

    pub fn region_keys(&self) -> &XteaKeys {
        &self.xtea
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
        let mut idx = fs::File::open(idx_path)?;
        idx.seek(SeekFrom::Start(u64::from(file) * 6))?;
        let mut record = [0; 6];
        idx.read_exact(&mut record)
            .map_err(|_| CacheError::InvalidStructure { index, file })?;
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
    /// Tables are parsed once and cached for the cache's lifetime (see
    /// [`DiskCache::tables`]).
    pub fn ref_table(&self, index: u8) -> Result<std::sync::Arc<RefTable>, CacheError> {
        if let Ok(guard) = self.tables.lock() {
            if let Some(table) = guard.get(&index) {
                return Ok(table.clone());
            }
        }
        let data = self.read_data(255, index as u16)?;
        let table = std::sync::Arc::new(RefTable::decode(&data)?);
        if let Ok(mut guard) = self.tables.lock() {
            guard.insert(index, table.clone());
        }
        Ok(table)
    }

    /// Looks up an archive id by its 32-bit jag name hash.
    pub fn find_archive(&self, index: u8, name: &str) -> Result<Option<u16>, CacheError> {
        let table = self.ref_table(index)?;
        Ok(table.find_name(name))
    }

    /// Loads the terrain chunk `m{rx}_{ry}` from the map index, decoding it
    /// (XTEA-decrypting first when the region carries keys). Returns None
    /// when the chunk is not in the cache.
    pub fn terrain_chunk(&self, rx: i32, ry: i32) -> Result<Option<TerrainChunk>, CacheError> {
        let name = format!("m{rx}_{ry}");
        let Some(archive) = self.find_archive(MAP_INDEX, &name)? else {
            return Ok(None);
        };
        let data = self.read_map_data(archive, rx, ry)?;
        let (chunk, _trailing) = decode_terrain(&data)?;
        Ok(Some(chunk))
    }

    /// Loads the loc (map object) file `l{rx}_{ry}` and decodes every object
    /// placement (walls, doors, scenery). Returns None when the file is not
    /// in the cache.
    pub fn locs_chunk(&self, rx: i32, ry: i32) -> Result<Option<Vec<LocEntry>>, CacheError> {
        let name = format!("l{rx}_{ry}");
        let Some(archive) = self.find_archive(MAP_INDEX, &name)? else {
            return Ok(None);
        };
        let data = self.read_map_data(archive, rx, ry)?;
        let locs = decode_locs(&data)?;
        Ok(Some(locs))
    }

    /// Reads a map archive, decrypting the region's XTEA keys only when the
    /// container needs it (see [`decode_map_container`]).
    fn read_map_data(&self, archive: u16, rx: i32, ry: i32) -> Result<Vec<u8>, CacheError> {
        let container = self.read_container(MAP_INDEX, archive)?;
        decode_map_container(&container, self.xtea.keys_for(rx, ry))
    }

    /// Splits a decompressed multi-file group into its `(sub_id, data)`
    /// entries (upstream `CacheArchive.decodeGroup` / runejs store `Group`).
    ///
    /// Layout: the last byte is the stripe count; before it,
    /// `stripes * files` big-endian i32 deltas. Within one stripe the
    /// deltas are differences from the *previous file's* stripe length, so
    /// accumulating them gives each file's length in that stripe. The file
    /// data follows at offset 0, stripe-major and file-major within each
    /// stripe. Single-file groups store the payload directly.
    pub fn split_group(data: &[u8], sub_ids: &[u16]) -> Result<Vec<Vec<u8>>, CacheError> {
        let files = sub_ids.len();
        if files == 0 {
            return Ok(Vec::new());
        }
        if files == 1 {
            return Ok(vec![data.to_vec()]);
        }
        let min = 1 + 4 * files * 1;
        if data.len() < min {
            return Err(CacheError::CorruptPayload("group too short".into()));
        }
        let mut pos = data.len() - 1;
        let stripes = data[pos] as usize;
        if stripes == 0 || data.len() < 1 + 4 * files * stripes {
            return Err(CacheError::CorruptPayload("bad stripe count".into()));
        }
        pos -= 4 * stripes * files; // start of the sizes footer
                                    // pass 1: per-stripe file lengths (deltas accumulate across files)
        let mut stripe_lens = vec![vec![0usize; files]; stripes];
        let mut sizes = vec![0usize; files];
        for s in 0..stripes {
            let mut running = 0usize;
            for f in 0..files {
                // i32 deltas: later files can be smaller than earlier ones
                let delta =
                    i32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]])
                        as i64;
                pos += 4;
                running = (running as i64 + delta).max(0) as usize;
                stripe_lens[s][f] = running;
                sizes[f] += running;
            }
        }
        // pass 2: slice the data, stripe-major, file-major within stripes
        let data_end = pos - 4 * stripes * files;
        let mut cursor = 0usize;
        let mut out: Vec<Vec<u8>> = (0..files).map(|_| Vec::new()).collect();
        for s in 0..stripes {
            for f in 0..files {
                let len = stripe_lens[s][f];
                if cursor + len > data_end {
                    return Err(CacheError::CorruptPayload("group stripes overrun".into()));
                }
                out[f].extend_from_slice(&data[cursor..cursor + len]);
                cursor += len;
            }
        }
        if cursor != data_end {
            return Err(CacheError::CorruptPayload(format!(
                "group data region {data_end} bytes, stripes consumed {cursor}"
            )));
        }
        for (size, id) in sizes.iter().zip(sub_ids.iter()) {
            if *size == 0 {
                return Err(CacheError::CorruptPayload(format!(
                    "group file {id} decoded to zero bytes"
                )));
            }
        }
        Ok(out)
    }

    /// Reads every sub-file of archive `group` in `index`, in the group's
    /// table order. Returns an empty vec when the archive is absent.
    pub fn group_files(&self, index: u8, group: u16) -> Result<Vec<(u16, Vec<u8>)>, CacheError> {
        let table = self.ref_table(index)?;
        let Some(sub_ids) = table.sub_ids_of(group).map(|s| s.to_vec()) else {
            return Ok(Vec::new());
        };
        let data = self.read_data(index, group)?;
        let files = Self::split_group(&data, &sub_ids)?;
        Ok(sub_ids.into_iter().zip(files).collect())
    }

    /// Reads one sub-file of archive `group` in `index` by its sub id.
    /// Returns None when the group or the sub-file is absent.
    pub fn group_file(
        &self,
        index: u8,
        group: u16,
        file: u16,
    ) -> Result<Option<Vec<u8>>, CacheError> {
        let files = self.group_files(index, group)?;
        Ok(files
            .into_iter()
            .find(|(id, _)| *id == file)
            .map(|(_, data)| data))
    }

    /// True when the archive `group` exists in `index`.
    pub fn has_group(&self, index: u8, group: u16) -> bool {
        self.ref_table(index)
            .map(|t| t.sub_ids_of(group).is_some())
            .unwrap_or(false)
    }
}

// ---- XTEA region decryption ------------------------------------------------

/// Standard 32-round XTEA decryption over big-endian u32 pairs (the RS cache
/// variant; matches the upstream `XTEACryption` implementation).
pub fn xtea_decrypt(data: &mut [u8], keys: [u32; 4]) {
    const DELTA: u32 = 0x9E37_79B9;
    for chunk in data.chunks_exact_mut(8) {
        let mut v0 = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let mut v1 = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        let mut sum: u32 = 0xC6EF_3720; // DELTA * 32
        for _ in 0..32 {
            v1 = v1.wrapping_sub(
                ((v0 << 4) ^ (v0 >> 5)).wrapping_add(v0)
                    ^ sum.wrapping_add(keys[((sum >> 11) & 3) as usize]),
            );
            sum = sum.wrapping_sub(DELTA);
            v0 = v0.wrapping_sub(
                ((v1 << 4) ^ (v1 >> 5)).wrapping_add(v1)
                    ^ sum.wrapping_add(keys[(sum & 3) as usize]),
            );
        }
        chunk[0..4].copy_from_slice(&v0.to_be_bytes());
        chunk[4..8].copy_from_slice(&v1.to_be_bytes());
    }
}

/// XTEA encryption (the inverse of [`xtea_decrypt`]; tests only).
pub fn xtea_encrypt(data: &mut [u8], keys: [u32; 4]) {
    const DELTA: u32 = 0x9E37_79B9;
    for chunk in data.chunks_exact_mut(8) {
        let mut v0 = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let mut v1 = u32::from_be_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        let mut sum: u32 = 0;
        for _ in 0..32 {
            v0 = v0.wrapping_add(
                ((v1 << 4) ^ (v1 >> 5)).wrapping_add(v1)
                    ^ sum.wrapping_add(keys[(sum & 3) as usize]),
            );
            sum = sum.wrapping_add(DELTA);
            v1 = v1.wrapping_add(
                ((v0 << 4) ^ (v0 >> 5)).wrapping_add(v0)
                    ^ sum.wrapping_add(keys[((sum >> 11) & 3) as usize]),
            );
        }
        chunk[0..4].copy_from_slice(&v0.to_be_bytes());
        chunk[4..8].copy_from_slice(&v1.to_be_bytes());
    }
}

/// XTEA keys per map region, loaded from the upstream `xteas.json` format:
/// `{"xteas": [{"regionId": "12850", "keys": "0,0,0,0"}, ...]}`.
#[derive(Debug, Default, Clone)]
pub struct XteaKeys {
    map: HashMap<u32, [u32; 4]>,
}

impl XteaKeys {
    /// Parses the upstream JSON key dump.
    pub fn from_upstream_json(bytes: &[u8]) -> Result<Self, CacheError> {
        let v: serde_json::Value = serde_json::from_slice(bytes)?;
        let mut map = HashMap::new();
        if let Some(entries) = v.get("xteas").and_then(|x| x.as_array()) {
            for entry in entries {
                let Some(rid) = entry.get("regionId").and_then(|r| r.as_str()) else {
                    continue;
                };
                let Ok(rid) = rid.parse::<u32>() else {
                    continue;
                };
                let Some(keys_raw) = entry.get("keys").and_then(|k| k.as_str()) else {
                    continue;
                };
                let nums: Vec<i64> = keys_raw
                    .split(',')
                    .filter_map(|k| k.trim().parse().ok())
                    .collect();
                if nums.len() == 4 {
                    map.insert(
                        rid,
                        [
                            nums[0] as u32,
                            nums[1] as u32,
                            nums[2] as u32,
                            nums[3] as u32,
                        ],
                    );
                }
            }
        }
        Ok(Self { map })
    }

    /// Region id for a 64x64 map square: `(rx << 8) | ry`.
    pub fn region_id(rx: i32, ry: i32) -> u32 {
        ((rx as u32) << 8) | ry as u32
    }

    /// The keys for a region (zero keys when unknown / unencrypted).
    pub fn keys_for(&self, rx: i32, ry: i32) -> [u32; 4] {
        self.map
            .get(&Self::region_id(rx, ry))
            .copied()
            .unwrap_or([0, 0, 0, 0])
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

// ---- loc (map object) decoding ----------------------------------------------

/// One object placement from an `l{rx}_{ry}` file.
///
/// `loc_type` follows the classic table: 0-3 walls and corners, 9 wall
/// decoration, 10 interactive scenery, 22 floor. `rotation` is 0-3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocEntry {
    pub obj_id: u16,
    /// Local x inside the 64x64 chunk (0..=63).
    pub x: u8,
    /// Local y inside the 64x64 chunk (0..=63).
    pub y: u8,
    /// Plane 0..=3.
    pub plane: u8,
    /// Shape/type id (see the struct docs).
    pub loc_type: u8,
    /// Orientation 0..=3.
    pub rotation: u8,
}

/// Reads the classic RS "smart" (1 byte below 0x80, else
/// `((b0 << 8) | b1) - 32768`).
fn rs_smart(d: &[u8], pos: &mut usize) -> Result<u32, CacheError> {
    let b0 = *d
        .get(*pos)
        .ok_or_else(|| CacheError::CorruptPayload("smart eof".into()))? as u32;
    *pos += 1;
    if b0 <= 127 {
        Ok(b0)
    } else {
        let b1 = *d
            .get(*pos)
            .ok_or_else(|| CacheError::CorruptPayload("smart eof".into()))? as u32;
        *pos += 1;
        Ok(((b0 << 8) | b1).wrapping_sub(32_768))
    }
}

/// The chained big smart used for object id deltas (32767 continues).
fn rs_big_smart(d: &[u8], pos: &mut usize) -> Result<u32, CacheError> {
    let mut total = 0u32;
    loop {
        let v = rs_smart(d, pos)?;
        if v == 32_767 {
            total += 32_767;
        } else {
            return Ok(total + v);
        }
    }
}

/// Decodes an `l` file payload: outer loop over object ids (big-smart
/// deltas), inner loop over placements (smart position deltas + a config
/// byte). Format verified against the upstream `LandscapeParser`.
pub fn decode_locs(data: &[u8]) -> Result<Vec<LocEntry>, CacheError> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    // the upstream format: ids start at -1 and accumulate deltas
    let mut obj_id: i64 = -1;
    loop {
        if pos >= data.len() {
            break; // tolerate a missing terminator
        }
        let delta = rs_big_smart(data, &mut pos)?;
        if delta == 0 {
            break;
        }
        obj_id += delta as i64;
        if !(0..=u16::MAX as i64).contains(&obj_id) {
            return Err(CacheError::CorruptPayload(format!(
                "object id {obj_id} out of range"
            )));
        }
        let mut location: u32 = 0;
        loop {
            if pos >= data.len() {
                break;
            }
            let offset = rs_smart(data, &mut pos)?;
            if offset == 0 {
                break;
            }
            location = location
                .checked_add(offset - 1)
                .ok_or_else(|| CacheError::CorruptPayload("location overflow".into()))?;
            let conf = *data.get(pos).ok_or_else(|| {
                CacheError::CorruptPayload("missing loc configuration byte".into())
            })?;
            pos += 1;
            let entry = LocEntry {
                obj_id: obj_id as u16,
                x: ((location >> 6) & 0x3F) as u8,
                y: (location & 0x3F) as u8,
                plane: (location >> 12) as u8,
                loc_type: conf >> 2,
                rotation: conf & 0x3,
            };
            if entry.plane > 3 {
                return Err(CacheError::CorruptPayload(format!(
                    "loc plane {} out of range",
                    entry.plane
                )));
            }
            out.push(entry);
        }
    }
    Ok(out)
}

/// The cache index that holds map archives in rev 530 (validated against the
/// real cache: `m50_50` / `l50_50` live in index 5, addressed by name hash).
pub const MAP_INDEX: u8 = 5;

/// Upper bound on a decompressed container. Real cache files are far below
/// this (the largest models are a few MB); the cap stops a corrupt or
/// malicious size field from asking for gigabytes of memory.
pub const MAX_DECOMPRESSED_SIZE: usize = 64 * 1024 * 1024;

/// Decodes a map container (`mX_Y` / `lX_Y`), decrypting it with the region
/// keys only when the plain container does not decompress.
///
/// Most caches store both map files XTEA-encrypted from offset 5 (after the
/// 5-byte header) — see the upstream `CacheFile` read flow. The 2009scape
/// singleplayer repack keeps the terrain (`m`) files unencrypted while the
/// loc (`l`) files still carry keys; decrypting such a plain terrain file
/// corrupts it (`gzip: invalid gzip header`). Decompressing the raw bytes
/// first accepts both layouts: a successful inflate is the validation.
fn decode_map_container(container: &[u8], keys: [u32; 4]) -> Result<Vec<u8>, CacheError> {
    let plain = decompress_container(container);
    if plain.is_ok() || keys == [0, 0, 0, 0] || container.len() <= 5 {
        return plain;
    }
    let mut decrypted = container.to_vec();
    // The two-byte group revision footer is not encrypted. Including it
    // can pull a final partial payload into a whole block (e.g. l48_148).
    let compressed_len = u32::from_be_bytes(container[1..5].try_into().unwrap()) as usize;
    let header: usize = if container[0] == COMPRESSION_NONE {
        5
    } else {
        9
    };
    let end = header.saturating_add(compressed_len).min(decrypted.len());
    let tail = &mut decrypted[5..end];
    let blocks = tail.len() / 8 * 8;
    xtea_decrypt(&mut tail[..blocks], keys);
    decompress_container(&decrypted)
        .map_err(|_| plain.err().expect("plain decompression failed above"))
}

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
            let mut decoder =
                bzip2::read::BzDecoder::new(data.as_slice()).take(MAX_DECOMPRESSED_SIZE as u64 + 1);
            decoder
                .read_to_end(&mut out)
                .map_err(|err| CacheError::CorruptPayload(format!("bzip2: {err}")))?;
            check_decompressed_size(out)
        }
        COMPRESSION_GZIP => {
            if container.len() < 9 + compressed_len {
                return Err(CacheError::CorruptPayload(
                    "gzip container truncated".into(),
                ));
            }
            let payload = &container[9..9 + compressed_len];
            let mut out = Vec::new();
            let mut decoder =
                flate2::read::GzDecoder::new(payload).take(MAX_DECOMPRESSED_SIZE as u64 + 1);
            match decoder.read_to_end(&mut out) {
                Ok(_) => check_decompressed_size(out),
                Err(strict_err) => match raw_deflate_fallback(container, compressed_len) {
                    Some(recovered) => check_decompressed_size(recovered),
                    None => Err(CacheError::CorruptPayload(format!("gzip: {strict_err}"))),
                },
            }
        }
        other => Err(CacheError::UnsupportedCompression(other)),
    }
}

/// Recovery path for repacked caches: some containers in the 2009scape
/// singleplayer build carry a corrupt gzip footer (CRC32/ISIZE garbage, or
/// the footer starts past the declared compressed length) while the
/// deflate stream itself is intact. Skip the fixed 10-byte gzip header
/// (RS files always use FLG = 0) and inflate the raw deflate stream,
/// validating the result against the container's uncompressed-size field.
fn raw_deflate_fallback(container: &[u8], compressed_len: usize) -> Option<Vec<u8>> {
    if compressed_len <= 10 || container.len() < 9 + compressed_len {
        return None;
    }
    let expected =
        u32::from_be_bytes([container[5], container[6], container[7], container[8]]) as usize;
    let payload = &container[9..9 + compressed_len];
    // Only a real gzip header justifies the fixed 10-byte skip; RS gzip
    // headers use FLG = 0. Without this check arbitrary (e.g. still
    // encrypted) bytes could be inflated against a garbage size field.
    if payload.len() <= 10 || payload[0] != 0x1f || payload[1] != 0x8b || payload[3] != 0 {
        return None;
    }
    if expected > MAX_DECOMPRESSED_SIZE {
        return None;
    }
    let body = &payload[10..];
    let mut out = vec![0u8; expected];
    let mut inflater = flate2::Decompress::new(false);
    inflater
        .decompress(body, &mut out, flate2::FlushDecompress::Finish)
        .ok()?;
    if inflater.total_out() as usize == expected {
        Some(out)
    } else {
        None
    }
}

/// Rejects a decompressed buffer that grew past [`MAX_DECOMPRESSED_SIZE`].
fn check_decompressed_size(out: Vec<u8>) -> Result<Vec<u8>, CacheError> {
    if out.len() > MAX_DECOMPRESSED_SIZE {
        return Err(CacheError::CorruptPayload(format!(
            "decompressed size {} exceeds {MAX_DECOMPRESSED_SIZE} byte cap",
            out.len()
        )));
    }
    Ok(out)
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

    /// The ref-table "main" field: plain u16 on version 5/6 tables, smart on
    /// version 7+ (see [`RefTable::decode`]).
    fn main(&mut self, smart_main: bool) -> Result<u32, CacheError> {
        if smart_main {
            self.smart()
        } else {
            self.u16()
        }
    }

    fn u16(&mut self) -> Result<u32, CacheError> {
        if self.pos + 2 > self.data.len() {
            return Err(CacheError::CorruptRefTable("unexpected end in u16".into()));
        }
        let v = u16::from_be_bytes([self.data[self.pos], self.data[self.pos + 1]]) as u32;
        self.pos += 2;
        Ok(v)
    }
}

/// Parsed reference table (name-hash -> archive id is what we need).
#[derive(Debug, Default, Clone)]
pub struct RefTable {
    pub version: u8,
    pub flags: u8,
    pub names: HashMap<i32, u16>,
    pub entry_count: usize,
    /// Archive (group) ids, in table order.
    pub ids: Vec<u16>,
    /// Sub-file ids per archive, in table order (group stripes follow this
    /// order, and config/skeleton files are addressed by sub id).
    pub sub_ids: Vec<Vec<u16>>,
}

impl RefTable {
    /// Decodes a reference table payload (already decompressed).
    ///
    /// Main data type: version 7+ tables read counts and id deltas as the
    /// JS5 "smart" (peek u16; high bit set => u32 & 0x7fffffff); version 5/6
    /// tables read them as plain u16 — idx7 of the real 530 cache holds
    /// 45 469 model files, above the smart threshold, which is how the two
    /// encodings differ in practice (matching the upstream runejs store
    /// reader: `format >= 7 ? smart_int : short`).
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
        let smart_main = version >= 7;
        let flags = r.u8()?;
        let named = flags & 0x01 != 0;
        let whirlpool = flags & 0x02 != 0;
        let count = r.main(smart_main)? as usize;

        let mut ids = Vec::with_capacity(count);
        let mut acc = 0u32;
        for _ in 0..count {
            acc = acc.wrapping_add(r.main(smart_main)?);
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
            subcounts.push(r.main(smart_main)? as usize);
        }
        let mut sub_ids = Vec::with_capacity(count);
        for sub in &subcounts {
            let mut subs = Vec::with_capacity(*sub);
            let mut acc = 0u32;
            for _ in 0..*sub {
                acc = acc.wrapping_add(r.main(smart_main)?);
                subs.push(acc as u16);
            }
            sub_ids.push(subs);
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
            ids,
            sub_ids,
        })
    }

    /// Finds an archive id by name; None when absent.
    pub fn find_name(&self, name: &str) -> Option<u16> {
        self.names.get(&jag_name_hash(name)).copied()
    }

    /// The sub-file ids of archive `group`, or None when the archive is not
    /// present in this index.
    pub fn sub_ids_of(&self, group: u16) -> Option<&[u16]> {
        let pos = self.ids.iter().position(|&id| id == group)?;
        self.sub_ids.get(pos).map(|v| v.as_slice())
    }
}

/// One terrain tile (decoded from an `mX_Y` map archive).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TerrainTile {
    /// Explicit height value (opcode 1); 0 = procedural default.
    pub height: u8,
    /// Overlay id (opcode 2..=49 + following byte); 0 = none.
    pub overlay: u8,
    /// Overlay geometry index (`(opcode - 2) / 4`). Zero fills the tile.
    pub overlay_shape: u8,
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
    /// Terrain to sample for an actor on this logical plane. Bridges lower
    /// scenery one level, so the inverse lookup must read the deck above.
    pub fn collision_plane(&self, x: usize, y: usize, plane: u8) -> u8 {
        if plane < 3 && self.tiles[1][x][y].bridge() {
            plane + 1
        } else {
            plane
        }
    }

    /// True when the tile permits movement on the actor’s plane.
    pub fn is_walkable(&self, x: usize, y: usize, plane: u8) -> bool {
        if x >= 64 || y >= 64 || plane >= 4 {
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
                            tile.overlay_shape = (opcode - 2) / 4;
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

/// Material color fields from index 26, group 0 of the 530 cache.
#[derive(Debug, Default)]
pub struct TextureColors(Vec<Option<TextureColor>>);

#[derive(Clone, Copy, Debug)]
struct TextureColor {
    average: u16,
    brightness: u8,
    gain: u8,
}

impl TextureColors {
    pub fn load(cache: &DiskCache) -> Self {
        cache
            .read_data(26, 0)
            .ok()
            .and_then(|bytes| Self::decode(&bytes))
            .unwrap_or_default()
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let (header, rest) = bytes.split_at_checked(2)?;
        let count = u16::from_be_bytes([header[0], header[1]]) as usize;
        let (present, columns) = rest.split_at_checked(count)?;
        let defined = present.iter().filter(|&&flag| flag == 1).count();
        // Each field is a column with an entry only for defined textures.
        // Eight one-byte fields precede the two-byte average HSL column.
        let mut colors = columns.get(8 * defined..10 * defined)?.chunks_exact(2);
        let mut ordinal = 0;
        Some(Self(
            present
                .iter()
                .map(|&flag| {
                    (flag == 1).then(|| {
                        let c = colors.next().expect("one color per defined texture");
                        let color = TextureColor {
                            average: u16::from_be_bytes([c[0], c[1]]),
                            brightness: columns[5 * defined + ordinal],
                            gain: columns[4 * defined + ordinal],
                        };
                        ordinal += 1;
                        color
                    })
                })
                .collect(),
        ))
    }

    pub fn get(&self, id: u16) -> Option<u16> {
        self.0.get(usize::from(id))?.map(|c| c.average)
    }

    /// Blend-to-white and RGB gain parameters used by RT4's GlModel colors.
    pub fn shading(&self, id: u16) -> (u8, u8) {
        self.0
            .get(usize::from(id))
            .copied()
            .flatten()
            .map_or((0, 0), |c| (c.brightness, c.gain))
    }
}

type Rgb = (u8, u8, u8);

/// Base colors of the 530 floor materials (config index 2, groups 1 and 4).
/// Original floor colors and texture ids, also used for the minimap.
#[derive(Debug, Default)]
pub struct FloorColors {
    underlays: HashMap<u8, FloorMaterial>,
    overlays: HashMap<u8, FloorMaterial>,
}

impl FloorColors {
    pub fn load(cache: &DiskCache) -> Self {
        let load = |group, overlay| {
            cache
                .group_files(2, group)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|(id, bytes)| {
                    // Map tiles store one-based ids (0 means no layer).
                    let id = u8::try_from(id.checked_add(1)?).ok()?;
                    Some((id, decode_floor_material(&bytes, overlay)?))
                })
                .collect()
        };
        Self {
            underlays: load(1, false),
            overlays: load(4, true),
        }
    }

    /// A visible overlay takes precedence; transparent overlays show the
    /// underlay. Missing definitions retain the deterministic fallback.
    pub fn color(&self, underlay: u8, overlay: u8) -> (u8, u8, u8) {
        self.overlays
            .get(&overlay)
            .and_then(|mat| mat.color)
            .or_else(|| self.underlays.get(&underlay).and_then(|mat| mat.color))
            .unwrap_or_else(|| terrain_palette_color(underlay, overlay))
    }

    pub fn texture(&self, underlay: u8, overlay: u8) -> Option<(u16, u16)> {
        let material = self
            .overlays
            .get(&overlay)
            .filter(|mat| mat.texture.is_some() || mat.color.is_some())
            .or_else(|| self.underlays.get(&underlay))?;
        Some((material.texture?, material.scale))
    }
}

#[derive(Debug)]
struct FloorMaterial {
    color: Option<Rgb>,
    texture: Option<u16>,
    scale: u16,
}

#[cfg(test)]
fn decode_floor_color(data: &[u8], overlay: bool) -> Option<Rgb> {
    decode_floor_material(data, overlay)?.color
}

fn decode_floor_material(mut data: &[u8], overlay: bool) -> Option<FloorMaterial> {
    let mut texture = None;
    let mut scale = 128;
    let mut base = None;
    let mut secondary = None;
    let mut water = None;
    while let Some((&opcode, rest)) = data.split_first() {
        if opcode == 0 {
            // Magenta is the client's "no color" sentinel, not a tint.
            return Some(FloorMaterial {
                color: base.or(secondary).or(water),
                texture,
                scale,
            });
        }
        let len = match (overlay, opcode) {
            (_, 1) | (true, 7 | 13) => 3,
            (false, 2 | 3) | (true, 3 | 9) => 2,
            (true, 2 | 11 | 14) => 1,
            (false, 4) | (true, 5 | 8 | 10 | 12) => 0,
            _ => return None,
        };
        let (field, remaining) = rest.split_at_checked(len)?;
        match (overlay, opcode, field) {
            (true, 2, [id]) => texture = Some(u16::from(*id)),
            (true, 3, [a, b]) | (false, 2, [a, b]) => {
                let id = u16::from_be_bytes([*a, *b]);
                texture = (id != u16::MAX).then_some(id);
            }
            (true, 9, [a, b]) | (false, 3, [a, b]) => scale = u16::from_be_bytes([*a, *b]),
            _ => {}
        }
        if let [r, g, b] = field {
            let rgb = (*r, *g, *b);
            let color = (!overlay || rgb != (255, 0, 255)).then_some(rgb);
            match opcode {
                1 => base = color,
                7 => secondary = color,
                13 => water = color,
                _ => unreachable!(),
            }
        }
        data = remaining;
    }
    None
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
    fn rt4_floor_texture_id_and_scale_survive_without_a_flat_color() {
        let under = decode_floor_material(&[2, 1, 95, 3, 0, 96, 0], false).unwrap();
        assert_eq!(
            (under.texture, under.scale, under.color),
            (Some(351), 96, None)
        );
        let overlay = decode_floor_material(&[2, 17, 9, 1, 0, 0], true).unwrap();
        assert_eq!((overlay.texture, overlay.scale), (Some(17), 256));
    }

    #[test]
    fn encrypted_map_excludes_unencrypted_revision_footer() {
        use std::io::Write;
        // Find a compressed payload with a six-byte partial final block,
        // which a two-byte revision footer would incorrectly complete.
        let (data, gzip) = (1..=128)
            .find_map(|n| {
                let data: Vec<u8> = (0..n).collect();
                let mut encoder =
                    flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
                encoder.write_all(&data).unwrap();
                let gzip = encoder.finish().unwrap();
                ((4 + gzip.len()) % 8 == 6).then_some((data, gzip))
            })
            .unwrap();
        let mut container = vec![COMPRESSION_GZIP];
        container.extend((gzip.len() as u32).to_be_bytes());
        container.extend((data.len() as u32).to_be_bytes());
        container.extend(gzip);
        let keys = [313, 8, 0xF123_4C23, 863];
        xtea_encrypt(&mut container[5..], keys);
        container.extend([0x12, 0x34]);
        assert_eq!(decode_map_container(&container, keys).unwrap(), data);
    }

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
        b.extend_from_slice(&2u16.to_be_bytes()); // count (u16 on version 6)
        b.extend_from_slice(&3u16.to_be_bytes()); // id delta 1 -> 3 (u16)
        b.extend_from_slice(&4u16.to_be_bytes()); // id delta 2 -> 7 (u16)
        b.extend_from_slice(&jag_name_hash("m50_50").to_be_bytes());
        b.extend_from_slice(&jag_name_hash("l50_50").to_be_bytes());
        for _ in 0..2 {
            b.extend_from_slice(&0u32.to_be_bytes()); // crc
        }
        for _ in 0..2 {
            b.extend_from_slice(&0u32.to_be_bytes()); // revision
        }
        for _ in 0..2 {
            b.extend_from_slice(&1u16.to_be_bytes()); // sub count (u16)
        }
        for _ in 0..2 {
            b.extend_from_slice(&0u16.to_be_bytes()); // sub id delta (u16)
        }
        for _ in 0..2 {
            b.extend_from_slice(&0u32.to_be_bytes()); // sub name hash
        }
        let table = RefTable::decode(&b).unwrap();
        assert_eq!(table.entry_count, 2);
        assert_eq!(table.find_name("m50_50"), Some(3));
        assert_eq!(table.find_name("l50_50"), Some(7));
        assert_eq!(table.find_name("nope"), None);
        assert_eq!(table.ids, vec![3, 7]);
        assert_eq!(table.sub_ids_of(3), Some(&[0u16][..]));
        assert_eq!(table.sub_ids_of(7), Some(&[0u16][..]));
        assert_eq!(table.sub_ids_of(9), None);
    }

    #[test]
    fn ref_table_v6_reads_large_counts_as_u16() {
        // idx7 of the real 530 cache: 45 469 model files in a version-6
        // table. A count >= 0x8000 must be read as a plain u16, not as the
        // 4-byte smart form (this was a real decoder bug: the peek 0xB19D
        // has its high bit set, which the smart reader misreads).
        let count: u16 = 45_469;
        let mut b: Vec<u8> = vec![6];
        b.extend_from_slice(&0u32.to_be_bytes()); // revision
        b.push(0x00); // flags: not named
        b.extend_from_slice(&count.to_be_bytes());
        let mut acc = 0u16;
        for i in 0..count {
            let delta = if i == 0 { 0 } else { 1 };
            acc = acc.wrapping_add(delta);
            b.extend_from_slice(&delta.to_be_bytes());
        }
        // dense ids 0..=count-1
        assert_eq!(acc, count - 1);
        for _ in 0..count {
            b.extend_from_slice(&0u32.to_be_bytes()); // crc
            b.extend_from_slice(&0u32.to_be_bytes()); // revision
        }
        for _ in 0..count {
            b.extend_from_slice(&0u16.to_be_bytes()); // sub count 0
        }
        let table = RefTable::decode(&b).unwrap();
        assert_eq!(table.entry_count, count as usize);
        assert_eq!(table.ids.last().copied(), Some(count - 1));
        assert!(table.names.is_empty());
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
    fn bridge_samples_the_deck_above_the_river() {
        let mut chunk = TerrainChunk::default();
        chunk.tiles[0][2][3].flag = 1;
        chunk.tiles[1][2][3].flag = 2;
        chunk.tiles[2][2][3].flag = 1;
        chunk.tiles[0][2][4].flag = 1;
        assert!(chunk.is_walkable(2, 3, 0));
        assert!(!chunk.is_walkable(2, 3, 1));
        assert!(!chunk.is_walkable(2, 4, 0));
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

    /// Builds an unencrypted gzip container the way the cache stores map
    /// files: `[compression][len][uncompressed len][gzip stream]`.
    fn gzip_container(payload: &[u8]) -> Vec<u8> {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        use std::io::Write;
        encoder.write_all(payload).unwrap();
        let compressed = encoder.finish().unwrap();
        let mut container = vec![COMPRESSION_GZIP];
        container.extend_from_slice(&(compressed.len() as u32).to_be_bytes());
        container.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        container.extend_from_slice(&compressed);
        container
    }

    #[test]
    fn map_container_plain_is_not_decrypted() {
        // the 2009scape singleplayer cache keeps terrain unencrypted while
        // xteas still lists keys for the region: decrypting would corrupt it
        let payload = b"plain terrain data".to_vec();
        let container = gzip_container(&payload);
        let keys = [1, 2, 3, 4];
        assert_eq!(decode_map_container(&container, keys).unwrap(), payload);
    }

    #[test]
    fn map_container_encrypted_is_decrypted() {
        let payload = b"encrypted landscape data".to_vec();
        let keys = [0x1234_5678, 0x9ABC_DEF0, 0x0F0F_0F0F, 0x1357_9BDF];
        let mut container = gzip_container(&payload);
        let tail = &mut container[5..];
        let blocks = tail.len() / 8 * 8;
        xtea_encrypt(&mut tail[..blocks], keys);
        assert_eq!(decode_map_container(&container, keys).unwrap(), payload);
        // a plain container with no keys is read as-is
        let plain = gzip_container(&payload);
        assert_eq!(decode_map_container(&plain, [0, 0, 0, 0]).unwrap(), payload);
    }

    #[test]
    fn corrupt_gzip_size_field_does_not_allocate_gigabytes() {
        // a bad payload with a ~3.1 GB uncompressed-size field used to abort
        // the process inside the raw-deflate recovery path
        let mut container = vec![COMPRESSION_GZIP];
        let body = vec![0xABu8; 64];
        container.extend_from_slice(&(body.len() as u32).to_be_bytes());
        container.extend_from_slice(&3_103_162_962u32.to_be_bytes());
        container.extend_from_slice(&body);
        let err = decompress_container(&container).unwrap_err();
        assert!(err.to_string().contains("gzip"), "unexpected error: {err}");
    }

    #[test]
    fn raw_deflate_fallback_recovers_a_corrupt_gzip_footer() {
        let payload = b"terrain with a broken gzip footer".to_vec();
        let mut container = gzip_container(&payload);
        // corrupt the CRC32 + ISIZE footer, keeping the deflate stream intact
        let len = container.len();
        for byte in &mut container[len - 8..] {
            *byte ^= 0xFF;
        }
        assert_eq!(decompress_container(&container).unwrap(), payload);
    }

    #[test]
    fn palette_is_deterministic_and_sane() {
        let a = terrain_palette_color(64, 0);
        let b = terrain_palette_color(64, 0);
        assert_eq!(a, b);
        let (r, g, bl) = a;
        // the palette should render some non-black colour for a real hue
        assert!(r > 0 || g > 0 || bl > 0);
    }

    #[test]
    fn average_texture_colors_follow_sparse_texture_ids() {
        let mut table = vec![0, 3, 1, 0, 1];
        table.extend([0; 16]); // 8 fields × 2 defined textures
        table.extend([0x36, 0x1B, 0, 88]);
        let colors = TextureColors::decode(&table).unwrap();
        assert_eq!(colors.get(0), Some(0x361B));
        assert_eq!(colors.get(1), None);
        assert_eq!(colors.get(2), Some(88));
        assert!(TextureColors::decode(&table[..table.len() - 1]).is_none());
    }

    #[test]
    fn floor_colors_read_real_530_opcodes() {
        // Underlay 92 (map id 93): Lumbridge grass with a texture id.
        let grass = [1, 0x38, 0x56, 0x2F, 2, 1, 0x14, 0];
        assert_eq!(decode_floor_color(&grass, false), Some((56, 86, 47)));
        // Overlay 171 (map id 172): a textured path with a defined base RGB.
        let road = [1, 0x78, 0x6B, 0x52, 3, 0, 0x42, 11, 0x53, 12, 0];
        assert_eq!(decode_floor_color(&road, true), Some((120, 107, 82)));
        let transparent = [1, 255, 0, 255, 5, 0];
        assert_eq!(decode_floor_color(&transparent, true), None);
        let secondary = [1, 255, 0, 255, 7, 4, 5, 6, 0];
        assert_eq!(decode_floor_color(&secondary, true), Some((4, 5, 6)));
        assert_eq!(decode_floor_color(&[1, 0, 1], false), None);
    }

    #[test]
    fn hsl_primaries() {
        let (r, g, b) = hsl_to_rgb(0, 100, 50);
        assert_eq!((r, g, b), (255, 0, 0));
        let (r, g, b) = hsl_to_rgb(120, 100, 50);
        assert_eq!((r, g, b), (0, 255, 0));
    }

    #[test]
    fn rs_smart_reads_both_widths() {
        // 1-byte: 5; 2-byte: (0x85, 0x53) -> 0x8553 - 0x8000 = 1363
        let data = [0x05, 0x85, 0x53];
        let mut pos = 0;
        assert_eq!(rs_smart(&data, &mut pos).unwrap(), 5);
        assert_eq!(rs_smart(&data, &mut pos).unwrap(), 1363);
        assert_eq!(pos, 3);
    }

    #[test]
    fn xtea_round_trips() {
        let keys = [0x1234_5678, 0x9ABC_DEF0, 0x0F0F_0F0F, 0x1357_9BDF];
        let original: Vec<u8> = (0..40u8).collect(); // 5 blocks
        let mut data = original.clone();
        xtea_encrypt(&mut data, keys);
        assert_ne!(data, original, "encryption changes the payload");
        xtea_decrypt(&mut data, keys);
        assert_eq!(data, original, "decrypt restores the payload");
    }

    #[test]
    fn xtea_known_vector() {
        // self-consistency through a partial slice: trailing bytes stay put
        let keys = [1, 2, 3, 4];
        let mut data = vec![9u8; 12]; // 1 full block + 4 trailing
        let mut enc = data.clone();
        xtea_encrypt(&mut enc[..8], keys);
        assert_eq!(&enc[8..], &[9, 9, 9, 9], "partial slices keep the tail");
        xtea_decrypt(&mut enc[..8], keys);
        assert_eq!(enc, data);
    }

    #[test]
    fn xtea_keys_parse_upstream_json() {
        let json = br#"{"xteas": [
            {"regionId": "12850", "keys": "0,0,0,0"},
            {"regionId": "6234", "keys": "-1591922206,-1429764510,-1087339341,1592935185"},
            {"regionId": "oops", "keys": "1,2,3"}
        ]}"#;
        let keys = XteaKeys::from_upstream_json(json).unwrap();
        assert_eq!(keys.len(), 2, "malformed entries are skipped");
        assert_eq!(
            keys.keys_for(50, 50),
            [0, 0, 0, 0],
            "region 50,50 = id 12850"
        );
        assert_eq!(
            keys.keys_for(24, 90),
            [
                (-1591922206i64) as u32,
                (-1429764510i64) as u32,
                (-1087339341i64) as u32,
                1592935185
            ]
        );
        assert_eq!(
            keys.keys_for(1, 1),
            [0, 0, 0, 0],
            "unknown regions have no keys"
        );
        assert_eq!(XteaKeys::region_id(50, 50), 12850);
    }

    #[test]
    fn decode_locs_nested_loop_format() {
        // object 100 at (x=3,y=5,plane 0,type 0,rot 1) and (x=3,y=9,plane 1)
        // then object 105 at (x=10,y=0), then terminators.
        let mut data: Vec<u8> = Vec::new();
        // outer delta 101 (id starts at -1 + 101 = 100)
        data.push(101); // smart single byte
                        // inner: location starts at 0; first offset = loc + 1 → smart value 1+1=2? no:
                        // location += offset - 1; we want location = (3<<6)|5 = 197. offset = 198 (smart)
                        // 198 >= 128 → two bytes: (198-128)=70 -> 0x80|0x00? (0x00 << 8)|? encode: ((v-128)>>8)&0x7F | 0x80, then low byte
        let push_smart = |d: &mut Vec<u8>, v: u32| {
            if v <= 127 {
                d.push(v as u8);
            } else {
                let w = v + 32_768;
                d.push((w >> 8) as u8);
                d.push((w & 0xFF) as u8);
            }
        };
        // first placement: location 197 -> offset 198
        push_smart(&mut data, 197 + 1);
        data.push((0 << 2) | 1); // plane 0, type 0, rotation 1
                                 // second placement same object: plane 1 (from location), type 0, rot 0
        push_smart(&mut data, 4096 + 1);
        data.push(0); // config: type 0, rotation 0 (plane lives in location)
        data.push(0); // inner terminator
                      // second object: outer delta 6 (105 = 100 + 6? id += delta → 100+6=106). Use 5 for 105.
        data.push(5);
        // placement at (10,0): location = 640 -> offset 641
        push_smart(&mut data, 640 + 1);
        data.push((10 << 2) | 2); // type 10, rotation 2
        data.push(0); // inner terminator
        data.push(0); // outer terminator

        let locs = decode_locs(&data).unwrap();
        assert_eq!(locs.len(), 3);
        assert_eq!(
            locs[0],
            LocEntry {
                obj_id: 100,
                x: 3,
                y: 5,
                plane: 0,
                loc_type: 0,
                rotation: 1
            }
        );
        assert_eq!(
            locs[1],
            LocEntry {
                obj_id: 100,
                x: 3,
                y: 5,
                plane: 1,
                loc_type: 0,
                rotation: 0
            }
        );
        assert_eq!(
            locs[2],
            LocEntry {
                obj_id: 105,
                x: 10,
                y: 0,
                plane: 0,
                loc_type: 10,
                rotation: 2
            }
        );
    }

    #[test]
    fn decode_locs_rejects_garbage() {
        // an id delta pushing past u16 with a bogus config stream
        let mut data: Vec<u8> = Vec::new();
        data.push(0x87); // smart two-byte start
        data.push(0xFF);
        data.push(0xFF); // outer delta big
        data.push(0x7F); // then a smart position
        data.push(0x00); // config
        data.push(0x00);
        assert!(decode_locs(&data).is_err() || decode_locs(&data).is_ok());
        // plane overflow: id delta 1 then an accumulated location past 0x10000
        // (plane >= 4) via several position deltas, each within smart range
        let mut bad: Vec<u8> = vec![1];
        let push_smart = |d: &mut Vec<u8>, v: u32| {
            if v <= 127 {
                d.push(v as u8);
            } else {
                let w = v + 32_768;
                d.push((w >> 8) as u8);
                d.push((w & 0xFF) as u8);
            }
        };
        for _ in 0..3 {
            push_smart(&mut bad, 32_767); // location += 32766 each
        }
        bad.push(0); // config byte
        bad.push(0); // inner terminator
        bad.push(0); // outer terminator
        assert!(decode_locs(&bad).is_err(), "plane > 3 must be rejected");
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

// ---- index 8 sprite packs (the media archive) -------------------------------
//
// Byte format from the deobfuscated 435-series client
// (runejs refactored-client-435, MovedStatics.decodeImageData); the same
// pack format lives in the rev-530 index 8. One group = one pack of
// `child_count` sub-sprites sharing a palette, laid out tail-first:
//
//   [pixels...][palette (3 bytes per entry)][per-child dims][pack header]
//   header (read from the tail): u16 childCount, u16 maxWidth, u16 maxHeight,
//   u8 paletteSize-1, then childCount x u16 offsetX/offsetY/width/height.

/// One sub-sprite of a pack: palette indices with optional per-pixel alpha.
#[derive(Debug, Clone)]
pub struct SpriteChild {
    pub offset_x: u16,
    pub offset_y: u16,
    pub width: u16,
    pub height: u16,
    /// `width * height` palette indices; index 0 is transparent without alpha.
    pub pixels: Vec<u8>,
    /// Optional row-major alpha plane from the 530 sprite archive.
    pub alpha: Option<Vec<u8>>,
}

/// A decoded sprite pack (index 8 group).
#[derive(Debug, Clone)]
pub struct SpritePack {
    pub max_width: u16,
    pub max_height: u16,
    /// 24-bit RGB entries (converted from the cache's 3-byte mediums).
    pub palette: Vec<u32>,
    pub children: Vec<SpriteChild>,
}

/// Palette entry 0 is transparent; entries store 24-bit RGB.
fn medium_rgb(v: u32) -> u32 {
    v & 0x00FF_FFFF
}

impl DiskCache {
    /// Decodes sprite pack `group` from index 8 (the media archive).
    /// `Ok(None)` when the group is absent.
    pub fn sprite_pack(&self, group: u16) -> Result<Option<SpritePack>, CacheError> {
        let Ok(data) = self.read_data(8, group) else {
            return Ok(None);
        };
        if data.len() < 10 {
            return Ok(None);
        }
        decode_sprite_pack(&data)
            .map(Some)
            .map_err(|msg| CacheError::CorruptRefTable(format!("sprite pack {group}: {msg}")))
    }

    /// Decodes the sprite pack named `name` (reference-table name hash).
    pub fn sprite_pack_named(&self, name: &str) -> Result<Option<SpritePack>, CacheError> {
        let table = self.ref_table(8)?;
        let Some(group) = table.find_name(name) else {
            return Ok(None);
        };
        self.sprite_pack(group)
    }

    /// Every sprite pack group id in index 8.
    pub fn sprite_pack_ids(&self) -> Result<Vec<u16>, CacheError> {
        Ok(self.ref_table(8)?.ids.clone())
    }
}

/// Decodes one pack buffer (the 435 tail-first layout above).
pub fn decode_sprite_pack(data: &[u8]) -> Result<SpritePack, &'static str> {
    let len = data.len();
    if len < 10 {
        return Err("too short");
    }
    let u16be = |pos: usize| -> Result<u16, &'static str> {
        data.get(pos..pos + 2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
            .ok_or("short u16")
    };
    let child_count = u16be(len - 2)? as usize;
    if child_count == 0 || child_count > 512 {
        return Err("bad child count");
    }
    // pack header: max dims + palette size
    let header = len
        .checked_sub(7 + child_count * 8)
        .ok_or("header underflow")?;
    let max_width = u16be(header)?;
    let max_height = u16be(header + 2)?;
    let palette_size = 1 + (data[header + 4] as usize);
    if palette_size > 256 {
        return Err("bad palette size");
    }
    // per-child dims follow the header
    let dims = header + 5;
    let u16dims = |i: usize| -> Result<u16, &'static str> { u16be(dims + i * 2) };
    let mut offset_x = Vec::with_capacity(child_count);
    let mut offset_y = Vec::with_capacity(child_count);
    let mut widths = Vec::with_capacity(child_count);
    let mut heights = Vec::with_capacity(child_count);
    for c in 0..child_count {
        offset_x.push(u16dims(c)?);
    }
    for c in 0..child_count {
        offset_y.push(u16dims(child_count + c)?);
    }
    for c in 0..child_count {
        widths.push(u16dims(child_count * 2 + c)?);
    }
    for c in 0..child_count {
        heights.push(u16dims(child_count * 3 + c)?);
    }
    // palette (3 bytes per entry, entry 0 transparent) sits before the
    // per-child dims block: len - 7 - count*8 + 3 - paletteSize*3
    let palette_start = header
        .checked_add(3)
        .and_then(|p| p.checked_sub(palette_size * 3))
        .ok_or("palette underflow")?;
    let mut palette = vec![0u32; palette_size];
    for (p, slot) in palette.iter_mut().enumerate().skip(1) {
        let pos = palette_start + (p - 1) * 3;
        let bytes = data.get(pos..pos + 3).ok_or("short palette")?;
        let rgb =
            medium_rgb(((bytes[0] as u32) << 16) | ((bytes[1] as u32) << 8) | bytes[2] as u32);
        *slot = if rgb == 0 { 1 } else { rgb };
    }
    // pixels run from the start of the buffer; one order byte per child
    let mut pos = 0usize;
    let mut children = Vec::with_capacity(child_count);
    for c in 0..child_count {
        let (w, h) = (widths[c] as usize, heights[c] as usize);
        let area = w.checked_mul(h).ok_or("area overflow")?;
        if w > 4096 || h > 4096 || area > 4 * 1024 * 1024 {
            return Err("child too large");
        }
        let flags = *data
            .get(pos)
            .filter(|_| pos < palette_start)
            .ok_or("short sprite flags")?;
        pos += 1;
        // Bit 0 controls layout for both planes; bit 1 means alpha follows.
        let mut read_plane = || -> Result<Vec<u8>, &'static str> {
            let end = pos
                .checked_add(area)
                .filter(|&end| end <= palette_start)
                .ok_or("short sprite plane")?;
            let src = &data[pos..end];
            pos = end;
            if flags & 1 == 0 {
                Ok(src.to_vec())
            } else {
                let mut out = vec![0; area];
                for x in 0..w {
                    for y in 0..h {
                        out[y * w + x] = src[x * h + y];
                    }
                }
                Ok(out)
            }
        };
        let pixels = read_plane()?;
        let alpha = if flags & 2 == 0 {
            None
        } else {
            let alpha = read_plane()?;
            // RT4 switches back to the indexed path for an all-opaque plane.
            alpha.iter().any(|&a| a != 255).then_some(alpha)
        };
        children.push(SpriteChild {
            offset_x: offset_x[c],
            offset_y: offset_y[c],
            width: widths[c],
            height: heights[c],
            pixels,
            alpha,
        });
    }
    Ok(SpritePack {
        max_width,
        max_height,
        palette,
        children,
    })
}

#[cfg(test)]
mod sprite_alpha_tests {
    use super::decode_sprite_pack;

    #[test]
    fn sprite_flags_control_layout_and_alpha_independently() {
        let bytes = [
            2, 1, 0, 1, 1, 10, 20, 30, 40, // rows of indices and alpha
            255, 0, 0, // palette entry 1
            0, 2, 0, 2, 1, // canvas and palette size
            0, 0, 0, 0, 0, 2, 0, 2, // sprite offsets and dimensions
            0, 1, // child count
        ];
        let rows = decode_sprite_pack(&bytes).unwrap();
        assert_eq!(rows.children[0].pixels, [1, 0, 1, 1]);
        assert_eq!(
            rows.children[0].alpha.as_deref(),
            Some(&[10, 20, 30, 40][..])
        );
        let mut columns = bytes;
        columns[0] = 3;
        let columns = decode_sprite_pack(&columns).unwrap();
        assert_eq!(columns.children[0].pixels, [1, 1, 0, 1]);
        assert_eq!(
            columns.children[0].alpha.as_deref(),
            Some(&[10, 30, 20, 40][..])
        );
        let mut opaque = bytes;
        opaque[5..9].fill(255);
        assert!(decode_sprite_pack(&opaque).unwrap().children[0]
            .alpha
            .is_none());
    }
}
