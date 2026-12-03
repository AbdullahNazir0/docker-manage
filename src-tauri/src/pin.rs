use crate::error::{AppError, AppResult};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rand::rngs::OsRng;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinRecord {
    pub hash: String,
    pub created_at: String,
    pub updated_at: String,
}

pub fn validate_pin(pin: &str) -> AppResult<()> {
    if pin.len() != 6 || !pin.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::from("PIN must be exactly 6 digits"));
    }
    Ok(())
}

pub fn hash_pin(pin: &str) -> AppResult<String> {
    validate_pin(pin)?;
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let hash = argon2
        .hash_password(pin.as_bytes(), &salt)
        .map_err(|e| AppError::from(format!("Failed to hash PIN: {e}")))?
        .to_string();
    Ok(hash)
}

pub fn verify_pin(pin: &str, encoded: &str) -> AppResult<bool> {
    validate_pin(pin)?;
    let parsed = PasswordHash::new(encoded)
        .map_err(|e| AppError::from(format!("Stored PIN is corrupt: {e}")))?;
    Ok(Argon2::default()
        .verify_password(pin.as_bytes(), &parsed)
        .is_ok())
}

pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339()
}
