//! 2009Scape singleplayer launcher (Rust rewrite of `run-windows.cmd` /
//! `run-linux.sh`).
//!
//! Launch sequence mirrored from the original launcher:
//! 1. preflight: config validation, port availability, Java 8 check
//! 2. first-run init: data directories + embedded SQLite database
//!    (replaces the original mysqld --skip-grant-tables bootstrap)
//! 3. cache sync: `data/cache` → `~/.runite_rs/runescape`
//!    (replaces the robocopy step); `fetch-cache` downloads the real 530
//!    cache from the upstream singleplayer distribution
//! 4. start the Rust game server (worldprops/default.json)
//! 5. launch `client.jar` via Java 8 when present, otherwise run the native
//!    Rust client

use clap::{Parser, Subcommand};
use rs2009_config::{ClientConfig, WorldProps};
use rs2009_db::Db;
use rs2009_server::run_singleplayer_server;
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use thiserror::Error;
use tokio::process::Command;
use tokio::sync::watch;
use tracing::{info, warn};

/// Where the upstream singleplayer distribution hosts the real 530 cache.
const CACHE_BASE: &str =
    "https://raw.githubusercontent.com/2009scape/Singleplayer-Edition-Linux/master/data/cache";
/// The cache files: dat2 + idx0..=28 + idx255.
fn cache_files() -> Vec<String> {
    let mut files = vec!["main_file_cache.dat2".to_string()];
    for i in 0..=28 {
        files.push(format!("main_file_cache.idx{i}"));
    }
    files.push("main_file_cache.idx255".to_string());
    files
}

