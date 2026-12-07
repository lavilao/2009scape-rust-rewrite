//! JS5 file server (port 43593): serves the RS cache
//! (`main_file_cache.dat2` + `main_file_cache.idxN`).
//!
//! Cache format (standard since the 317-era update server, unchanged for 530):
//! * `idx` file: 6-byte record per file id at offset `file * 6`:
//!   `[container_size u24][first_block u24]`
//! * `dat2`: 520-byte blocks; each block header is
//!   `[chunk_index u8][bytes_in_this_block u8][next_block u24]` followed by
//!   up to 512 data bytes
//! * container = `[compression u8][compressed_length u24][data...]`
//! * JS5 response = `[index u8][file u16][compression u8][length u24]` +
//!   container body, chunked in 512-byte pieces (see `rs2009-protocol::js5`)
//!
//! If the cache directory is missing (fresh clone without the game data),
//! the server answers requests with a "file unavailable" state rather than
//! crashing, so the launcher flow can still be exercised.

use rs2009_protocol::js5::{
    decode_js5_request, encode_js5_response_chunked, Js5Request, JS5_COMPRESSION_BZIP2,
    JS5_COMPRESSION_GZIP, JS5_COMPRESSION_NONE,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracing::warn;

/// 520-byte data blocks in dat2 (530-era format).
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
}

/// Read-only view over the RS cache directory.
#[derive(Debug, Clone)]
pub struct Cache {
    pub dat2: PathBuf,
    pub idx_dir: PathBuf,
}

impl Cache {
    /// Locates the standard cache layout (singleplayer edition).
    pub fn open(cache_dir: impl AsRef<Path>) -> Result<Self, CacheError> {
        let dir = cache_dir.as_ref();
        let dat2 = dir.join("main_file_cache.dat2");
        if !dat2.exists() {
            return Err(CacheError::MissingCache(dat2.display().to_string()));
        }
        Ok(Self {
            dat2,
            idx_dir: dir.to_path_buf(),
        })
    }

    /// Opens a cache, tolerating absence (logs and returns None).
    pub fn open_optional(cache_dir: impl AsRef<Path>) -> Option<Self> {
        match Self::open(cache_dir) {
            Ok(c) => Some(c),
            Err(err) => {
                warn!(error = %err, "cache unavailable; JS5 server will serve errors");
                None
            }
        }
    }

    fn idx_path(&self, index: u8) -> PathBuf {
        self.idx_dir.join(format!("main_file_cache.idx{index}"))
    }

