//! `rust/game/config.json` — the client/launcher configuration of the
//! original 2009Scape Singleplayer Edition.
//!
//! Real historical shape (ports follow the upstream singleplayer defaults):
//! game port **43594**, world-list port **5555**, JS5 file server **43593**.
//! The file also carries a `customization` section (RGBA colors and a string
//! transparency setting used by the launcher UI) and `debug` flags.
//!
//! Unknown fields are ignored on read so older/newer files still load.

use crate::ConfigError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// RGBA color, 0-255 per channel, as used by the customization section.
pub type Rgba = [u8; 4];

/// How transparent launcher panels are drawn (string setting in the real file).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Transparency {
    #[serde(rename = "opaque")]
    Opaque,
    #[serde(rename = "translucent")]
    Translucent,
    #[serde(rename = "transparent")]
    Transparent,
}

impl Default for Transparency {
    fn default() -> Self {
        Self::Opaque
    }
}

/// Customization colors for the launcher/client UI. All fields default when
/// missing so partial files parse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Customization {
    /// Launcher background color.
    pub background_color: Rgba,
    /// Foreground/font color.
    pub font_color: Rgba,
    /// Accent color for buttons and highlights.
    pub accent_color: Rgba,
    /// Panel transparency as written in the real config (a string).
    pub transparency: Transparency,
}

impl Default for Customization {
    fn default() -> Self {
        Self {
            background_color: [43, 43, 43, 255],
            font_color: [255, 255, 255, 255],
            accent_color: [200, 130, 30, 255],
            transparency: Transparency::Opaque,
        }
    }
}

/// Debug flags. Each defaults to `false` when absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DebugFlags {
    /// Print raw packet traffic between client and server.
    pub log_packets: bool,
    /// Skip the loading-stage progress window.
    pub skip_loadstage: bool,
}

impl Default for DebugFlags {
    fn default() -> Self {
        Self {
            log_packets: false,
            skip_loadstage: false,
        }
    }
}

/// `rust/game/config.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientConfig {
    /// Address the management/connectivity check targets (upstream: "localhost").
    pub ip_management: String,
    /// Address the client connects to (upstream: "localhost" for offline play).
    pub ip_address: String,
    /// World number shown in the login screen.
    pub world: u16,
    /// Game server port (upstream singleplayer: 43594).
    pub server_port: u16,
    /// World-list server port (upstream singleplayer: 5555).
    pub wl_port: u16,
    /// JS5 file server port (upstream singleplayer: 43593).
    pub js5_port: u16,
    /// Launcher UI customization colors.
    pub customization: Customization,
    /// Debug switches.
    pub debug: DebugFlags,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            ip_management: "localhost".to_string(),
            ip_address: "localhost".to_string(),
            world: 1,
            server_port: 43594,
            wl_port: 5555,
            js5_port: 43593,
            customization: Customization::default(),
            debug: DebugFlags::default(),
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

    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), ConfigError> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }

    /// Validation mirrors the launcher's expectations: all three ports must be
    /// distinct non-zero values.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.server_port == 0 || self.wl_port == 0 || self.js5_port == 0 {
            return Err(ConfigError::InvalidPort(
                "Ports must be non-zero TCP port numbers".into(),
            ));
        }
        let mut seen = [self.server_port, self.wl_port, self.js5_port];
        seen.sort_unstable();
        if seen[0] == seen[1] || seen[1] == seen[2] {
            return Err(ConfigError::InvalidPort(format!(
                "server_port ({}), wl_port ({}) and js5_port ({}) must be distinct",
                self.server_port, self.wl_port, self.js5_port
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TileCoord;

    const REAL_SAMPLE: &str = r#"{
  "ip_management": "localhost",
  "ip_address": "localhost",
  "world": 1,
  "server_port": 43594,
  "wl_port": 5555,
  "js5_port": 43593,
  "customization": {
    "background_color": [43, 43, 43, 255],
    "font_color": [255, 255, 255, 255],
    "accent_color": [200, 130, 30, 255],
    "transparency": "opaque"
  },
  "debug": {
    "log_packets": false,
    "skip_loadstage": false
  }
}"#;

    #[test]
    fn parses_real_sample() {
        let cfg: ClientConfig = serde_json::from_str(REAL_SAMPLE).unwrap();
        cfg.validate().unwrap();
        assert_eq!(cfg.server_port, 43594);
        assert_eq!(cfg.wl_port, 5555);
        assert_eq!(cfg.js5_port, 43593);
        assert_eq!(cfg.customization.transparency, Transparency::Opaque);
    }

    #[test]
    fn tolerates_missing_sections() {
        // Old minimal files (ports only) still parse with defaults.
        let cfg: ClientConfig =
            serde_json::from_str(r#"{"ip_address":"localhost","server_port":43594}"#).unwrap();
        assert_eq!(cfg.wl_port, 5555);
        assert_eq!(cfg.customization, Customization::default());
    }

    #[test]
    fn rejects_colliding_ports() {
        let mut cfg = ClientConfig::default();
        cfg.js5_port = cfg.wl_port;
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn round_trips_through_json() {
        let cfg = ClientConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        let back: ClientConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg, back);
    }

    #[test]
    fn tile_coord_export_import() {
        let t = TileCoord {
            x: 2524,
            y: 5002,
            plane: 0,
        };
        assert_eq!(t.to_string_parts(), "2524,5002,0");
    }
}