#[derive(Debug, Error)]
enum LauncherError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Config error: {0}")]
    Config(#[from] rs2009_config::ConfigError),
    #[error("Server error: {0}")]
    Server(#[from] rs2009_server::ServerError),
    #[error("Database error: {0}")]
    Db(#[from] rs2009_db::DbError),
    #[error("Port {0} is already in use; cannot start singleplayer server")]
    PortInUse(u16),
    #[error("Installation path contains spaces ('{0}'); move 2009Scape to a space-free path or pass --allow-spaces-in-path")]
    SpaceInPath(String),
    #[error("Java 8 not found via '{0}'; install a Java 8 JRE or pass --java-cmd")]
    Java8Missing(String),
    #[error("no such account '{0}'; log in once in-game first, then run grant-admin")]
    NoSuchAccount(String),
    #[error("environment variable HOME/USERPROFILE not set; cannot locate cache dir")]
    NoHomeDir,
    #[error("curl not found; install curl to download the cache")]
    CurlMissing,
    #[error("download failed for {file}: {detail}")]
    DownloadFailed { file: String, detail: String },
    #[error("downloaded cache failed validation: {0}")]
    CacheValidation(String),
}

#[derive(Parser)]
#[command(
    name = "rs2009-launcher",
    version,
    about = "Rust rewrite of the 2009Scape Singleplayer launcher (run-windows.cmd / run-linux.sh)"
)]
struct Cli {
    /// Game data directory containing config.json and worldprops/.
    #[arg(long, default_value = "game")]
    game_dir: PathBuf,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Preflight checks + launch the Rust server and (if present) client.jar.
    Run {
        /// Start only the local game server, without opening a client window.
        #[arg(long)]
        server_only: bool,
        /// Skip the Java 8 precheck (headless / server-only usage).
        #[arg(long)]
        skip_java_check: bool,
        #[arg(long)]
        allow_spaces_in_path: bool,
        /// Java command used to launch client.jar (must be Java 8).
        #[arg(long, default_value = "java")]
        java_cmd: String,
    },
    /// Initializes data directories and the embedded SQLite database.
    InitDb,
    /// Resets accounts, saves and the Grand Exchange book.
    ResetDb {
        #[arg(long, help = "Skip the confirmation prompt")]
        yes: bool,
    },
    /// Grants Administrator rights (rights = 2) to an account that has logged in.
    GrantAdmin { username: String },
    /// Validates config.json and worldprops (JSON or .conf).
    ValidateConfig,
    /// Copies data/cache into ~/.runite_rs/runescape (robocopy step equivalent).
    SyncCache,
    /// Downloads the real 530 cache (~90 MB) from the upstream singleplayer
    /// distribution into the game data directory.
    FetchCache {
        /// Re-download even when files already exist.
        #[arg(long)]
        force: bool,
    },
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let cli = Cli::parse();
    if let Err(err) = dispatch(cli).await {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

async fn dispatch(cli: Cli) -> Result<(), LauncherError> {
    match cli.command {
        Commands::ValidateConfig => {
            let (cfg, props) = load_configs(&cli.game_dir)?;
            cfg.validate()?;
            props.validate_xp_rate(props.default_xp_rate, false)?;
            println!(
                "Configuration valid: world='{}' id={} game={} wl={} js5={} xp_rate={:.1}x use_auth={}",
                props.world_name,
                props.world_id,
                cfg.server_port,
                cfg.wl_port,
                cfg.js5_port,
                props.default_xp_rate,
                props.use_auth
            );
            Ok(())
        }
        Commands::InitDb => {
            let (_, props) = load_configs(&cli.game_dir)?;
            let db = open_db(&cli.game_dir, &props)?;
            init_store(&cli.game_dir, &props, &db)?;
            println!(
                "Initialized singleplayer data store (SQLite: {}).",
                db.path().display()
            );
            Ok(())
        }
        Commands::ResetDb { yes } => {
            if !yes {
                eprintln!("Refusing to reset without --yes (this deletes accounts and saves).");
                return Ok(());
            }
            let (_, props) = load_configs(&cli.game_dir)?;
            let db_path = db_path(&cli.game_dir, &props);
            if db_path.exists() {
                fs::remove_file(&db_path)?;
            }
            // stale WAL/SHM sidecars
            for suffix in ["-wal", "-shm"] {
                let side = PathBuf::from(format!("{}{}", db_path.display(), suffix));
                if side.exists() {
                    fs::remove_file(side)?;
                }
            }
            let db = open_db(&cli.game_dir, &props)?;
            init_store(&cli.game_dir, &props, &db)?;
            println!("Reset singleplayer database and player saves.");
            Ok(())
        }
        Commands::GrantAdmin { username } => {
            let (_, props) = load_configs(&cli.game_dir)?;
            let db = open_db(&cli.game_dir, &props)?;
            grant_admin(&db, &username)?;
            println!(
                "Granted Administrator rights (rights=2) to '{}'.",
                username.trim()
            );
            Ok(())
        }
        Commands::SyncCache => {
            let (_, props) = load_configs(&cli.game_dir)?;
            sync_cache(&cli.game_dir, &props)?;
            println!("Cache synced to ~/.runite_rs/runescape.");
            Ok(())
        }
        Commands::FetchCache { force } => {
            let (_, props) = load_configs(&cli.game_dir)?;
            let bytes = fetch_cache(&cli.game_dir, &props, force).await?;
            println!(
                "Cache ready: {:.1} MB in {}",
                bytes as f64 / 1024.0 / 1024.0,
                cli.game_dir.join(&props.cache_path).display()
            );
            Ok(())
        }
        Commands::Run {
            server_only,
            skip_java_check,
            allow_spaces_in_path,
            java_cmd,
        } => {
            run_singleplayer(
                &cli.game_dir,
                server_only,
                skip_java_check,
                allow_spaces_in_path,
                &java_cmd,
            )
            .await
        }
    }
}

fn db_path(game_dir: &Path, props: &WorldProps) -> PathBuf {
    // Upstream's database was named `global` (global.sql); keep the name.
    game_dir.join(&props.data_path).join("global.db")
}

fn open_db(game_dir: &Path, props: &WorldProps) -> Result<Db, LauncherError> {
    let path = db_path(game_dir, props);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let db = Db::open(&path)?;
    if !path.exists() {
        return Err(LauncherError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("database failed to create at {}", path.display()),
        )));
    }
    Ok(db)
}

