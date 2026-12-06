use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const MAX_XP_RATE_NORMAL: f64 = 5.0;
pub const MAX_XP_RATE_HCIM: f64 = 10.0;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error reading configuration: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid JSON in config.json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Invalid coordinate triple '{0}': expected 'x,y,plane'")]
    InvalidCoord(String),
    #[error("XP rate {rate} exceeds 2009Scape maximum ({max}) for {mode}")]
    InvalidXpRate { rate: f64, max: f64, mode: &'static str },
    #[error("Port configuration invalid: {0}")]
    InvalidPort(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    pub ip_management: String,
    pub ip_address: String,
    pub world: u16,
    pub server_port: u16,
    pub wl_port: u16,
    pub js5_port: u16,
    pub ui_scale: f32,
    pub fps: u16,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            ip_management: "localhost".to_string(),
            ip_address: "localhost".to_string(),
            world: 1,
            server_port: 43594,
            wl_port: 43595,
            js5_port: 43595,
            ui_scale: 1.0,
            fps: 60,
        }
    }
}

impl ClientConfig {
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let raw = fs::read_to_string(path)?;
        let cfg: Self = serde_json::from_str(&raw)?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.server_port == 0 || self.wl_port == 0 || self.js5_port == 0 {
            return Err(ConfigError::InvalidPort(
                "Ports must be non-zero TCP port numbers".into(),
            ));
        }
        if self.server_port == self.wl_port {
            return Err(ConfigError::InvalidPort(format!(
                "server_port ({}) must not collide with wl_port ({})",
                self.server_port, self.wl_port
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldProps {
    pub log_level: String,
    pub secret_key: String,
    pub preload_map: bool,
    pub use_auth: bool,
    pub persist_accounts: bool,
    pub noauth_default_admin: bool,
    pub world_name: String,
    pub name_ge: String,
    pub world_id: u16,
    pub members: bool,
    pub activity: String,
    pub new_player_location: TileCoord,
    pub home_location: TileCoord,
    pub enable_bots: bool,
    pub max_adv_bots: usize,
    pub revenant_population: usize,
    pub xp_rates_enabled: bool,
    pub default_xp_rate: f64,
    pub ironman_enabled: bool,
    pub runecrafting_formula_revision: u16,
    pub data_path: PathBuf,
    pub cache_path: PathBuf,
    pub save_path: PathBuf,
    pub grand_exchange_data_path: PathBuf,
    pub logs_path: PathBuf,
}

impl Default for WorldProps {
    fn default() -> Self {
        Self {
            log_level: "silent".to_string(),
            secret_key: "2009scape_development".to_string(),
            preload_map: false,
            use_auth: false,
            persist_accounts: false,
            noauth_default_admin: true,
            world_name: "2009Scape".to_string(),
            name_ge: "Grand Exchange".to_string(),
            world_id: 1,
            members: true,
            activity: "2009Scape Classic.".to_string(),
            new_player_location: TileCoord {
                x: 2524,
                y: 5002,
                plane: 0,
            },
            home_location: TileCoord {
                x: 3222,
                y: 3218,
                plane: 0,
            },
            enable_bots: true,
            max_adv_bots: 100,
            revenant_population: 30,
            xp_rates_enabled: true,
            default_xp_rate: 5.0,
            ironman_enabled: true,
            runecrafting_formula_revision: 581,
            data_path: PathBuf::from("data"),
            cache_path: PathBuf::from("data/cache"),
            save_path: PathBuf::from("data/players"),
            grand_exchange_data_path: PathBuf::from("data/eco"),
            logs_path: PathBuf::from("data/logs"),
        }
    }
}

impl WorldProps {
    /// Parses the INI-like `worldprops/default.conf` format used by 2009Scape Singleplayer.
    pub fn from_conf_str(input: &str) -> Result<Self, ConfigError> {
        let mut section = String::new();
        let mut map: HashMap<String, String> = HashMap::new();

        for raw_line in input.lines() {
            let line = strip_inline_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].trim().to_string();
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let key = format!("{}.{}", section, k.trim());
                let val = unquote(v.trim());
                map.insert(key, val);
            }
        }

        let mut props = Self::default();
        if let Some(v) = map.get("server.log_level") {
            props.log_level = v.clone();
        }
        if let Some(v) = map.get("server.secret_key") {
            props.secret_key = v.clone();
        }
        if let Some(v) = map.get("server.preload_map") {
            props.preload_map = parse_bool(v, props.preload_map);
        }
        if let Some(v) = map.get("server.use_auth") {
            props.use_auth = parse_bool(v, props.use_auth);
        }
        if let Some(v) = map.get("server.persist_accounts") {
            props.persist_accounts = parse_bool(v, props.persist_accounts);
        }
        if let Some(v) = map.get("server.noauth_default_admin") {
            props.noauth_default_admin = parse_bool(v, props.noauth_default_admin);
        }
        if let Some(v) = map.get("world.name") {
            props.world_name = v.clone();
        }
        if let Some(v) = map.get("world.name_ge") {
            props.name_ge = v.clone();
        }
        if let Some(v) = map.get("world.world_id") {
            if let Ok(id) = v.parse::<u16>() {
                props.world_id = id;
            }
        }
        if let Some(v) = map.get("world.members") {
            props.members = parse_bool(v, props.members);
        }
        if let Some(v) = map.get("world.activity") {
            props.activity = v.clone();
        }
        if let Some(v) = map.get("world.new_player_location") {
            props.new_player_location = TileCoord::parse(v)?;
        }
        if let Some(v) = map.get("world.home_location") {
            props.home_location = TileCoord::parse(v)?;
        }
        if let Some(v) = map.get("world.enable_bots") {
            props.enable_bots = parse_bool(v, props.enable_bots);
        }
        if let Some(v) = map.get("world.max_adv_bots") {
            if let Ok(n) = v.parse::<usize>() {
                props.max_adv_bots = n;
            }
        }
        if let Some(v) = map.get("world.revenant_population") {
            if let Ok(n) = v.parse::<usize>() {
                props.revenant_population = n;
            }
        }
        if let Some(v) = map.get("world.xp_rates") {
            props.xp_rates_enabled = parse_bool(v, props.xp_rates_enabled);
        }
        if let Some(v) = map.get("world.default_xp_rate") {
            if let Ok(rate) = v.parse::<f64>() {
                props.default_xp_rate = rate;
            }
        }
        if let Some(v) = map.get("world.ironman") {
            props.ironman_enabled = parse_bool(v, props.ironman_enabled);
        }
        if let Some(v) = map.get("world.runecrafting_formula_revision") {
            if let Ok(rev) = v.parse::<u16>() {
                props.runecrafting_formula_revision = rev;
            }
        }

        let data_root = map
            .get("paths.data_path")
            .cloned()
            .unwrap_or_else(|| "data".to_string());
        props.data_path = PathBuf::from(&data_root);
        props.cache_path = expand_data_path(
            map.get("paths.cache_path").map(String::as_str).unwrap_or("@data/cache"),
            &data_root,
        );
        props.save_path = expand_data_path(
            map.get("paths.save_path").map(String::as_str).unwrap_or("@data/players"),
            &data_root,
        );
        props.grand_exchange_data_path = expand_data_path(
            map.get("paths.grand_exchange_data_path")
                .map(String::as_str)
                .unwrap_or("@data/eco"),
            &data_root,
        );
        props.logs_path = expand_data_path(
            map.get("paths.logs_path").map(String::as_str).unwrap_or("@data/logs"),
            &data_root,
        );

        props.validate_xp_rate(props.default_xp_rate, false)?;
        Ok(props)
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let raw = fs::read_to_string(path)?;
        Self::from_conf_str(&raw)
    }

    /// Validates XP rate rules from 2009Scape Singleplayer README:
    /// maximum supported XP rate is 5.0 for normal players and 10.0 for Hardcore Ironman.
    pub fn validate_xp_rate(&self, rate: f64, is_hcim: bool) -> Result<(), ConfigError> {
        let max = if is_hcim {
            MAX_XP_RATE_HCIM
        } else {
            MAX_XP_RATE_NORMAL
        };
        if rate <= 0.0 || rate > max {
            return Err(ConfigError::InvalidXpRate {
                rate,
                max,
                mode: if is_hcim {
                    "Hardcore Ironman"
                } else {
                    "Standard"
                },
            });
        }
        Ok(())
    }
}

fn expand_data_path(raw: &str, data_root: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("@data/") {
        PathBuf::from(data_root).join(rest)
    } else if raw == "@data" {
        PathBuf::from(data_root)
    } else {
        PathBuf::from(raw)
    }
}

fn strip_inline_comment(line: &str) -> &str {
    let mut in_quotes = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_bool(raw: &str, fallback: bool) -> bool {
    match raw.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => true,
        "false" | "0" | "no" => false,
        _ => fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_conf_and_expands_paths() {
        let sample = r#"
[server]
log_level = "silent"
secret_key = "2009scape_development"
use_auth = false #NOTE: THIS MUST BE SET TO TRUE IN PRODUCTION!

[world]
name = "2009Scape"
new_player_location = "2524,5002,0"
home_location = "3222,3218,0"
default_xp_rate = 5.0

[paths]
data_path = "game/data"
grand_exchange_data_path = "@data/eco"
"#;
        let props = WorldProps::from_conf_str(sample).expect("valid config");
        assert_eq!(props.new_player_location.x, 2524);
        assert_eq!(props.home_location.y, 3218);
        assert_eq!(props.grand_exchange_data_path, PathBuf::from("game/data/eco"));
        assert!(props.validate_xp_rate(10.0, true).is_ok());
        assert!(props.validate_xp_rate(10.0, false).is_err());
    }
}
