//! `rust/game/worldprops/default.*` — server world properties.
//!
//! Two formats are supported and dispatched by the first non-blank
//! character of the file:
//!
//! * **JSON** (first char `{`) — the real historical format of the upstream
//!   Singleplayer Edition: camelCase keys, *stringified* numbers
//!   (`"worldID": "1"`, `"default_xp_rate": "5"`), location triples as
//!   `"3222,3218,0"`, and the `GameSettings` / `ServerSettings` /
//!   `PluginToggles` flag groups. Unknown keys are ignored.
//! * **INI `.conf`** — the older `[section] key = value` format, kept for
//!   compatibility.

use crate::{
    de_f64_from_any, de_tile_from_any, de_u16_from_any, de_usize_from_any, ConfigError, TileCoord,
    MAX_XP_RATE_HCIM, MAX_XP_RATE_NORMAL,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// One of the three boolean flag groups in the real JSON file
/// (`GameSettings`, `ServerSettings`, `PluginToggles`). Values may be
/// booleans or stringified booleans; unknown entries are preserved.
/// (Manual `Deserialize` impl below — no derive, it accepts mixed value types.)
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FlagGroup {
    pub entries: HashMap<String, bool>,
}

impl FlagGroup {
    /// Accepts both `"key": true` and `"key": "true"` inside the group.
    fn deserialize_entry(value: &serde_json::Value) -> Option<bool> {
        match value {
            serde_json::Value::Bool(b) => Some(*b),
            serde_json::Value::String(s) => match s.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => Some(true),
                "false" | "0" | "no" | "off" => Some(false),
                _ => None,
            },
            serde_json::Value::Number(n) => Some(n.as_u64().unwrap_or(0) != 0),
            _ => None,
        }
    }
}

impl<'de> Deserialize<'de> for FlagGroup {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::Error;
        let raw = serde_json::Value::deserialize(deserializer)?;
        let obj = match raw {
            serde_json::Value::Object(map) => map,
            serde_json::Value::Null => return Ok(FlagGroup::default()),
            other => {
                return Err(D::Error::custom(format!(
                    "flag group must be an object, got {other}"
                )))
            }
        };
        let mut entries = HashMap::new();
        for (k, v) in obj {
            if let Some(b) = FlagGroup::deserialize_entry(&v) {
                entries.insert(k, b);
            }
        }
        Ok(FlagGroup { entries })
    }
}

