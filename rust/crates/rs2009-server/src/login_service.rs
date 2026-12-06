//! Login service: the pre-login handshake and the login block exchange.
//!
//! Flow (508 family, plain mode):
//! 1. client `[14][name_hash]` → server `[0][server_seed u64]`
//! 2. client sends the login block (flag 16/18, plain RSA block)
//! 3. server verifies credentials (bcrypt via `rs2009-db`), replies:
//!    `[2][rights u8][flagged u8]` on success, or a login error code.
//! 4. session ciphers: `decode = IsaacCipher::decode_cipher(session_seed)`,
//!    `encode = IsaacCipher::encode_cipher(session_seed)` where
//!    `session_seed = server_seed ^ client_key`.

use rs2009_protocol::isaac::IsaacCipher;
use rs2009_protocol::login::{response_code, LoginBlock, LOGIN_CRC_COUNT};
use rs2009_protocol::ProtocolError;

/// The server's view of a completed login session.
#[derive(Debug, Clone)]
pub struct LoginSession {
    pub username: String,
    pub password: String,
    pub server_seed: u64,
    pub client_key: u64,
}

impl LoginSession {
    /// `server_seed ^ client_key`.
    pub fn session_seed(&self) -> u64 {
        self.server_seed ^ self.client_key
    }

    /// Server decode cipher (for client→server opcodes).
    pub fn decode_cipher(&self) -> IsaacCipher {
        IsaacCipher::decode_cipher(self.session_seed())
    }

    /// Server encode cipher (for server→client opcodes, +50 rule).
    pub fn encode_cipher(&self) -> IsaacCipher {
        IsaacCipher::encode_cipher(self.session_seed())
    }
}

/// A parsed login attempt from the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginAttempt {
    pub block: LoginBlock,
}

impl LoginAttempt {
    /// Validates structure: revision, CRC count, magic already checked by
    /// `LoginBlock::decode`; this adds semantic checks.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.block.revision != rs2009_protocol::CLIENT_REVISION {
            return Err(ProtocolError::UnsupportedRevision(self.block.revision));
        }
        if self.block.crcs.len() != LOGIN_CRC_COUNT {
            return Err(ProtocolError::InvalidPayload(format!(
                "expected {LOGIN_CRC_COUNT} CRCs, got {}",
                self.block.crcs.len()
            )));
        }
        if self.block.username.trim().is_empty() {
            return Err(ProtocolError::InvalidPayload("empty username".into()));
        }
        if self.block.password.len() < 4 {
            // upstream rejects short passwords with code 9
            return Err(ProtocolError::InvalidPayload("password too short".into()));
        }
        Ok(())
    }
}

/// Response bytes for a successful login: `[2][rights][flagged]`.
pub fn encode_login_success(rights: u8, flagged: u8) -> [u8; 3] {
    [response_code::OK, rights, flagged]
}

/// Response bytes for a failed login (single code byte).
pub fn encode_login_failure(code: u8) -> [u8; 1] {
    [code]
}

/// Maps a db auth failure to a wire response code.
pub fn failure_code_for(username_missing: bool) -> u8 {
    if username_missing {
        response_code::INVALID_USERNAME
    } else {
        response_code::INVALID_CREDENTIALS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs2009_protocol::login::LoginBlockBuilder;

    const SERVER_SEED: u64 = 0x1122_3344_5566_7788;

    fn attempt(username: &str, password: &str) -> LoginAttempt {
        let mut builder = LoginBlockBuilder::new(username, password, SERVER_SEED);
        builder.client_key = 0x0102_0304_0506_0708;
        let bytes = builder.encode();
        LoginAttempt {
            block: LoginBlock::decode(&bytes).unwrap(),
        }
    }

    #[test]
    fn valid_attempt_passes_validation() {
        let a = attempt("player", "hunter2");
        a.validate().unwrap();
        assert_eq!(a.block.server_key, SERVER_SEED);
        assert_eq!(a.block.client_key, 0x0102_0304_0506_0708);
    }

    #[test]
    fn wrong_revision_rejected() {
        let mut a = attempt("player", "hunter2");
        a.block.revision = 508;
        assert!(a.validate().is_err());
    }

    #[test]
    fn short_password_rejected() {
        let a = attempt("player", "abc");
        assert!(a.validate().is_err());
    }

    #[test]
    fn session_ciphers_match_hyperion_rule() {
        let session = LoginSession {
            username: "player".into(),
            password: "pw".into(),
            server_seed: SERVER_SEED,
            client_key: 0x0102_0304_0506_0708,
        };
        let seed = SERVER_SEED ^ 0x0102_0304_0506_0708;
        // decode cipher seeded with [hi, lo, hi, lo]
        let mut decode = session.decode_cipher();
        let mut manual_decode = IsaacCipher::new([
            (seed >> 32) as u32,
            seed as u32,
            (seed >> 32) as u32,
            seed as u32,
        ]);
        assert_eq!(decode.next_u32(), manual_decode.next_u32());
        // encode cipher = +50 rule
        let mut encode = session.encode_cipher();
        let mut manual_encode = IsaacCipher::new([
            ((seed >> 32) as u32).wrapping_add(50),
            (seed as u32).wrapping_add(50),
            ((seed >> 32) as u32).wrapping_add(50),
            (seed as u32).wrapping_add(50),
        ]);
        assert_eq!(encode.next_u32(), manual_encode.next_u32());
    }

    #[test]
    fn success_frame_layout() {
        let frame = encode_login_success(2, 0);
        assert_eq!(frame, [2, 2, 0]);
        let frame = encode_login_failure(response_code::INVALID_CREDENTIALS);
        assert_eq!(frame, [3]);
    }

    #[test]
    fn failure_code_mapping() {
        assert_eq!(failure_code_for(true), response_code::INVALID_USERNAME);
        assert_eq!(failure_code_for(false), response_code::INVALID_CREDENTIALS);
    }
}
