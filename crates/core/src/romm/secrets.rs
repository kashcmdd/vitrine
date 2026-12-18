#[cfg(all(test, feature = "db"))]
use std::collections::HashMap;
#[cfg(all(test, feature = "db"))]
use std::sync::Mutex;

use async_trait::async_trait;
use thiserror::Error;

/// A secret store failure. Messages never contain the secret value.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct SecretError(pub String);

/// Abstraction over the OS keychain so the service can be tested with an
/// in-memory store. Implementations must not log secret values.
#[async_trait]
pub trait SecretStore: Send + Sync {
    async fn get(&self, account: &str) -> Result<Option<String>, SecretError>;
    async fn set(&self, account: &str, secret: &str) -> Result<(), SecretError>;
    async fn delete(&self, account: &str) -> Result<(), SecretError>;
}

/// Test double for the keychain.
#[cfg(all(test, feature = "db"))]
pub(crate) struct MemorySecretStore {
    values: Mutex<HashMap<String, String>>,
}

#[cfg(all(test, feature = "db"))]
impl MemorySecretStore {
    pub(crate) fn new() -> Self {
        Self {
            values: Mutex::new(HashMap::new()),
        }
    }
}

#[cfg(all(test, feature = "db"))]
#[async_trait]
impl SecretStore for MemorySecretStore {
    async fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        Ok(self
            .values
            .lock()
            .expect("secret store lock")
            .get(account)
            .cloned())
    }

    async fn set(&self, account: &str, secret: &str) -> Result<(), SecretError> {
        self.values
            .lock()
            .expect("secret store lock")
            .insert(account.to_owned(), secret.to_owned());
        Ok(())
    }

    async fn delete(&self, account: &str) -> Result<(), SecretError> {
        self.values
            .lock()
            .expect("secret store lock")
            .remove(account);
        Ok(())
    }
}
