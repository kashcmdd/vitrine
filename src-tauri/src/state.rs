//! Application state and OS keychain-backed secret storage.
//!
//! RomM tokens live in the OS keychain (via `keyring`), never in SQLite, logs
//! or repository files. All keyring calls run on a blocking worker thread
//! because the Linux Secret Service binding is synchronous.

use async_trait::async_trait;
use vitrine_core::db::Db;
use vitrine_core::romm::{SecretError, SecretStore};

const KEYCHAIN_SERVICE: &str = "app.vitrine.launcher";

pub struct AppState {
    pub db: Db,
    pub secrets: KeyringSecretStore,
}

impl AppState {
    pub fn new(db: Db) -> Self {
        Self {
            db,
            secrets: KeyringSecretStore::new(),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct KeyringSecretStore;

impl KeyringSecretStore {
    pub const fn new() -> Self {
        Self
    }
}

fn keychain_error(context: &str, error: impl std::fmt::Display) -> SecretError {
    SecretError(format!("{context}: {error}"))
}

#[async_trait]
impl SecretStore for KeyringSecretStore {
    async fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        let account = account.to_owned();
        tokio::task::spawn_blocking(move || {
            let entry = keyring::Entry::new(KEYCHAIN_SERVICE, &account)
                .map_err(|error| keychain_error("keychain is unavailable", error))?;
            match entry.get_password() {
                Ok(secret) => Ok(Some(secret)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(keychain_error("could not read keychain entry", error)),
            }
        })
        .await
        .map_err(|error| keychain_error("keychain task failed", error))?
    }

    async fn set(&self, account: &str, secret: &str) -> Result<(), SecretError> {
        let account = account.to_owned();
        let secret = secret.to_owned();
        tokio::task::spawn_blocking(move || {
            let entry = keyring::Entry::new(KEYCHAIN_SERVICE, &account)
                .map_err(|error| keychain_error("keychain is unavailable", error))?;
            entry
                .set_password(&secret)
                .map_err(|error| keychain_error("could not write keychain entry", error))
        })
        .await
        .map_err(|error| keychain_error("keychain task failed", error))?
    }

    async fn delete(&self, account: &str) -> Result<(), SecretError> {
        let account = account.to_owned();
        tokio::task::spawn_blocking(move || {
            let entry = keyring::Entry::new(KEYCHAIN_SERVICE, &account)
                .map_err(|error| keychain_error("keychain is unavailable", error))?;
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(error) => Err(keychain_error("could not delete keychain entry", error)),
            }
        })
        .await
        .map_err(|error| keychain_error("keychain task failed", error))?
    }
}
