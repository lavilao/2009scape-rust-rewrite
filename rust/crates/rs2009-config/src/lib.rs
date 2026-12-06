//! Shared configuration types for the 2009Scape Rust rewrite.
//!
//! Two real config formats are supported, mirroring the original
//! 2009Scape Singleplayer Edition:
//!
//! 1. [`client_config::ClientConfig`] — `rust/game/config.json`, read by the
//!    launcher and the client: ports for the game (43594), world list (5555)
//!    and JS5 file server (43593), plus customization and debug flags.
//! 2. [`world_props::WorldProps`] — `rust/game/worldprops/default.json`
//!    (the historical JSON format with stringified numbers) and the older
//!    INI-style `default.conf`. Dispatched by the first character of the
//!    file: `{` means JSON, otherwise INI.

pub mod client_config;
pub mod world_props;

pub use client_config::ClientConfig;
pub use world_props::WorldProps;

use serde::{Deserialize, Deserializer, Serialize};
use std::path::PathBuf;
use thiserror::Error;

/// Maximum XP rate the singleplayer edition supports for normal accounts.
pub const MAX_XP_RATE_NORMAL: f64 = 5.0;
/// Maximum XP rate for Hardcore Ironman accounts (per upstream README).
pub const MAX_XP_RATE_HCIM: f64 = 10.0;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error reading configuration: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid JSON in configuration: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Invalid coordinate triple '{0}': expected 'x,y,plane'")]
    InvalidCoord(String),
    #[error("XP rate {rate} exceeds 2009Scape maximum ({max}) for {mode}")]
    InvalidXpRate {
        rate: f64,
        max: f64,
        mode: &'static str,
    },
    #[error("Port configuration invalid: {0}")]
    InvalidPort(String),
    #[error("Unsupported config format for {0}: expected JSON object or INI .conf")]
    UnsupportedFormat(PathBuf),
}

/// An absolute tile position: `x,y,plane`, written e.g. `"3222,3218,0"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TileCoord {
    pub x: u16,
    pub y: u16,
    pub plane: u8,
}

impl TileCoord {
    pub fn parse(raw: &str) -> Result<Self, ConfigError> {
        let parts: Vec<&str> = raw.trim().split(',').collect();
        if parts.len() != 3 {
            return Err(ConfigError::InvalidCoord(raw.to_string()));
        }
        let x = parts[0]
            .trim()
            .parse::<u16>()
            .map_err(|_| ConfigError::InvalidCoord(raw.to_string()))?;
        let y = parts[1]
            .trim()
            .parse::<u16>()
            .map_err(|_| ConfigError::InvalidCoord(raw.to_string()))?;
        let plane = parts[2]
            .trim()
            .parse::<u8>()
            .map_err(|_| ConfigError::InvalidCoord(raw.to_string()))?;
        Ok(Self { x, y, plane })
    }

    pub fn to_string_parts(&self) -> String {
        format!("{},{},{}", self.x, self.y, self.plane)
    }
}

/// Deserializes a JSON value that upstream writes either as a bare number or
/// as a stringified number (`"worldID": "1"` in the real worldprops JSON).
///
/// Used with `#[serde(deserialize_with = ...)]` on typed fields; when the key
/// is absent, field-level `#[serde(default = ...)]` provides the value.
#[derive(Deserialize)]
#[serde(untagged)]
enum NumOrStr {
    Num(i64),
    Str(String),
}

macro_rules! de_number_from_any {
    ($fn_name:ident, $target:ty) => {
        pub fn $fn_name<'de, D>(deserializer: D) -> Result<$target, D::Error>
        where
            D: Deserializer<'de>,
        {
            let value = match NumOrStr::deserialize(deserializer)? {
                NumOrStr::Num(n) => Ok(n),
                NumOrStr::Str(s) => s.trim().parse::<i64>().map_err(serde::de::Error::custom),
            }?;
            <$target>::try_from(value).map_err(serde::de::Error::custom)
        }
    };
}

de_number_from_any!(de_u16_from_any, u16);
de_number_from_any!(de_u8_from_any, u8);
de_number_from_any!(de_usize_from_any, usize);

/// Like the number helpers but for floating point values
/// (`"default_xp_rate": "5"` in the real file).
pub fn de_f64_from_any<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum FloatOrStr {
        F(f64),
        Str(String),
    }
    match FloatOrStr::deserialize(deserializer)? {
        FloatOrStr::F(f) => Ok(f),
        FloatOrStr::Str(s) => s.trim().parse::<f64>().map_err(serde::de::Error::custom),
    }
}

/// Accepts a [`TileCoord`] written as the upstream string `"x,y,plane"`
/// (e.g. `"3222,3218,0"` in the real worldprops JSON) or as a JSON object.
pub fn de_tile_from_any<'de, D>(deserializer: D) -> Result<TileCoord, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum TileOrStr {
        Tile(TileCoord),
        Str(String),
    }
    match TileOrStr::deserialize(deserializer)? {
        TileOrStr::Tile(t) => Ok(t),
        TileOrStr::Str(s) => TileCoord::parse(&s).map_err(serde::de::Error::custom),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_coordinate_triples() {
        let c = TileCoord::parse("3222,3218,0").unwrap();
        assert_eq!(
            c,
            TileCoord {
                x: 3222,
                y: 3218,
                plane: 0
            }
        );
        assert_eq!(c.to_string_parts(), "3222,3218,0");
        assert!(TileCoord::parse("3222,3218").is_err());
        assert!(TileCoord::parse("a,b,c").is_err());
    }
}
