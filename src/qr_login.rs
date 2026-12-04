// acts like a phone that scans the QR code and accepts
use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD};
use rsa::{Oaep, RsaPublicKey, pkcs8::DecodePublicKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Mutex;

pub const USER_ID: &str = "1100000000000000001";
const TICKET: &str = "fake-ticket";

static KEY: Mutex<Option<RsaPublicKey>> = Mutex::new(None);

pub fn fake_token() -> String {
    format!(
        "{}.AAAAAA.{}",
        URL_SAFE_NO_PAD.encode(USER_ID),
        "fake".repeat(9)
    )
}

fn encrypt(data: &[u8]) -> Result<String> {
    let key = KEY.lock().unwrap().clone().context("no QR public key")?;
    Ok(STANDARD.encode(key.encrypt(&mut rand::thread_rng(), Oaep::new::<Sha256>(), data)?))
}

pub fn replies(message: &Value) -> Result<Vec<Value>> {
    Ok(match message["op"].as_str() {
        Some("init") => {
            let der = STANDARD.decode(message["encoded_public_key"].as_str().unwrap_or(""))?;
            *KEY.lock().unwrap() = Some(RsaPublicKey::from_public_key_der(&der)?);
            vec![json!({"op": "nonce_proof", "encrypted_nonce": encrypt(&[7; 32])?})]
        }
        Some("nonce_proof") => {
            let der = KEY.lock().unwrap().clone().context("no QR public key")?;
            let der = rsa::pkcs8::EncodePublicKey::to_public_key_der(&der)?;
            let user = format!("{USER_ID}:0:0:test");
            vec![
                json!({"op": "pending_remote_init", "fingerprint": URL_SAFE_NO_PAD.encode(Sha256::digest(der.as_bytes()))}),
                json!({"op": "pending_ticket", "encrypted_user_payload": encrypt(user.as_bytes())?}),
                json!({"op": "pending_login", "ticket": TICKET}),
            ]
        }
        Some("heartbeat") => vec![json!({"op": "heartbeat_ack"})],
        _ => vec![],
    })
}

pub fn login_response() -> Value {
    match encrypt(fake_token().as_bytes()) {
        Ok(token) => json!({"encrypted_token": token}),
        Err(_) => json!({"message": "Unknown ticket", "code": 0}),
    }
}