/// World properties shared by both formats.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct WorldProps {
    /// NOTE: field-level `default` attributes are deliberately omitted — the
    /// container-level `#[serde(default)]` fills missing fields from the
    /// `Default` impl below, which carries the real upstream values.
    #[serde(alias = "logLevel")]
    pub log_level: String,
    #[serde(alias = "secretKey")]
    pub secret_key: String,
    #[serde(alias = "writeLogs")]
    pub write_logs: bool,
    /// Master server address in upstream; unused offline, kept for fidelity.
    pub msip: String,
    #[serde(alias = "preloadMap")]
    pub preload_map: bool,
    #[serde(alias = "useAuth")]
    pub use_auth: bool,
    /// Enable the standalone server's loopback RT4 listener.
    #[serde(alias = "useRsa")]
    pub use_rsa: bool,
    #[serde(alias = "persistAccounts")]
    pub persist_accounts: bool,
    #[serde(alias = "noauthDefaultAdmin")]
    pub noauth_default_admin: bool,
    /// Real file key: `"name"`.
    #[serde(alias = "name")]
    pub world_name: String,
    /// Real file key: `"nameGE"`.
    #[serde(alias = "nameGE")]
    pub name_ge: String,
    /// Real file writes this as a string: `"worldID": "1"`.
    #[serde(alias = "worldID", deserialize_with = "de_u16_from_any")]
    pub world_id: u16,
    pub members: bool,
    pub activity: String,
    /// Real file writes this as a string: `"newPlayerLocation": "2524,5002,0"`.
    #[serde(alias = "newPlayerLocation", deserialize_with = "de_tile_from_any")]
    pub new_player_location: TileCoord,
    /// Real file writes this as a string: `"homeLocation": "3222,3218,0"`.
    #[serde(alias = "homeLocation", deserialize_with = "de_tile_from_any")]
    pub home_location: TileCoord,
    #[serde(alias = "enableBots")]
    pub enable_bots: bool,
    #[serde(alias = "maxAdvBots", deserialize_with = "de_usize_from_any")]
    pub max_adv_bots: usize,
    #[serde(alias = "revenantPopulation", deserialize_with = "de_usize_from_any")]
    pub revenant_population: usize,
    #[serde(alias = "xpRates")]
    pub xp_rates_enabled: bool,
    /// Real file writes this as a string: `"default_xp_rate": "5"`.
    #[serde(alias = "defaultXpRate", deserialize_with = "de_f64_from_any")]
    pub default_xp_rate: f64,
    #[serde(alias = "ironman")]
    pub ironman_enabled: bool,
    #[serde(
        alias = "runecraftingFormulaRevision",
        deserialize_with = "de_u16_from_any"
    )]
    pub runecrafting_formula_revision: u16,
    /// `GameSettings` group from the real JSON file.
    #[serde(alias = "GameSettings")]
    pub game_settings: FlagGroup,
    /// `ServerSettings` group from the real JSON file.
    #[serde(alias = "ServerSettings")]
    pub server_settings: FlagGroup,
    /// `PluginToggles` group from the real JSON file.
    #[serde(alias = "PluginToggles")]
    pub plugin_toggles: FlagGroup,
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
            write_logs: true,
            msip: "127.0.0.1".to_string(),
            preload_map: false,
            use_auth: false,
            use_rsa: false,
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
            game_settings: FlagGroup::default(),
            server_settings: FlagGroup::default(),
            plugin_toggles: FlagGroup::default(),
            data_path: PathBuf::from("data"),
            cache_path: PathBuf::from("data/cache"),
            save_path: PathBuf::from("data/players"),
            grand_exchange_data_path: PathBuf::from("data/eco"),
            logs_path: PathBuf::from("data/logs"),
        }
    }
}

impl WorldProps {
    /// Loads a worldprops file, dispatching JSON vs INI by first non-blank char.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let raw = fs::read_to_string(path.as_ref())?;
        let trimmed = raw.trim_start();
        if trimmed.starts_with('{') {
            Self::from_json_str(&raw)
        } else if trimmed.starts_with('[') {
            Self::from_conf_str(&raw)
        } else {
            Err(ConfigError::UnsupportedFormat(path.as_ref().to_path_buf()))
        }
    }

    /// Parses the real historical `default.json` format.
    pub fn from_json_str(input: &str) -> Result<Self, ConfigError> {
        let mut props: Self = serde_json::from_str(input)?;
        // JSON paths use the upstream `@data/...` prefix (game-dir relative);
        // expand it exactly like the .conf branch does.
        let data_root = props.data_path.to_string_lossy().into_owned();
        props.cache_path = expand_data_path(&props.cache_path.to_string_lossy(), &data_root);
        props.save_path = expand_data_path(&props.save_path.to_string_lossy(), &data_root);
        props.grand_exchange_data_path = expand_data_path(
            &props.grand_exchange_data_path.to_string_lossy(),
            &data_root,
        );
        props.logs_path = expand_data_path(&props.logs_path.to_string_lossy(), &data_root);
        props.validate_xp_rate(props.default_xp_rate, false)?;
        Ok(props)
    }

    /// Parses the older INI-like `worldprops/default.conf` format.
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
        if let Some(v) = map.get("server.write_logs") {
            props.write_logs = parse_bool(v, props.write_logs);
        }
        if let Some(v) = map.get("server.msip") {
            props.msip = v.clone();
        }
        if let Some(v) = map.get("server.preload_map") {
            props.preload_map = parse_bool(v, props.preload_map);
        }
        if let Some(v) = map.get("server.use_rsa") {
            props.use_rsa = parse_bool(v, props.use_rsa);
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
        if let Some(v) = map.get("database.database_name") {
            // Kept for fidelity with the old MariaDB layout; the Rust server
            // uses an embedded SQLite database and ignores these.
            tracing_log_db(v);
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
            map.get("paths.cache_path")
                .map(String::as_str)
                .unwrap_or("@data/cache"),
            &data_root,
        );
        props.save_path = expand_data_path(
            map.get("paths.save_path")
                .map(String::as_str)
                .unwrap_or("@data/players"),
            &data_root,
        );
        props.grand_exchange_data_path = expand_data_path(
            map.get("paths.grand_exchange_data_path")
                .map(String::as_str)
                .unwrap_or("@data/eco"),
            &data_root,
        );
        props.logs_path = expand_data_path(
            map.get("paths.logs_path")
                .map(String::as_str)
                .unwrap_or("@data/logs"),
            &data_root,
        );

        props.validate_xp_rate(props.default_xp_rate, false)?;
        Ok(props)
    }

    /// Validates XP rate rules from 2009Scape Singleplayer README:
    /// maximum supported XP rate is 5.0 for normal players and 10.0 for
    /// Hardcore Ironman.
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