    /// Reads the full container bytes for `file` in `index`.
    pub fn read_container(&self, index: u8, file: u16) -> Result<Vec<u8>, CacheError> {
        let idx_path = self.idx_path(index);
        if index != 255 && !idx_path.exists() {
            return Err(CacheError::InvalidStructure { index, file });
        }
        let idx_len = if index == 255 {
            // 255 is a virtual index: no idx file, only dat2-embedded tables in
            // some distributions. We support it only when idx255 exists.
            if idx_path.exists() {
                fs::metadata(&idx_path)?.len() as u64
            } else {
                return Err(CacheError::InvalidStructure { index, file });
            }
        } else {
            fs::metadata(&idx_path)?.len() as u64
        };
        let record_offset = file as u64 * 6;
        if record_offset + 6 > idx_len {
            return Err(CacheError::InvalidStructure { index, file });
        }
        let mut idx_file = fs::File::open(&idx_path)?;
        use std::io::{Read, Seek, SeekFrom};
        idx_file.seek(SeekFrom::Start(record_offset))?;
        let mut record = [0u8; 6];
        idx_file.read_exact(&mut record)?;
        let size = ((record[0] as usize) << 16) | ((record[1] as usize) << 8) | record[2] as usize;
        let mut next_block =
            ((record[3] as usize) << 16) | ((record[4] as usize) << 8) | record[5] as usize;

        let mut dat = fs::File::open(&self.dat2)?;
        let mut container = Vec::with_capacity(size);
        let mut expected_chunk = 0u16;
        let mut block_buf = [0u8; BLOCK_SIZE];
        while container.len() < size {
            let block_offset = next_block as u64 * BLOCK_SIZE as u64;
            dat.seek(SeekFrom::Start(block_offset))?;
            dat.read_exact(&mut block_buf)?;
            // 8-byte header: [file id u16][chunk u16][next u24][index u8]
            let block_file = ((block_buf[0] as u16) << 8) | block_buf[1] as u16;
            let chunk = ((block_buf[2] as u16) << 8) | block_buf[3] as u16;
            next_block = ((block_buf[4] as usize) << 16)
                | ((block_buf[5] as usize) << 8)
                | block_buf[6] as usize;
            // block_buf[7] is this block's index within the file (informational)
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

    /// Serves a JS5 request: builds the chunked response bytes.
    ///
    /// Cache container layout (530, validated against the real cache):
    /// `[compression u8][compressed length u32][uncompressed length u32
    /// (only when compressed)][payload...]`. The JS5 response carries the
    /// compressed payload: `[index u8][file u16][compression u8][length
    /// u24][body]` + chunks.
    pub fn serve(&self, request: &Js5Request) -> Result<Vec<u8>, CacheError> {
        let container = self.read_container(request.index, request.file)?;
        if container.len() < 5 {
            return Err(CacheError::InvalidStructure {
                index: request.index,
                file: request.file,
            });
        }
        let compression = container[0];
        debug_assert!(
            compression == JS5_COMPRESSION_NONE
                || compression == JS5_COMPRESSION_BZIP2
                || compression == JS5_COMPRESSION_GZIP
        );
        let compressed_len =
            u32::from_be_bytes([container[1], container[2], container[3], container[4]]) as usize;
        let payload_start = if compression == JS5_COMPRESSION_NONE {
            5
        } else {
            9
        };
        let end = payload_start + compressed_len;
        if end > container.len() {
            return Err(CacheError::InvalidStructure {
                index: request.index,
                file: request.file,
            });
        }
        let body = &container[payload_start..end];
        Ok(encode_js5_response_chunked(
            request.index,
            request.file,
            compression,
            body,
        ))
    }
}

/// Shared cache handle for connection handlers.
pub type CacheHandle = Arc<Cache>;

/// Per-connection JS5 flow: handshake [15][rev] -> [0], then request loop.
///
/// `cache_dir` points at the directory holding `main_file_cache.dat2` +
/// `main_file_cache.idxN` (singleplayer layout: `<game>/data/cache`).
pub async fn handle_connection(mut stream: TcpStream, cache_dir: &Path) -> std::io::Result<()> {
    // Wait for the handshake: [15][revision u32]
    let mut header = [0u8; 5];
    stream.read_exact(&mut header).await?;
    if header[0] != 15 {
        // Unknown opcode on the JS5 port: respond 6 (outdated) and drop.
        stream.write_all(&[6]).await?;
        return Ok(());
    }
    let revision = u32::from_be_bytes([header[1], header[2], header[3], header[4]]);
    if revision != rs2009_protocol::CLIENT_REVISION {
        warn!(revision, "JS5 handshake from unexpected revision");
        stream.write_all(&[6]).await?;
        return Ok(());
    }
    stream.write_all(&[0]).await?;

    // Request loop: [priority u8][index u8][file u16]
    let cache = Cache::open_optional(cache_dir);
    loop {
        let mut req = [0u8; 4];
        match stream.read_exact(&mut req).await {
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(err) => return Err(err),
        }
        let request = decode_js5_request(&req)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;
        match &cache {
            Some(cache) => match cache.serve(&request) {
                Ok(bytes) => stream.write_all(&bytes).await?,
                Err(err) => {
                    warn!(error = %err, index = request.index, file = request.file, "cache miss");
                    // serve an empty "none compression" container as a safe stub
                    let stub = rs2009_protocol::js5::encode_js5_response_chunked(
                        request.index,
                        request.file,
                        JS5_COMPRESSION_NONE,
                        &[0, 0, 0, 0],
                    );
                    stream.write_all(&stub).await?;
                }
            },
            None => {
                let stub = rs2009_protocol::js5::encode_js5_response_chunked(
                    request.index,
                    request.file,
                    JS5_COMPRESSION_NONE,
                    &[0, 0, 0, 0],
                );
                stream.write_all(&stub).await?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Builds a tiny synthetic cache: index 5, file 3, container of 10 bytes
    /// (530-era format: 520-byte blocks with 8-byte header + 512 data).
    /// Real 530 container layout: `[compression u8=0][len u32][data]` for
    /// uncompressed files (no uncompressed-length field).
    fn build_synthetic_cache(dir: &Path) {
        let dat2 = dir.join("main_file_cache.dat2");
        let idx5 = dir.join("main_file_cache.idx5");

        // container: [compression u8=0 (none)][len u32=10][10 data bytes]
        let container: Vec<u8> = std::iter::once(0u8)
            .chain([0, 0, 0, 10])
            .chain(0..10u8)
            .collect();

        // Block stores the FULL container: [compression u8][len u32][data...].
        // header [file=3 u16][chunk=0 u16][next=0 u24][index=0 u8]
        let mut block = vec![0u8; BLOCK_SIZE];
        block[0] = 0;
        block[1] = 3; // file id u16 = 3
        block[2] = 0;
        block[3] = 0; // chunk u16 = 0
        block[4] = 0;
        block[5] = 0;
        block[6] = 0; // next block u24 = 0 (terminal)
        block[7] = 0; // block index u8
        block[BLOCK_HEADER..BLOCK_HEADER + container.len()].copy_from_slice(&container);

        let mut dat = fs::File::create(&dat2).unwrap();
        dat.write_all(&block).unwrap();
        drop(dat);

        // idx records: one per file id (6 bytes each), file 3's record at
        // offset 3*6; ids 0..2 are empty (size 0, block 0).
        let size = container.len() as u32;
        let mut records = Vec::new();
        for file_id in 0..4u32 {
            if file_id == 3 {
                records.extend_from_slice(&[(size >> 16) as u8, (size >> 8) as u8, size as u8]);
                records.extend_from_slice(&[0, 0, 0]); // first block = sector 0
            } else {
                records.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
            }
        }
        let mut idx = fs::File::create(&idx5).unwrap();
        idx.write_all(&records).unwrap();
    }

    #[test]
    fn reads_synthetic_container() {
        let dir = std::env::temp_dir().join(format!("rs2009cache-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        build_synthetic_cache(&dir);
        let cache = Cache::open(&dir).unwrap();
        let container = cache.read_container(5, 3).unwrap();
        // full container: [compression u8][len u32][data 0..10] = 15 bytes
        assert_eq!(container.len(), 15);
        assert_eq!(container[0], 0, "none compression");
        assert_eq!(&container[1..5], &[0, 0, 0, 10], "u32 compressed length");
        assert_eq!(&container[5..], &(0..10u8).collect::<Vec<u8>>()[..]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn serves_chunked_js5_response() {
        let dir = std::env::temp_dir().join(format!("rs2009cache2-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        build_synthetic_cache(&dir);
        let cache = Cache::open(&dir).unwrap();
        let request = Js5Request {
            priority: 1,
            index: 5,
            file: 3,
        };
        let bytes = cache.serve(&request).unwrap();
        // response: header(7) + chunk idx(1) + body(10 data bytes)
        assert_eq!(bytes.len(), 7 + 1 + 10);
        assert_eq!(bytes[0], 5);
        assert_eq!(&bytes[1..3], &[0, 3]);
        assert_eq!(bytes[3], 0, "compression");
        assert_eq!(&bytes[4..7], &[0, 0, 10], "u24 length");
        assert_eq!(bytes[7], 0, "chunk index");
        assert_eq!(&bytes[8..], &(0..10u8).collect::<Vec<u8>>()[..]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_cache_reports_clean_error() {
        let dir = std::env::temp_dir().join(format!("rs2009cache3-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let result = Cache::open(&dir);
        assert!(result.is_err());
        // open_optional must not panic and must be None
        assert!(Cache::open_optional(&dir).is_none());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_file_reports_invalid_structure() {
        let dir = std::env::temp_dir().join(format!("rs2009cache4-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        build_synthetic_cache(&dir);
        let cache = Cache::open(&dir).unwrap();
        let err = cache.read_container(5, 99).unwrap_err();
        assert!(matches!(
            err,
            CacheError::InvalidStructure { index: 5, file: 99 }
        ));
        fs::remove_dir_all(&dir).ok();
    }
}
