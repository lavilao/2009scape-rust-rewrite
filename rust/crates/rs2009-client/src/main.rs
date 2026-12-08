//! The native 2009Scape client binary: opens a window, shows the login
//! screen and plays against the local Rust server.

use clap::Parser;
use rs2009_client::app::{App, RendererChoice};
use std::net::Ipv4Addr;
use std::path::PathBuf;
use winit::event_loop::EventLoop;

#[derive(Parser)]
#[command(
    name = "rs2009-client",
    version,
    about = "2009Scape native client — play offline, no Java"
)]
struct Cli {
    /// Server host.
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    /// Game port (default: singleplayer 43594).
    #[arg(long, default_value_t = 43594)]
    port: u16,
    /// Prefilled username (the login form still lets you edit it).
    #[arg(long, default_value = "")]
    username: String,
    /// Prefilled password.
    #[arg(long, default_value = "")]
    password: String,
    /// World name shown in the HUD.
    #[arg(long, default_value = "2009Scape")]
    world: String,
    /// Cache directory for the real map (default: game/data/cache).
    #[arg(long, default_value = "game/data/cache")]
    cache_dir: PathBuf,
    /// Renderer backend: auto (GPU if available), gpu, sw (software).
    #[arg(long, default_value = "auto")]
    renderer: RendererChoice,
    /// Start with music disabled.
    #[arg(long)]
    mute: bool,
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let cli = Cli::parse();
    let host = if cli.host == "localhost" {
        Ipv4Addr::LOCALHOST.to_string()
    } else {
        cli.host.clone()
    };
    let cache_dir = if cli.cache_dir.exists() {
        Some(cli.cache_dir.clone())
    } else {
        None
    };

    let event_loop = EventLoop::new().expect("create event loop");
    let mut app = App::with_audio(
        host,
        cli.port,
        cli.username,
        cli.password,
        cache_dir,
        cli.world,
        cli.renderer,
        cli.mute,
    );
    event_loop.run_app(&mut app);
}
