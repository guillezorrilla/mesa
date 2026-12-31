//! Private API data at rest: AES-256-GCM with a key per profile and use in the secret store.
use crate::cli::output::Failure;
use crate::shared::{
    formats::base64url,
    keychain, random,
    state::{Change, change_json, read_json},
};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::path::PathBuf;

/// What the key is for. Its name in the secret store, and what a failure calls it.
#[derive(Clone, Copy)]
pub(super) enum Use {
    ImportUndo,
    Jar,
    Secrets,
}

/// What each use calls its key.
pub(crate) const ACCOUNTS: [&str; 3] = ["import-undo", "jar", "secrets"];

pub(crate) fn service(profile: &str) -> String {
    format!("mesa.{profile}.api")
}

/// The keys under profile `to`'s name too, for a rename.
pub(crate) fn copy(from: &str, to: &str) -> Result<(), String> {
    for account in ACCOUNTS {
        if let Some(key) = keychain::answered(keychain::get(&service(from), account))? {
            keychain::answered(keychain::set(&service(to), account, &key))?;
        }
    }
    Ok(())
}

impl Use {
    fn unavailable(self) -> Failure {
        Failure::internal(match self {
            Self::ImportUndo => "Cannot unlock API import undo. Check this profile's secret store.",
            Self::Jar => "Cannot unlock the kept cookies. Check this profile's secret store.",
            Self::Secrets => {
                "Cannot unlock the saved secret values. Check this profile's secret store."
            }
        })
    }

    fn account(self) -> &'static str {
        match self {
            Self::ImportUndo => ACCOUNTS[0],
            Self::Jar => ACCOUNTS[1],
            Self::Secrets => ACCOUNTS[2],
        }
    }

    fn key(self, profile: &str, create: bool) -> Result<LessSafeKey, Failure> {
        let service = service(profile);
        let account = self.account();
        let bytes = match keychain::asked(keychain::get(&service, account))? {
            Some(value) => base64url::decode(&value).ok_or_else(|| self.unavailable())?,
            None if create => {
                let bytes = random::bytes::<32>()?;
                keychain::asked(keychain::set(&service, account, &base64url::encode(&bytes)))?;
                bytes.to_vec()
            }
            None => return Err(self.unavailable()),
        };
        UnboundKey::new(&AES_256_GCM, &bytes)
            .map(LessSafeKey::new)
            .map_err(|_| self.unavailable())
    }

    /// `bound` is authenticated, not kept: `open` needs the same one.
    pub fn seal(self, profile: &str, bound: &[u8], mut bytes: Vec<u8>) -> Result<String, Failure> {
        let nonce = random::bytes::<NONCE_LEN>()?;
        self.key(profile, true)?
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(bound),
                &mut bytes,
            )
            .map_err(|_| self.unavailable())?;
        Ok(base64url::encode(&[&nonce[..], &bytes].concat()))
    }

    pub fn open<T: DeserializeOwned>(
        self,
        profile: &str,
        bound: &[u8],
        sealed: &str,
    ) -> Result<T, Failure> {
        let mut bytes = base64url::decode(sealed).ok_or_else(|| self.unavailable())?;
        let (nonce, body) = bytes
            .split_at_mut_checked(NONCE_LEN)
            .ok_or_else(|| self.unavailable())?;
        let plain = self
            .key(profile, false)?
            .open_in_place(
                Nonce::try_assume_unique_for_key(nonce).map_err(|_| self.unavailable())?,
                Aad::from(bound),
                body,
            )
            .map_err(|_| self.unavailable())?;
        serde_json::from_slice(plain).map_err(|_| self.unavailable())
    }
}

/// One sealed file of a profile.
pub(in crate::api) struct Store {
    pub file: PathBuf,
    pub profile: String,
}

impl Store {
    fn decode<T: Default + DeserializeOwned>(
        &self,
        what: Use,
        stored: Option<&Value>,
    ) -> Result<T, Failure> {
        match stored.map(|v| v["sealed"].as_str()) {
            None => Ok(T::default()),
            Some(Some(sealed)) => what.open(&self.profile, what.account().as_bytes(), sealed),
            Some(None) => Err(what.unavailable()),
        }
    }

    /// What it holds, without asking the secret store when there is no file.
    pub(super) fn read<T: Default + DeserializeOwned>(&self, what: Use) -> Result<T, Failure> {
        let stored = read_json(&self.file).ok_or_else(|| what.unavailable())?;
        self.decode(what, stored.as_ref())
    }

    pub(super) fn change<T: Default + DeserializeOwned + Serialize>(
        &self,
        what: Use,
        act: impl FnOnce(&mut T) -> Result<(), Failure>,
    ) -> Result<T, Failure> {
        change_json(&self.file, |stored| {
            let next = self.decode(what, stored).and_then(|mut held: T| {
                act(&mut held)?;
                let bytes = serde_json::to_vec(&held).map_err(|_| what.unavailable())?;
                let sealed = what.seal(&self.profile, what.account().as_bytes(), bytes)?;
                Ok((json!({"sealed":sealed}), held))
            });
            match next {
                Ok((stored, held)) => Change::Next(stored, held),
                Err(error) => Change::Fail(error),
            }
        })
        .ok_or_else(|| Failure::internal("Cannot update this profile's sealed file. Retry."))?
    }
}
