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
    /// Game port (default 43594 native, 43595 RT4).
    #[arg(long)]
    port: Option<u16>,
    /// Connect using the 2009scape Java server's revision 530 protocol.
    #[arg(long)]
    rt4: bool,
    /// Use a custom SPKI PEM public key and enable RT4.
    #[arg(long)]
    rt4_public_key: Option<PathBuf>,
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
    /// Headless test with a disposable account. Walks one tile east and logs out.
    #[arg(long)]
    smoke: bool,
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

    let rt4 =
        (cli.rt4 || cli.rt4_public_key.is_some()).then_some(rs2009_client::session::Rt4Config {
            public_key: cli.rt4_public_key,
            cache_dir: cache_dir.clone(),
        });
    let port = cli
        .port
        .unwrap_or(if rt4.is_some() { 43595 } else { 43594 });
    if cli.smoke {
        if cli.username.is_empty() || cli.password.is_empty() {
            eprintln!("Use a disposable --username and --password for --smoke");
            std::process::exit(2);
        }
        let handle =
            rs2009_client::SessionHandle::connect(host, port, cli.username, cli.password, rt4);
        if let Err(error) = smoke(&handle) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    let event_loop = EventLoop::new().expect("create event loop");
    let mut app = App::with_audio(
        host,
        port,
        cli.username,
        cli.password,
        cache_dir,
        cli.world,
        cli.renderer,
        cli.mute,
    );
    app.rt4 = rt4;
    event_loop.run_app(&mut app).expect("run client window");
}

fn smoke(session: &rs2009_client::SessionHandle) -> Result<(), String> {
    use rs2009_client::{Command, SessionEvent};
    use std::time::{Duration, Instant};
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut target = None;
    let mut moved = false;
    let mut inventory = false;
    let mut logged_in = false;
    let mut logout = false;
    while Instant::now() < deadline {
        let Some(event) = session.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        else {
            break;
        };
        match event {
            SessionEvent::LoginOk { .. } => logged_in = true,
            SessionEvent::LoginFailed(code) => return Err(format!("Login rejected ({code})")),
            SessionEvent::Region { x, y, plane } if target.is_none() => {
                let x = x.checked_add(1).ok_or("Invalid start tile")?;
                target = Some((x, y, plane));
                session.send(Command::Walk { x, y, run: false });
            }
            SessionEvent::PlayerPos { x, y, plane } if target == Some((x, y, plane)) => {
                moved = true
            }
            SessionEvent::Inventory(_) => inventory = true,
            SessionEvent::Disconnected(reason) => {
                if logout && matches!(reason.as_str(), "Logged out" | "server closed") {
                    println!("Login, inventory, walk to {target:?} and logout passed");
                    return Ok(());
                }
                return Err(reason);
            }
            _ => (),
        }
        if logged_in && inventory && moved && !logout {
            logout = true;
            session.send(Command::Logout);
        }
    }
    Err(format!("Session timed out (login={logged_in}, inventory={inventory}, moved={moved}, logout={logout})"))
}
