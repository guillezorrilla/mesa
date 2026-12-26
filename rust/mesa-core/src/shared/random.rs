//! Random bytes for keys and one-time values.

use ring::rand::{SecureRandom, SystemRandom};

use crate::cli::output::Failure;

pub fn bytes<const N: usize>() -> Result<[u8; N], Failure> {
    let mut bytes = [0u8; N];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| Failure::internal("this Mac gave no random bytes"))?;
    Ok(bytes)
}
