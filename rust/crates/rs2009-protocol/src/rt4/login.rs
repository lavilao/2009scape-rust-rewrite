//! LoginManager.loop and Login.decodeFromBuffer. Raw RSA is specific to
//! this historical loopback protocol. Never reuse these keys elsewhere.
use super::invalid;
use crate::{PacketReader, PacketWriter, ProtocolError, CLIENT_REVISION};
use rand::{rngs::OsRng, RngCore};
use rsa::{
    pkcs8::{DecodePrivateKey, DecodePublicKey},
    traits::PublicKeyParts,
    BigUint,
};
pub use rsa::{RsaPrivateKey, RsaPublicKey};
use std::path::Path;

// Public modulus from rt4.GlobalConfig, client revision 61b952d.
const MODULUS:&str="96982303379631821170939875058071478695026608406924780574168393250855797534862289546229721580153879336741968220328805101128831071152160922518190059946555203865621183480223212969502122536662721687753974815205744569357388338433981424032996046420057284324856368815997832596174397728134370577184183004453899764051";
pub fn public_key(path: Option<&Path>) -> Result<RsaPublicKey, ProtocolError> {
    if let Some(path) = path {
        return RsaPublicKey::read_public_key_pem_file(path)
            .map_err(|_| invalid("expected RT4 public key in SPKI PEM format"));
    }
    RsaPublicKey::new(MODULUS.parse().unwrap(), 65537u32.into())
        .map_err(|_| invalid("RT4 public key"))
}
pub fn private_key(path: &Path) -> Result<RsaPrivateKey, ProtocolError> {
    let key = RsaPrivateKey::read_pkcs8_pem_file(path)
        .map_err(|_| invalid("expected RT4 private key in PKCS#8 PEM format"))?;
    if !(128..=254).contains(&key.size()) {
        return Err(invalid("RT4 requires a 128-254 byte modulus"));
    }
    Ok(key)
}
pub fn name37(name: &str) -> Result<u64, ProtocolError> {
    if name.is_empty() || name.len() > 12 {
        return Err(invalid("RT4 names must be 1-12 characters"));
    }
    let mut value = 0u64;
    for b in name.bytes() {
        value = value * 37
            + match b.to_ascii_lowercase() {
                b'a'..=b'z' => u64::from(b.to_ascii_lowercase() - 96),
                b'0'..=b'9' => u64::from(b - 21),
                b' ' | b'_' => 0,
                _ => return Err(invalid("invalid RT4 username")),
            };
    }
    if value == 0 {
        return Err(invalid("blank username"));
    }
    while value % 37 == 0 {
        value /= 37;
    }
    Ok(value)
}
pub(super) fn unpack(mut n: u64) -> Result<String, ProtocolError> {
    if n == 0 || n >= 37u64.pow(12) || n % 37 == 0 {
        return Err(invalid("invalid base37 name"));
    }
    let mut chars = Vec::new();
    while n != 0 {
        chars.push(b"_abcdefghijklmnopqrstuvwxyz0123456789"[(n % 37) as usize] as char);
        n /= 37;
    }
    Ok(chars.into_iter().rev().collect())
}

pub fn request(
    key: &RsaPublicKey,
    name: &str,
    password: &str,
    seed: u64,
    crcs: &[u32; 29],
) -> Result<Vec<u8>, ProtocolError> {
    if !password.is_ascii() || password.len() > 80 || password.contains(char::is_control) {
        return Err(invalid(
            "RT4 password must be printable ASCII, at most 80 bytes",
        ));
    }
    let mut plain = PacketWriter::new();
    plain.write_u8(10);
    plain.write_u64(OsRng.next_u64());
    plain.write_u64(seed);
    plain.write_u64(name37(name)?);
    plain.write_jagstr(password);
    plain.write_bytes(&[0; 3]);
    if plain.len() >= key.size() || !(128..=254).contains(&key.size()) {
        return Err(invalid("unsupported RT4 key size"));
    }
    let m = BigUint::from_bytes_be(plain.as_bytes());
    let mut encrypted = rsa::hazmat::rsa_encrypt(key, &m)
        .map_err(|_| invalid("RT4 login encryption"))?
        .to_bytes_be();
    // Java BigInteger.toByteArray is signed.
    if encrypted[0] & 128 != 0 {
        encrypted.insert(0, 0);
    }
    let mut w = PacketWriter::new();
    w.write_u32(CLIENT_REVISION);
    w.write_bytes(&[255, 0, 1, 1]);
    w.write_u16(765);
    w.write_u16(503);
    w.write_u8(0);
    let mut uid = [0; 24];
    OsRng.fill_bytes(&mut uid);
    w.write_bytes(&uid);
    w.write_jagstr("");
    w.write_u32(0);
    w.write_u32(0);
    w.write_u16(0);
    for crc in crcs {
        w.write_u32(*crc);
    }
    w.write_u8(encrypted.len() as u8);
    w.write_bytes(&encrypted);
    let mut packet = vec![16];
    packet.extend((w.len() as u16).to_be_bytes());
    packet.extend(w.into_bytes());
    Ok(packet)
}

pub struct Login {
    pub name: String,
    pub password: String,
    pub resizable: bool,
    pub verify_id: u16,
}
pub fn decode(key: &RsaPrivateKey, body: &[u8], seed: u64) -> Result<Login, ProtocolError> {
    let mut r = PacketReader::new(body);
    let rev = r.read_u32()?;
    if rev != CLIENT_REVISION {
        return Err(ProtocolError::UnsupportedRevision(rev));
    }
    r.read_bytes(3)?;
    let resizable = r.read_u8()? > 1;
    r.read_bytes(29)?;
    r.read_jagstr()?;
    r.read_bytes(8)?;
    let verify_id = r.read_u16()?;
    r.read_bytes(29 * 4)?;
    let len = r.read_u8()? as usize;
    if len != r.remaining() || len == 0 || len > key.size() + 1 {
        return Err(invalid("RSA block length"));
    }
    let encrypted = BigUint::from_bytes_be(r.read_bytes(len)?);
    let plain = rsa::hazmat::rsa_decrypt_and_check(key, Some(&mut OsRng), &encrypted)
        .map_err(|_| invalid("invalid RT4 login"))?
        .to_bytes_be();
    let mut block = PacketReader::new(&plain);
    if block.read_u8()? != 10 {
        return Err(invalid("invalid RT4 login"));
    }
    block.read_u64()?;
    if block.read_u64()? != seed {
        return Err(invalid("invalid RT4 login"));
    }
    let name = unpack(block.read_u64()?)?;
    let password = block.read_jagstr()?;
    if password.is_empty() || password.len() > 80 || !password.is_ascii() {
        return Err(invalid("invalid RT4 login"));
    }
    Ok(Login {
        name,
        password,
        resizable,
        verify_id,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn login_round_trip() {
        let key = RsaPrivateKey::new(&mut OsRng, 1024).unwrap();
        let wire = request(&key.to_public_key(), "Test 123", "example", 99, &[0; 29]).unwrap();
        assert_eq!(
            wire.len() - 3,
            u16::from_be_bytes([wire[1], wire[2]]) as usize
        );
        let login = decode(&key, &wire[3..], 99).unwrap();
        assert_eq!(login.name, "test_123");
        assert_eq!(login.password, "example");
        assert!(decode(&key, &wire[3..], 98).is_err());
        assert!(decode(&key, &wire[3..wire.len() - 1], 99).is_err());
        assert_eq!(public_key(None).unwrap().size(), 128);
    }
}
