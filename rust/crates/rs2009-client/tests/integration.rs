//! End-to-end integration test: boots the real Rust server on ephemeral
//! ports and drives the headless client through JS5 + world list + login.

use rs2009_client as client;
use rs2009_config::WorldProps;
use rs2009_db::Db;
use rs2009_server::net::Listeners;
use rs2009_server::run_with_listeners;
use tokio::sync::watch;

struct ServerGuard {
    shutdown_tx: watch::Sender<bool>,
    handle: tokio::task::JoinHandle<Result<(), rs2009_server::ServerError>>,
    ports: (u16, u16, u16),
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.shutdown_tx.send(true);
        self.handle.abort();
    }
}

async fn boot_server() -> ServerGuard {
    let listeners = Listeners::bind_ephemeral().await.expect("bind listeners");
    let ports = listeners.local_ports();
    let db = Db::open_in_memory().expect("open db");
    let (tx, rx) = watch::channel(false);
    // No cache in test dirs: the JS5 server falls back to stub containers.
    let cache_dir = std::env::temp_dir().join(format!("rs2009-it-cache-{}", std::process::id()));
    let handle = tokio::spawn(run_with_listeners(
        listeners,
        WorldProps::default(),
        db,
        rx,
        cache_dir,
    ));
    ServerGuard {
        shutdown_tx: tx,
        handle,
        ports,
    }
}

#[tokio::test]
async fn js5_flow_against_live_server() {
    let guard = boot_server().await;
    let (_, _, js5) = guard.ports;
    let ok = client::run_js5_flow("127.0.0.1", js5, 3)
        .await
        .expect("js5 flow");
    assert_eq!(ok, 3);
}

#[tokio::test]
async fn worldlist_flow_against_live_server() {
    let guard = boot_server().await;
    let (_, wl, _) = guard.ports;
    let entry = client::run_worldlist_flow("127.0.0.1", wl)
        .await
        .expect("world list flow");
    assert_eq!(entry.id, 1);
    assert_eq!(entry.address, "127.0.0.1");
    assert_eq!(entry.activity, "2009Scape Classic.");
}

#[tokio::test]
async fn login_flow_auto_creates_and_welcomes() {
    let guard = boot_server().await;
    let (game, _, _) = guard.ports;
    let summary = client::run_login_flow("127.0.0.1", game, "itester", "hunter2pass")
        .await
        .expect("login flow");
    // noauth_default_admin promotes the first player to admin (rights=2)
    assert_eq!(summary.rights, 2);
    assert!(
        summary.welcome_message.contains("itester"),
        "welcome names the player"
    );
    assert_eq!(summary.run_energy, 100);
    assert!(summary.skills_seen >= 24, "all 24 skill packets arrive");
}

#[tokio::test]
async fn login_wrong_password_is_rejected() {
    let guard = boot_server().await;
    let (game, _, _) = guard.ports;
    // create the account first
    let _ = client::run_login_flow("127.0.0.1", game, "wrongpw", "correctpass")
        .await
        .expect("first login");
    let err = client::run_login_flow("127.0.0.1", game, "wrongpw", "not-the-pass")
        .await
        .expect_err("second login with wrong password must fail");
    match err {
        client::ClientError::LoginRejected(code) => assert_eq!(code, 3, "invalid credentials"),
        other => panic!("expected LoginRejected, got {other:?}"),
    }
}
