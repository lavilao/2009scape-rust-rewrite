use clap::{Parser, Subcommand};
use rs2009_config::{ClientConfig, WorldProps};
use rs2009_server::{run_singleplayer_server, GrandExchangeDb, PlayerRights, PlayerSave};
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use thiserror::Error;
use tokio::process::Command;
use tokio::sync::watch;
use tracing::{info, warn};

#[derive(Debug, Error)]
enum LauncherError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Config error: {0}")]
    Config(#[from] rs2009_config::ConfigError),
    #[error("Server error: {0}")]
    Server(#[from] rs2009_server::ServerError),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Port {0} is already in use; cannot start singleplayer server")]
    PortInUse(u16),
    #[error("Installation path contains spaces ('{0}'); move 2009Scape to a space-free path")]
    SpaceInPath(String),
}

#[derive(Parser)]
#[command(
    name = "rs2009-launcher",
    version,
    about = "Rust rewrite of the 2009Scape Singleplayer launcher (launch.sh / launch.bat / run-linux.sh)"
)]
struct Cli {
    #[arg(long, default_value = "game")]
    game_dir: PathBuf,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Preflight checks, optional first-run initialization, and launch server + client.
    Run {
        #[arg(long, default_value_t = true)]
        embedded_server: bool,
        #[arg(long)]
        allow_spaces_in_path: bool,
        #[arg(long, default_value = "java")]
        java_cmd: String,
    },
    /// Initializes singleplayer data directories, Grand Exchange store, and client cache path.
    InitDb,
    /// Resets local singleplayer save files and Grand Exchange database.
    ResetDb,
    /// Grants Administrator rights (rights = 2) to a local player save profile.
    GrantAdmin {
        #[arg(long)]
        username: String,
    },
    /// Validates game/config.json and game/worldprops/default.conf.
    ValidateConfig,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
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
            println!(
                "Configuration valid: world='{}' server_port={} js5_port={} xp_rate={:.1}x",
                props.world_name, cfg.server_port, cfg.js5_port, props.default_xp_rate
            );
            Ok(())
        }
        Commands::InitDb => {
            let (_, props) = load_configs(&cli.game_dir)?;
            init_singleplayer_store(&cli.game_dir, &props)?;
            println!("Initialized singleplayer data store and cache directory.");
            Ok(())
        }
        Commands::ResetDb => {
            let (_, props) = load_configs(&cli.game_dir)?;
            let eco_dir = cli.game_dir.join(&props.grand_exchange_data_path);
            let save_dir = cli.game_dir.join(&props.save_path);
            if eco_dir.exists() {
                fs::remove_dir_all(&eco_dir)?;
            }
            if save_dir.exists() {
                fs::remove_dir_all(&save_dir)?;
            }
            init_singleplayer_store(&cli.game_dir, &props)?;
            println!("Reset singleplayer database and player saves.");
            Ok(())
        }
        Commands::GrantAdmin { username } => {
            let (_, props) = load_configs(&cli.game_dir)?;
            let save_dir = cli.game_dir.join(&props.save_path);
            fs::create_dir_all(&save_dir)?;
            let safe_name = username.trim().to_ascii_lowercase();
            let profile_path = save_dir.join(format!("{safe_name}.json"));
            let mut profile = if profile_path.exists() {
                let raw = fs::read_to_string(&profile_path)?;
                serde_json::from_str::<PlayerSave>(&raw)?
            } else {
                PlayerSave::new_default(&safe_name, &props)
            };
            profile.rights = PlayerRights::Administrator;
            fs::write(&profile_path, serde_json::to_string_pretty(&profile)?)?;
            println!("Granted Administrator rights (rights=2) to '{safe_name}'.");
            Ok(())
        }
        Commands::Run {
            embedded_server,
            allow_spaces_in_path,
            java_cmd,
        } => {
            run_singleplayer(&cli.game_dir, embedded_server, allow_spaces_in_path, &java_cmd).await
        }
    }
}

fn load_configs(game_dir: &Path) -> Result<(ClientConfig, WorldProps), LauncherError> {
    let config_path = game_dir.join("config.json");
    let client_cfg = if config_path.exists() {
        ClientConfig::load(&config_path)?
    } else {
        ClientConfig::default()
    };

    let props_path = game_dir.join("worldprops").join("default.conf");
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

fn init_singleplayer_store(game_dir: &Path, props: &WorldProps) -> Result<(), LauncherError> {
    let eco_dir = game_dir.join(&props.grand_exchange_data_path);
    let save_dir = game_dir.join(&props.save_path);
    let logs_dir = game_dir.join(&props.logs_path);
    fs::create_dir_all(&eco_dir)?;
    fs::create_dir_all(&save_dir)?;
    fs::create_dir_all(&logs_dir)?;

    let ge_db_path = eco_dir.join("grandexchange.db");
    if !ge_db_path.exists() {
        let seeded = GrandExchangeDb::seeded_default();
        fs::write(&ge_db_path, serde_json::to_string_pretty(&seeded)?)?;
    }

    // Mirror run-linux.sh copy_cache step into ~/.runite_rs/runescape
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        let target_cache = PathBuf::from(home).join(".runite_rs").join("runescape");
        fs::create_dir_all(&target_cache)?;
        let source_cache = game_dir.join(&props.cache_path);
        if source_cache.exists() {
            for entry in fs::read_dir(source_cache)? {
                let entry = entry?;
                if entry.file_type()?.is_file() {
                    let dest = target_cache.join(entry.file_name());
                    fs::copy(entry.path(), dest)?;
                }
            }
        }
    }
    Ok(())
}

async fn run_singleplayer(
    game_dir: &Path,
    embedded_server: bool,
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
    ensure_port_free(client_cfg.js5_port)?;

    let ge_db_path = game_dir
        .join(&props.grand_exchange_data_path)
        .join("grandexchange.db");
    if !ge_db_path.exists() {
        info!("First run detected in {}; initializing local data structures", game_dir.display());
        init_singleplayer_store(game_dir, &props)?;
    }

    let (tx, rx) = watch::channel(false);

    if embedded_server {
        let server_handle = tokio::spawn(run_singleplayer_server(
            client_cfg.clone(),
            props.clone(),
            game_dir.to_path_buf(),
            rx,
        ));

        // Optional RT4 client launch if client.jar exists alongside Rust server
        let client_jar = game_dir.join("client.jar");
        if client_jar.exists() {
            tokio::time::sleep(Duration::from_millis(500)).await;
            info!("Launching RT4 client.jar against Rust singleplayer server");
            let mut child = Command::new(java_cmd)
                .current_dir(game_dir)
                .args(["-Xmx1G", "-Xms1G", "-Dsun.java2d.opengl=true", "-jar", "client.jar"])
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit())
                .spawn()?;
            let _ = child.wait().await;
            let _ = tx.send(true);
        } else {
            info!("No client.jar found; running headless Rust world server until Ctrl+C");
            tokio::signal::ctrl_c().await?;
            let _ = tx.send(true);
        }

        if let Err(err) = server_handle.await {
            warn!(error = %err, "Server task exited abnormally");
        }
    } else {
        info!("Spawning legacy server.jar via Rust process supervisor");
        let mut server = Command::new(java_cmd)
            .current_dir(game_dir)
            .args(["-Xmx2G", "-Xms2G", "-jar", "server.jar"])
            .spawn()?;
        tokio::signal::ctrl_c().await?;
        let _ = server.kill().await;
    }

    Ok(())
}
