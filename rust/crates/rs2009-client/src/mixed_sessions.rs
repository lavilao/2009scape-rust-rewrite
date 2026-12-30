//! Runs against the two listeners started by tests/rt4-mixed.sh.
use crate::{session::Rt4Config, Command, SessionEvent, SessionHandle};
use std::time::{Duration, Instant};

struct Peer {
    session: SessionHandle,
    history: Vec<String>,
}

impl Peer {
    fn login(name: &str, port: u16, config: Option<Rt4Config>) -> Self {
        let session = SessionHandle::connect(
            "127.0.0.1".into(),
            port,
            name.into(),
            "temporary".into(),
            config,
        );
        let mut peer = Self {
            session,
            history: Vec::new(),
        };
        peer.expect("inventory", |e| matches!(e, SessionEvent::Inventory(_)));
        peer
    }

    fn expect(&mut self, what: &str, predicate: impl Fn(&SessionEvent) -> bool) {
        let end = Instant::now() + Duration::from_secs(15);
        while Instant::now() < end {
            let remaining = end.saturating_duration_since(Instant::now());
            let Some(event) = self.session.recv_timeout(remaining) else {
                break;
            };
            match &event {
                SessionEvent::Disconnected(_) | SessionEvent::LoginFailed(_) => {
                    panic!("{what}: {event:?}")
                }
                SessionEvent::Message(line) => self.history.push(line.clone()),
                _ => {}
            }
            if predicate(&event) {
                return;
            }
        }
        panic!("missing {what}, chat history {:?}", self.history);
    }

    fn nearby(&mut self, name: &str, x: u16) {
        self.expect("other player", |event| {
            matches!(event, SessionEvent::Nearby(players) if players.iter().any(|p| p.name == name && (p.x, p.y, p.plane) == (x, 3218, 0)))
        });
    }

    fn speech(&mut self, name: &str, line: &str) {
        self.expect(
            "speech",
            |event| matches!(event, SessionEvent::Speech(who, text) if who == name && text == line),
        );
    }
}

#[test]
#[ignore = "requires tests/rt4-mixed.sh with disposable server and key"]
fn native_and_rt4_share_one_scene() {
    let config = Rt4Config {
        public_key: Some(std::env::var_os("RS2009_TEST_KEY").unwrap().into()),
        cache_dir: Some(std::env::var_os("RS2009_CACHE").unwrap().into()),
    };
    let mut rt4 = Peer::login("alice", 47121, Some(config));
    let mut native = Peer::login("bob", 47120, None);
    rt4.nearby("bob", 3222);
    native.nearby("alice", 3222);
    native.session.send(Command::Chat("hola alice".into()));
    rt4.speech("bob", "hola alice");
    native.speech("", "hola alice");
    rt4.session.send(Command::Chat("café bob".into()));
    native.speech("alice", "café bob");
    rt4.speech("", "café bob");
    rt4.session.send(Command::Walk {
        x: 3223,
        y: 3218,
        run: false,
    });
    native.nearby("alice", 3223);
    native.session.send(Command::Walk {
        x: 3224,
        y: 3218,
        run: true,
    });
    rt4.nearby("bob", 3224);
    for peer in [&rt4, &native] {
        for line in ["bob: hola alice", "alice: café bob"] {
            assert_eq!(peer.history.iter().filter(|s| *s == line).count(), 1);
        }
    }
    native.session.send(Command::Logout);
    rt4.expect(
        "departure",
        |event| matches!(event, SessionEvent::Nearby(players) if players.is_empty()),
    );
    rt4.session.send(Command::Logout);
}