fn load_configs(game_dir: &Path) -> Result<(ClientConfig, WorldProps), LauncherError> {
    let config_path = game_dir.join("config.json");
    let client_cfg = if config_path.exists() {
        ClientConfig::load(&config_path)?
    } else {
        ClientConfig::default()
    };

    // Dispatch JSON (real format) vs legacy .conf — WorldProps::load handles both.
    let props_path = game_dir.join("worldprops").join("default.json");
    let props_path = if props_path.exists() {
        props_path
    } else {
        game_dir.join("worldprops").join("default.conf")
    };
    let world_props = if props_path.exists() {
        WorldProps::load(&props_path)?
    } else {
        WorldProps::default()
    };

    Ok((client_cfg, world_props))
}

fn ensure_port_free(port: u16) -> Result<(), LauncherError> {
    match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => {
            drop(listener);
            Ok(())
        }
        Err(_) => Err(LauncherError::PortInUse(port)),
    }
}

/// Creates data directories and seeds the database (idempotent).
fn init_store(game_dir: &Path, props: &WorldProps, db: &Db) -> Result<(), LauncherError> {
    fs::create_dir_all(game_dir.join(&props.save_path))?;
    fs::create_dir_all(game_dir.join(&props.grand_exchange_data_path))?;
    fs::create_dir_all(game_dir.join(&props.logs_path))?;
    // Db::open already ran schema + seeds; touching it here verifies access.
    let _ = db.path().to_path_buf();
    Ok(())
}

/// Grants rights=2 to an existing account.
fn grant_admin(db: &Db, username: &str) -> Result<(), LauncherError> {
    let name = username.trim();
    let updated = rs2009_db::accounts::set_rights(db, name, rs2009_db::accounts::Rights::Admin)?;
    if !updated {
        return Err(LauncherError::NoSuchAccount(name.to_string()));
    }
    Ok(())
}

/// Java 8 precheck: `java -version` output must mention 1.8 (mirrors
/// run-windows.cmd's JAVA_HOME check).
fn check_java8(java_cmd: &str) -> Result<(), LauncherError> {
    let output = std::process::Command::new(java_cmd)
        .arg("-version")
        .output()
        .map_err(|_| LauncherError::Java8Missing(java_cmd.to_string()))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if text.contains("version \"1.8") || text.contains("version \"8") {
        Ok(())
    } else {
        Err(LauncherError::Java8Missing(format!(
            "{java_cmd} (found: {})",
            text.lines().next().unwrap_or("unknown")
        )))
    }
}

/// Cache sync: copies files from the game cache dir into
/// `~/.runite_rs/runescape` (robocopy equivalent, idempotent — copies when
/// source is newer or missing at the destination).
fn sync_cache(game_dir: &Path, props: &WorldProps) -> Result<(), LauncherError> {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map_err(|_| LauncherError::NoHomeDir)?;
    let target = PathBuf::from(home).join(".runite_rs").join("runescape");
    fs::create_dir_all(&target)?;
    let source = game_dir.join(&props.cache_path);
    if !source.exists() {
        info!(source = %source.display(), "no cache directory yet; skipping sync");
        return Ok(());
    }
    for entry in fs::read_dir(&source)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let dest = target.join(entry.file_name());
        let needs_copy = match (fs::metadata(entry.path()), fs::metadata(&dest)) {
            (Ok(src), Ok(dst)) => {
                src.modified()
                    .ok()
                    .zip(dst.modified().ok())
                    .map(|(s, d)| s > d)
                    .unwrap_or(true)
                    || src.len() != dst.len()
            }
            (Ok(_), Err(_)) => true,
            _ => false,
        };
        if needs_copy {
            fs::copy(entry.path(), &dest)?;
        }
    }
    Ok(())
}

/// A cache file needs downloading when missing, empty, or force is set.
fn needs_download(dest: &Path, force: bool) -> bool {
    force || fs::metadata(dest).map(|m| m.len() == 0).unwrap_or(true)
}