fn tracing_log_db(_name: &str) {
    // intentionally empty: database section is informational in this rewrite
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
    use serde_json::json;

    const REAL_JSON_SAMPLE: &str = r#"{
  "logLevel": "silent",
  "secretKey": "2009scape_development",
  "writeLogs": true,
  "msip": "127.0.0.1",
  "preloadMap": false,
  "useAuth": false,
  "persistAccounts": false,
  "noauthDefaultAdmin": true,
  "worldID": "1",
  "name": "2009Scape",
  "nameGE": "Grand Exchange",
  "activity": "2009Scape Classic.",
  "members": true,
  "enableBots": true,
  "maxAdvBots": "100",
  "revenantPopulation": "30",
  "homeLocation": "3222,3218,0",
  "newPlayerLocation": "2524,5002,0",
  "xpRates": true,
  "default_xp_rate": "5",
  "ironman": true,
  "runecrafting_formula_revision": "581",
  "GameSettings": {
    "customized_commands": true,
    "display_world_list": true,
    "disable_interphase": false
  },
  "ServerSettings": {
    "wellness": "true",
    "console_commands": "on"
  },
  "PluginToggles": {
    "GrandExchange": true,
    "AchievementDiary": false
  },
  "data_path": "data",
  "cache_path": "@data/cache",
  "save_path": "@data/players",
  "grand_exchange_data_path": "@data/eco",
  "logs_path": "@data/logs"
}"#;

    #[test]
    fn parses_real_json_sample_with_stringified_numbers() {
        let props = WorldProps::from_json_str(REAL_JSON_SAMPLE).expect("valid worldprops json");
        assert_eq!(props.world_id, 1);
        assert_eq!(props.max_adv_bots, 100);
        assert_eq!(props.revenant_population, 30);
        assert_eq!(props.default_xp_rate, 5.0);
        assert_eq!(props.runecrafting_formula_revision, 581);
        assert_eq!(
            props.home_location,
            TileCoord {
                x: 3222,
                y: 3218,
                plane: 0
            }
        );
        assert_eq!(
            props.new_player_location,
            TileCoord {
                x: 2524,
                y: 5002,
                plane: 0
            }
        );
        assert!(props.validate_xp_rate(5.0, false).is_ok());
        assert!(props.validate_xp_rate(10.0, true).is_ok());
        assert!(props.validate_xp_rate(10.0, false).is_err());
    }

    #[test]
    fn parses_flag_groups_with_mixed_value_types() {
        let props = WorldProps::from_json_str(REAL_JSON_SAMPLE).unwrap();
        assert!(props
            .game_settings
            .entries
            .get("customized_commands")
            .copied()
            .unwrap());
        assert!(!props
            .game_settings
            .entries
            .get("disable_interphase")
            .copied()
            .unwrap());
        // stringified booleans inside ServerSettings
        assert!(props
            .server_settings
            .entries
            .get("wellness")
            .copied()
            .unwrap());
        assert!(props
            .server_settings
            .entries
            .get("console_commands")
            .copied()
            .unwrap());
        assert!(props
            .plugin_toggles
            .entries
            .get("GrandExchange")
            .copied()
            .unwrap());
        assert!(!props
            .plugin_toggles
            .entries
            .get("AchievementDiary")
            .copied()
            .unwrap());
    }

    #[test]
    fn accepts_native_numbers_too() {
        let v = json!({
            "worldID": 3,
            "default_xp_rate": 4.5,
            "maxAdvBots": 25
        });
        let text = serde_json::to_string(&v).unwrap();
        let props = WorldProps::from_json_str(&text).unwrap();
        assert_eq!(props.world_id, 3);
        assert_eq!(props.default_xp_rate, 4.5);
        assert_eq!(props.max_adv_bots, 25);
    }

    #[test]
    fn unknown_keys_are_ignored() {
        let v = json!({"worldID": "1", "futureKeyOnlyUpstreamKnows": {"a": 1}});
        let text = serde_json::to_string(&v).unwrap();
        let props = WorldProps::from_json_str(&text).unwrap();
        assert_eq!(props.world_id, 1);
    }

    #[test]
    fn rejects_out_of_range_xp_rate() {
        let v = json!({"worldID": "1", "default_xp_rate": "20"});
        let text = serde_json::to_string(&v).unwrap();
        assert!(WorldProps::from_json_str(&text).is_err());
    }

    #[test]
    fn parses_default_conf_and_expands_paths() {
        let sample = r#"
[server]
log_level = "silent"
secret_key = "2009scape_development"
use_auth = false #NOTE: THIS MUST BE SET TO TRUE IN PRODUCTION!

[database]
database_name = "global"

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
        assert_eq!(
            props.grand_exchange_data_path,
            PathBuf::from("game/data/eco")
        );
    }

    #[test]
    fn json_worldprops_expand_at_data_paths() {
        // The upstream default.json uses "@data/cache" etc.; the JSON branch
        // must expand them exactly like the .conf branch (launcher regression).
        let v = json!({
            "worldID": "1",
            "data_path": "data",
            "cache_path": "@data/cache",
            "save_path": "@data/players",
            "grand_exchange_data_path": "@data/eco",
            "logs_path": "@data/logs"
        });
        let text = serde_json::to_string(&v).unwrap();
        let props = WorldProps::from_json_str(&text).expect("valid config");
        assert_eq!(props.cache_path, PathBuf::from("data/cache"));
        assert_eq!(props.save_path, PathBuf::from("data/players"));
        assert_eq!(props.grand_exchange_data_path, PathBuf::from("data/eco"));
        assert_eq!(props.logs_path, PathBuf::from("data/logs"));
    }

    #[test]
    fn parses_shipped_game_files() {
        // The real files shipped under rust/game/ must keep parsing.
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let game_dir = Path::new(manifest_dir).join("../../game");
        let props = WorldProps::load(game_dir.join("worldprops/default.json"))
            .expect("shipped default.json must parse");
        assert_eq!(props.world_id, 1);
        assert_eq!(
            props.home_location,
            TileCoord {
                x: 3222,
                y: 3218,
                plane: 0
            }
        );
        let props_conf = WorldProps::load(game_dir.join("worldprops/default.conf"))
            .expect("shipped default.conf must parse");
        assert_eq!(props_conf.world_id, 1);
    }
}
