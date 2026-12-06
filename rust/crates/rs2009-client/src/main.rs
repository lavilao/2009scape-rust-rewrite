//! Headless smoke client CLI: runs the JS5 + world list + login flow
//! against a running 2009Scape Rust server and prints a summary.

use clap::Parser;
use std::net::Ipv4Addr;

#[derive(Parser)]
#[command(
    name = "rs2009-client",
    version,
    about = "Headless protocol smoke client for the 2009Scape Rust server"
)]
struct Cli {
    /// Server host.
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    /// Game port (default: singleplayer 43594).
    #[arg(long, default_value_t = 43594)]
    game_port: u16,
    /// World list port (default: singleplayer 5555).
    #[arg(long, default_value_t = 5555)]
    wl_port: u16,
    /// JS5 port (default: singleplayer 43593).
    #[arg(long, default_value_t = 43593)]
    js5_port: u16,
    /// Username to log in with (auto-created when use_auth=false).
    #[arg(long, default_value = "smoke_tester")]
    username: String,
    /// Password for the login.
    #[arg(long, default_value = "smokepass123")]
    password: String,
}

#[tokio::main]
async fn main() {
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

    match smoke(
        &host,
        cli.game_port,
        cli.wl_port,
        cli.js5_port,
        &cli.username,
        &cli.password,
    )
    .await
    {
        Ok(summary) => {
            println!("JS5 responses ok: {}", summary.js5_files_ok);
            println!(
                "World: id={} activity='{}' address='{}' players={}",
                summary.world.id,
                summary.world.activity,
                summary.world.address,
                summary.world.players
            );
            println!(
                "Login: rights={} flagged={}",
                summary.login_rights, summary.login_flagged
            );
            println!("Welcome: '{}'", summary.welcome_message);
            println!("Run energy: {}", summary.run_energy);
            println!("Skill packets: {}", summary.skills_seen);
            println!("SMOKE TEST PASSED");
        }
        Err(err) => {
            eprintln!("SMOKE TEST FAILED: {err}");
            std::process::exit(1);
        }
    }
}

/// Extended smoke: all three flows in sequence.
async fn smoke(
    host: &str,
    game_port: u16,
    wl_port: u16,
    js5_port: u16,
    username: &str,
    password: &str,
) -> Result<rs2009_client::SmokeSummary, rs2009_client::ClientError> {
    let js5_ok = rs2009_client::run_js5_flow(host, js5_port, 3).await?;
    let world = rs2009_client::run_worldlist_flow(host, wl_port).await?;
    let login = rs2009_client::run_login_flow(host, game_port, username, password).await?;
    Ok(rs2009_client::SmokeSummary {
        world,
        login_rights: login.rights,
        welcome_message: login.welcome_message,
        js5_files_ok: js5_ok,
        skills_seen: login.skills_seen,
        run_energy: login.run_energy,
        login_flagged: login.flagged,
    })
}