/// Downloads the real 530 cache into the game data directory using
/// `curl` (present on Windows 10+, macOS and Linux). Skips files that
/// already exist and are non-empty (unless `force`). Returns the total bytes
/// present after the download.
async fn fetch_cache(
    game_dir: &Path,
    props: &WorldProps,
    force: bool,
) -> Result<u64, LauncherError> {
    let dest_dir = game_dir.join(&props.cache_path);
    fs::create_dir_all(&dest_dir)?;
    // probe curl once
    let probe = Command::new("curl")
        .arg("--version")
        .output()
        .await
        .map_err(|_| LauncherError::CurlMissing)?;
    if !probe.status.success() {
        return Err(LauncherError::CurlMissing);
    }
    let mut downloaded = 0u64;
    let mut skipped = 0usize;
    for file in cache_files() {
        let dest = dest_dir.join(&file);
        if !needs_download(&dest, force) {
            skipped += 1;
            continue;
        }
        let url = format!("{CACHE_BASE}/{file}");
        let part = dest_dir.join(format!("{file}.part"));
        info!(%url, "downloading");
        let output = Command::new("curl")
            .arg("-L")
            .arg("-f")
            .arg("-sS")
            .arg("--retry")
            .arg("3")
            .arg("--retry-delay")
            .arg("2")
            .arg("-o")
            .arg(&part)
            .arg(&url)
            .output()
            .await
            .map_err(|err| LauncherError::DownloadFailed {
                file: file.clone(),
                detail: err.to_string(),
            })?;
        if !output.status.success() {
            let _ = fs::remove_file(&part);
            return Err(LauncherError::DownloadFailed {
                file,
                detail: format!(
                    "curl exit {}: {}",
                    output.status.code().unwrap_or(-1),
                    String::from_utf8_lossy(&output.stderr).trim()
                ),
            });
        }
        fs::rename(&part, &dest)?;
        downloaded += fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    }
    // validate: the cache must open and expose the Lumbridge terrain
    let cache = rs2009_protocol::cache::DiskCache::open(&dest_dir)
        .map_err(|err| LauncherError::CacheValidation(err.to_string()))?;
    let has_lumbridge = cache
        .find_archive(5, "m50_50")
        .map_err(|err| LauncherError::CacheValidation(err.to_string()))?
        .is_some();
    if !has_lumbridge {
        return Err(LauncherError::CacheValidation(
            "the map index is missing m50_50 (Lumbridge)".into(),
        ));
    }
    if skipped > 0 {
        info!(
            skipped,
            "existing cache files kept (use --force to re-download)"
        );
    }
    let total: u64 = cache_files()
        .iter()
        .map(|f| fs::metadata(dest_dir.join(f)).map(|m| m.len()).unwrap_or(0))
        .sum();

    // the GeneralUser GS soundfont for the native music engine (#54):
    // free license (mrbumpy409/GeneralUser-GS), ~31 MB
    let sf2 = game_dir.join("data").join("soundfont.sf2");
    if needs_download(&sf2, force) {
        let url =
            "https://raw.githubusercontent.com/mrbumpy409/GeneralUser-GS/684543d5e5efaef08d02be50dcda8d552478fa60/GeneralUser-GS.sf2";
        info!(%url, "downloading music soundfont");
        let part = game_dir.join("data").join("soundfont.sf2.part");
        let output = Command::new("curl")
            .arg("-L")
            .arg("-f")
            .arg("-sS")
            .arg("--retry")
            .arg("3")
            .arg("--retry-delay")
            .arg("2")
            .arg("-o")
            .arg(&part)
            .arg(url)
            .output()
            .await
            .map_err(|err| LauncherError::DownloadFailed {
                file: "soundfont.sf2".into(),
                detail: err.to_string(),
            })?;
        if output.status.success() {
            fs::rename(&part, &sf2)?;
        } else {
            // the soundfont is optional: music is disabled without it, the
            // game itself keeps working
            let _ = fs::remove_file(&part);
            warn!("soundfont download failed — music will be disabled");
        }
    }
    let _ = downloaded;
    Ok(total)
}

