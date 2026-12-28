//! Standalone local world server; it does not start a desktop client.

use std::error::Error;
use std::path::{Path, PathBuf};

use clap::Parser;
use rs2009_config::{ClientConfig, WorldProps};
use rs2009_db::Db;
use rs2009_server::{net::Listeners, run_with_listeners};
use tokio::sync::watch;

#[derive(Parser)]
#[command(
    version,
    about = "Run the 2009Scape Rust world server without a client"
)]
struct Args {
    /// Directory containing config.json, worldprops/, and data/.
    #[arg(long, default_value = "game")]
    game_dir: PathBuf,
    /// Override the game listener port from config.json.
    #[arg(long)]
    game_port: Option<u16>,
    /// Override the world list listener port from config.json.
    #[arg(long)]
    world_list_port: Option<u16>,
    /// Override the cache (JS5) listener port from config.json.
    #[arg(long)]
    js5_port: Option<u16>,
    /// Enable the RT4 port using this PKCS#8 PEM private key.
    #[arg(long)]
    rt4_key: Option<PathBuf>,
    /// RT4 game and JS5 port (defaults to game port plus world ID).
    #[arg(long)]
    rt4_port: Option<u16>,
}

fn configs(dir: &Path) -> Result<(ClientConfig, WorldProps), rs2009_config::ConfigError> {
    let config = dir.join("config.json");
    let config = if config.is_file() {
        ClientConfig::load(config)?
    } else {
        ClientConfig::default()
    };
    let json = dir.join("worldprops/default.json");
    let conf = dir.join("worldprops/default.conf");
    let props = if json.is_file() {
        WorldProps::load(json)?
    } else if conf.is_file() {
        WorldProps::load(conf)?
    } else {
        WorldProps::default()
    };
    Ok((config, props))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let args = Args::parse();
    let (mut cfg, props) = configs(&args.game_dir)?;
    if let Some(port) = args.game_port {
        cfg.server_port = port;
    }
    if let Some(port) = args.world_list_port {
        cfg.wl_port = port;
    }
    if let Some(port) = args.js5_port {
        cfg.js5_port = port;
    }
    cfg.validate()?;
    let data_dir = args.game_dir.join(&props.data_path);
    std::fs::create_dir_all(&data_dir)?;
    let db = Db::open(data_dir.join("global.db"))?;
    let cache = args.game_dir.join(&props.cache_path);
    let mut listeners = Listeners::bind_local(&cfg).await?;
    if props.use_rsa || args.rt4_key.is_some() || args.rt4_port.is_some() {
        let port = args
            .rt4_port
            .or_else(|| cfg.server_port.checked_add(props.world_id))
            .ok_or("RT4 port overflow")?;
        let path = args
            .rt4_key
            .unwrap_or_else(|| data_dir.join("rt4-private.pem"));
        listeners.enable_rt4(port, &path).await?;
    }
    let (game, world_list, js5) = listeners.local_ports();
    tracing::info!(
        game,
        world_list,
        js5,
        "2009Scape Rust server listening on 127.0.0.1"
    );
    let (stop, shutdown) = watch::channel(false);
    let server = run_with_listeners(listeners, props, db, shutdown, cache);
    tokio::pin!(server);
    tokio::select! {
        result = &mut server => result?,
        signal = tokio::signal::ctrl_c() => {
            signal?;
            stop.send_replace(true);
            server.await?;
        }
    }
    Ok(())
}
