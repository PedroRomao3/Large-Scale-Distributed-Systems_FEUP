use sha2::{Sha256, Digest};
use uuid::Uuid;

pub fn generate_unique_id() -> String {
    Uuid::new_v4().to_string()
}

/// Hash a given key to a 32-bit unsigned integer.
pub fn hash_key(key: &str) -> u32 {
    let mut hasher = Sha256::new();
    hasher.update(key);
    let result = hasher.finalize();
    let hash = u32::from_be_bytes(result[0..4].try_into().unwrap());
    hash
}