async fn run_singleplayer(
    game_dir: &Path,
    server_only: bool,
    skip_java_check: bool,
    allow_spaces_in_path: bool,
    java_cmd: &str,
) -> Result<(), LauncherError> {
    let abs_dir = fs::canonicalize(game_dir).unwrap_or_else(|_| game_dir.to_path_buf());
    let abs_str = abs_dir.to_string_lossy();
    if !allow_spaces_in_path && abs_str.contains(' ') {
        return Err(LauncherError::SpaceInPath(abs_str.into_owned()));
    }

    let (client_cfg, props) = load_configs(game_dir)?;
    ensure_port_free(client_cfg.server_port)?;
    ensure_port_free(client_cfg.wl_port)?;
    ensure_port_free(client_cfg.js5_port)?;

    let client_jar = game_dir.join("client.jar");
    if !server_only && client_jar.exists() && !props.use_rsa {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput,
            "client.jar requires useRsa=true and a matching data/rt4-private.pem. Move the jar out of game/ to use the native client.").into());
    }
    if !server_only && client_jar.exists() && !skip_java_check {
        check_java8(java_cmd)?;
    }

    // First run: create store; then open the DB for the server.
    let db = open_db(game_dir, &props)?;
    init_store(game_dir, &props, &db)?;
    sync_cache(game_dir, &props)?;

    // real-cache hint: the game runs without it (procedural world), but the
    // real map needs the 530 cache
    let has_cache = game_dir
        .join(&props.cache_path)
        .join("main_file_cache.dat2")
        .exists();
    if !has_cache {
        info!(
            "no 530 cache found: running on the procedural world; \n         \
             run './rs2009-launcher fetch-cache' to download the real map (~90 MB)"
        );
    }

    let (tx, rx) = watch::channel(false);
    let mut server_handle = tokio::spawn(run_singleplayer_server(
        client_cfg.clone(),
        props.clone(),
        db,
        rx,
        game_dir.to_path_buf(),
    ));

    // Give the listeners a moment, then report.
    tokio::time::sleep(Duration::from_millis(500)).await;
    if server_handle.is_finished() {
        return server_handle
            .await
            .map_err(std::io::Error::other)?
            .map_err(Into::into);
    }
    info!(
        game = client_cfg.server_port,
        wl = client_cfg.wl_port,
        js5 = client_cfg.js5_port,
        "2009Scape Rust singleplayer running"
    );

    // client priority: original client.jar (Java 8, opt-in by presence) →
    // the native Rust client (no Java anywhere) → headless server
    if server_only {
        info!("Server-only mode; press Ctrl+C to stop");
        tokio::select! {
            result = &mut server_handle => {
                return result.map_err(std::io::Error::other)?.map_err(Into::into);
            }
            signal = tokio::signal::ctrl_c() => {
                signal?;
                let _ = tx.send(true);
            }
        }
    } else if client_jar.exists() {
        info!("Launching client.jar against the Rust server");
        let mut child = Command::new(java_cmd)
            .current_dir(game_dir)
            .args([
                "-Xmx1G",
                "-Xms1G",
                "-Dsun.java2d.opengl=true",
                "-jar",
                "client.jar",
            ])
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()?;
        let _ = child.wait().await;
        let _ = tx.send(true);
    } else {
        // native client: next to the launcher binary
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let native = exe_dir
            .as_ref()
            .map(|d| d.join(format!("rs2009-client{}", std::env::consts::EXE_SUFFIX)))
            .filter(|p| p.exists());
        if let Some(native) = native {
            info!(client = %native.display(), "Launching the native Rust client");
            let mut child = Command::new(&native)
                .arg("--host")
                .arg("127.0.0.1")
                .arg("--port")
                .arg(client_cfg.server_port.to_string())
                .arg("--world")
                .arg(&props.world_name)
                .arg("--cache-dir")
                .arg(abs_dir.join(&props.cache_path))
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .spawn()?;
            let _ = child.wait().await;
            let _ = tx.send(true);
        } else {
            info!("No client found; running headless Rust server until Ctrl+C");
            info!("(place the original client.jar into the game dir for the Java client)");
            tokio::signal::ctrl_c().await?;
            let _ = tx.send(true);
        }
    }

    if let Err(err) = server_handle.await {
        warn!(error = %err, "Server task exited abnormally");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_path_follows_props_data_dir() {
        let props = WorldProps::default();
        let path = db_path(Path::new("game"), &props);
        assert_eq!(path, PathBuf::from("game/data/global.db"));
    }

    #[test]
    fn load_configs_prefers_json_worldprops() {
        let dir = std::env::temp_dir().join(format!("rs2009launcher-{}", std::process::id()));
        fs::create_dir_all(dir.join("worldprops")).unwrap();
        fs::write(
            dir.join("config.json"),
            r#"{"ip_address":"localhost","server_port":43594,"wl_port":5555,"js5_port":43593}"#,
        )
        .unwrap();
        fs::write(
            dir.join("worldprops").join("default.json"),
            r#"{"worldID": "1", "name": "2009Scape", "default_xp_rate": "5"}"#,
        )
        .unwrap();
        let (cfg, props) = load_configs(&dir).unwrap();
        assert_eq!(cfg.wl_port, 5555);
        assert_eq!(props.world_id, 1);
        assert_eq!(props.world_name, "2009Scape");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_configs_falls_back_to_conf() {
        let dir = std::env::temp_dir().join(format!("rs2009launcher2-{}", std::process::id()));
        fs::create_dir_all(dir.join("worldprops")).unwrap();
        fs::write(
            dir.join("worldprops").join("default.conf"),
            "[world]\nname = \"Legacy\"\nworld_id = \"2\"\n",
        )
        .unwrap();
        let (_, props) = load_configs(&dir).unwrap();
        assert_eq!(props.world_name, "Legacy");
        assert_eq!(props.world_id, 2);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn init_db_and_grant_admin_flow() {
        let dir = std::env::temp_dir().join(format!("rs2009launcher3-{}", std::process::id()));
        let (_, props) =
            load_configs(&dir).unwrap_or((ClientConfig::default(), WorldProps::default()));
        let props = WorldProps::default();
        fs::create_dir_all(&dir).unwrap();
        let db = open_db(&dir, &props).unwrap();
        init_store(&dir, &props, &db).unwrap();

        // seeded admin exists
        grant_admin(&db, "2009Scape").unwrap();
        // unknown account fails cleanly
        assert!(grant_admin(&db, "ghost").is_err());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cache_sync_is_idempotent() {
        let dir = std::env::temp_dir().join(format!("rs2009launcher4-{}", std::process::id()));
        let props = WorldProps::default();
        let cache_src = dir.join(&props.cache_path);
        fs::create_dir_all(&cache_src).unwrap();
        fs::write(cache_src.join("main_file_cache.dat2"), b"fakecache").unwrap();
        sync_cache(&dir, &props).unwrap();
        // second sync must not fail
        sync_cache(&dir, &props).unwrap();
        // destination exists
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap();
        assert!(PathBuf::from(&home)
            .join(".runite_rs/runescape/main_file_cache.dat2")
            .exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cache_file_list_matches_the_530_layout() {
        let files = cache_files();
        assert_eq!(files.len(), 31, "dat2 + idx0..=28 + idx255");
        assert_eq!(files.first().unwrap(), "main_file_cache.dat2");
        assert_eq!(files[1], "main_file_cache.idx0");
        assert_eq!(files[29], "main_file_cache.idx28");
        assert_eq!(files.last().unwrap(), "main_file_cache.idx255");
    }

    #[test]
    fn needs_download_skips_existing_files() {
        let dir = std::env::temp_dir().join(format!("rs2009launcher5-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("main_file_cache.dat2");
        fs::write(&file, b"x").unwrap();
        assert!(!needs_download(&file, false), "present file skipped");
        assert!(needs_download(&file, true), "force re-downloads");
        let empty = dir.join("main_file_cache.idx0");
        fs::write(&empty, b"").unwrap();
        assert!(needs_download(&empty, false), "empty file re-downloads");
        assert!(
            needs_download(&dir.join("missing"), false),
            "missing file downloads"
        );
        fs::remove_dir_all(&dir).ok();
    }
}
