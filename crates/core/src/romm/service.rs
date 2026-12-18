//! Database-backed RomM configuration, secret handling and cache.

use super::client::RommClient;
use super::config::{normalize_server_url, RommToken};
use super::error::{Result, RommError};
use super::model::{
    RommConfigInput, RommConnectionInput, RommConnectionTest, RommLibrarySnapshot, RommStatus,
};
use super::secrets::SecretStore;
use crate::db::Db;

pub const SETTING_SERVER_URL: &str = "romm.server_url";
pub const SETTING_LIBRARY_CACHE: &str = "romm.library_cache";
/// Keychain account under the app's service name. The token never goes in SQLite.
pub const SECRET_ACCOUNT: &str = "romm.client_api_token";

/// RomM configuration service shared by Tauri commands and tests.
pub struct RommService<'a, S: SecretStore> {
    db: &'a Db,
    secrets: &'a S,
}

impl<'a, S: SecretStore> RommService<'a, S> {
    pub fn new(db: &'a Db, secrets: &'a S) -> Self {
        Self { db, secrets }
    }

    pub async fn status(&self) -> Result<RommStatus> {
        let server_url = get_setting(self.db, SETTING_SERVER_URL)
            .await
            .map_err(storage_error)?;
        let has_token = self
            .secrets
            .get(SECRET_ACCOUNT)
            .await
            .map_err(secret_error)?
            .is_some_and(|token| !token.trim().is_empty());
        let cached = self.cached_library().await?;

        Ok(RommStatus {
            configured: server_url.is_some() && has_token,
            server_url,
            has_token,
            cached_at: cached.as_ref().map(|c| c.fetched_at.clone()),
            cached_rom_count: cached.as_ref().map_or(0, |c| c.games.len()),
        })
    }

    pub async fn save_config(&self, input: RommConfigInput) -> Result<RommStatus> {
        let server_url = normalize_server_url(&input.server_url)?;
        let new_token = match input
            .token
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            Some(raw) => Some(RommToken::parse(raw)?),
            None => None,
        };
        let existing_url = get_setting(self.db, SETTING_SERVER_URL)
            .await
            .map_err(storage_error)?;
        let has_existing_token = self
            .secrets
            .get(SECRET_ACCOUNT)
            .await
            .map_err(secret_error)?
            .is_some_and(|token| !token.trim().is_empty());

        if new_token.is_none() && !has_existing_token {
            return Err(RommError::InvalidToken(
                "a RomM Client API token is required".into(),
            ));
        }

        if let Some(token) = new_token {
            self.secrets
                .set(SECRET_ACCOUNT, token.expose_secret())
                .await
                .map_err(secret_error)?;
        }
        set_setting(self.db, SETTING_SERVER_URL, &server_url)
            .await
            .map_err(storage_error)?;

        // A cached library belongs to one server; changing servers must not
        // display the old server's collection under the new URL.
        if existing_url.as_deref() != Some(server_url.as_str()) {
            delete_setting(self.db, SETTING_LIBRARY_CACHE)
                .await
                .map_err(storage_error)?;
        }

        self.status().await
    }

    pub async fn disconnect(&self) -> Result<RommStatus> {
        self.secrets
            .delete(SECRET_ACCOUNT)
            .await
            .map_err(secret_error)?;
        delete_setting(self.db, SETTING_SERVER_URL)
            .await
            .map_err(storage_error)?;
        delete_setting(self.db, SETTING_LIBRARY_CACHE)
            .await
            .map_err(storage_error)?;
        self.status().await
    }

    /// Tests a server/token pair from the form before saving. A blank token
    /// falls back to the stored keychain entry so an edited URL can be checked.
    pub async fn test_connection(&self, input: RommConnectionInput) -> Result<RommConnectionTest> {
        let server_url = normalize_server_url(&input.server_url)?;
        let token = match input
            .token
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            Some(raw) => RommToken::parse(raw)?,
            None => self.load_token().await?,
        };
        let client = RommClient::new(server_url, token)?;
        client.test_connection().await
    }

    /// Fetches a fresh snapshot from RomM and replaces the local cache. On
    /// failure the previous cache is left untouched so the shelf can stay usable
    /// offline.
    pub async fn sync_library(&self) -> Result<RommLibrarySnapshot> {
        let server_url = get_setting(self.db, SETTING_SERVER_URL)
            .await
            .map_err(storage_error)?
            .ok_or_else(|| RommError::InvalidConfig("connect a RomM server first".into()))?;
        let token = self.load_token().await?;
        let client = RommClient::new(server_url, token)?;
        let snapshot = client.fetch_library().await?;
        write_cache(self.db, &snapshot).await?;
        Ok(snapshot)
    }

    pub async fn cached_library(&self) -> Result<Option<RommLibrarySnapshot>> {
        let raw = get_setting(self.db, SETTING_LIBRARY_CACHE)
            .await
            .map_err(storage_error)?;
        let Some(raw) = raw else {
            return Ok(None);
        };
        match serde_json::from_str::<RommLibrarySnapshot>(&raw) {
            Ok(snapshot) => Ok(Some(snapshot)),
            Err(_) => {
                tracing::warn!("ignoring unreadable cached RomM library");
                Ok(None)
            }
        }
    }

    async fn load_token(&self) -> Result<RommToken> {
        let raw = self
            .secrets
            .get(SECRET_ACCOUNT)
            .await
            .map_err(secret_error)?
            .filter(|token| !token.trim().is_empty())
            .ok_or_else(|| {
                RommError::InvalidToken("connect a RomM Client API token first".into())
            })?;
        RommToken::parse(&raw)
    }
}

async fn write_cache(db: &Db, snapshot: &RommLibrarySnapshot) -> Result<()> {
    let encoded = serde_json::to_string(snapshot)
        .map_err(|error| RommError::Storage(format!("could not encode RomM cache: {error}")))?;
    set_setting(db, SETTING_LIBRARY_CACHE, &encoded)
        .await
        .map_err(storage_error)
}

async fn get_setting(db: &Db, key: &str) -> std::result::Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar("select value from settings where key = ?")
        .bind(key)
        .fetch_optional(db.reader())
        .await
}

async fn set_setting(db: &Db, key: &str, value: &str) -> std::result::Result<(), sqlx::Error> {
    sqlx::query(
        "insert into settings (key, value, updated_at)
         values (?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         on conflict(key) do update set
             value = excluded.value,
             updated_at = excluded.updated_at",
    )
    .bind(key)
    .bind(value)
    .execute(db.writer())
    .await?;
    Ok(())
}

async fn delete_setting(db: &Db, key: &str) -> std::result::Result<(), sqlx::Error> {
    sqlx::query("delete from settings where key = ?")
        .bind(key)
        .execute(db.writer())
        .await?;
    Ok(())
}

fn storage_error(error: sqlx::Error) -> RommError {
    RommError::Storage(error.to_string())
}

fn secret_error(error: super::secrets::SecretError) -> RommError {
    RommError::Secret(error.to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;
    use crate::romm::secrets::MemorySecretStore;

    const HEARTBEAT: &str = r#"{"SYSTEM":{"VERSION":"5.4.1","SHOW_SETUP_WIZARD":false}}"#;
    const PLATFORMS: &str = r#"[{"id":7,"slug":"ps2","fs_slug":"ps2","name":"PlayStation 2","display_name":"PlayStation 2","rom_count":1}]"#;
    const ROMS: &str = r#"{"items":[{"id":1,"name":"Ico","platform_id":7,"platform_slug":"ps2","platform_fs_slug":"ps2","platform_display_name":"PlayStation 2","path_cover_large":"roms/ps2/1/cover/big.webp","has_file_on_disk":true}],"total":1,"limit":100,"offset":0}"#;

    async fn start_toggleable_mock() -> (String, Arc<AtomicBool>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let offline = Arc::new(AtomicBool::new(false));
        let offline_flag = Arc::clone(&offline);

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let offline = Arc::clone(&offline_flag);
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let mut request = Vec::new();
                    loop {
                        let Ok(n) = socket.read(&mut buf).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        request.extend_from_slice(&buf[..n]);
                        if request.windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    let text = String::from_utf8_lossy(&request);
                    let path = text
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("/");
                    let (status, body) = if offline.load(Ordering::SeqCst) {
                        (503, r#"{"detail":"server is down"}"#.to_owned())
                    } else if path == "/api/heartbeat" {
                        (200, HEARTBEAT.to_owned())
                    } else if path == "/api/platforms" {
                        (200, PLATFORMS.to_owned())
                    } else if path.starts_with("/api/roms") {
                        (200, ROMS.to_owned())
                    } else {
                        (404, r#"{"detail":"not found"}"#.to_owned())
                    };
                    let response = format!(
                        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = socket.write_all(response.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });

        (format!("http://{addr}"), offline)
    }

    fn input(url: &str, token: Option<&str>) -> RommConfigInput {
        RommConfigInput {
            server_url: url.to_owned(),
            token: token.map(str::to_owned),
        }
    }

    #[tokio::test]
    async fn config_requires_token_stores_it_in_keychain_and_clears_cache_on_server_change() {
        let db = Db::open_in_memory().await.unwrap();
        let secrets = MemorySecretStore::new();
        let service = RommService::new(&db, &secrets);

        let error = service
            .save_config(input("https://romm.example.com", None))
            .await
            .unwrap_err();
        assert!(matches!(error, RommError::InvalidToken(_)));

        let status = service
            .save_config(input(
                "https://romm.example.com/api/",
                Some("rmm_secret_token"),
            ))
            .await
            .unwrap();
        assert!(status.configured);
        assert_eq!(
            status.server_url.as_deref(),
            Some("https://romm.example.com")
        );
        assert!(status.has_token);
        assert_eq!(
            secrets.get(SECRET_ACCOUNT).await.unwrap().as_deref(),
            Some("rmm_secret_token")
        );

        // Token is in the keychain, never in SQLite.
        let values: Vec<String> = sqlx::query_scalar("select value from settings")
            .fetch_all(db.reader())
            .await
            .unwrap();
        assert!(values.iter().all(|v| !v.contains("rmm_secret_token")));

        // Seed a library cache, edit URL without retyping token: token kept, cache cleared.
        let snapshot = RommLibrarySnapshot {
            server_url: "https://romm.example.com".into(),
            server_version: Some("5.4.1".into()),
            fetched_at: "2026-12-18T00:00:00.000Z".into(),
            truncated: false,
            platforms: Vec::new(),
            games: Vec::new(),
        };
        write_cache(&db, &snapshot).await.unwrap();

        let status = service
            .save_config(input("https://romm.example.com", None))
            .await
            .unwrap();
        assert_eq!(status.cached_rom_count, 0);
        assert!(status.cached_at.is_some());

        let status = service
            .save_config(input("https://new-romm.example.com", None))
            .await
            .unwrap();
        assert_eq!(
            status.server_url.as_deref(),
            Some("https://new-romm.example.com")
        );
        assert!(status.cached_at.is_none());
        assert_eq!(
            secrets.get(SECRET_ACCOUNT).await.unwrap().as_deref(),
            Some("rmm_secret_token")
        );

        let status = service.disconnect().await.unwrap();
        assert!(!status.configured);
        assert!(!status.has_token);
        assert_eq!(secrets.get(SECRET_ACCOUNT).await.unwrap(), None);
        assert_eq!(service.cached_library().await.unwrap(), None);
    }

    #[tokio::test]
    async fn sync_caches_library_and_a_failed_refresh_keeps_the_last_snapshot() {
        let (base, offline) = start_toggleable_mock().await;
        let db = Db::open_in_memory().await.unwrap();
        let secrets = MemorySecretStore::new();
        let service = RommService::new(&db, &secrets);

        service
            .save_config(input(&base, Some("rmm_live_token")))
            .await
            .unwrap();

        let test = service
            .test_connection(RommConnectionInput {
                server_url: base.clone(),
                token: None,
            })
            .await
            .unwrap();
        assert_eq!(test.rom_count, 1);
        assert_eq!(test.server_version.as_deref(), Some("5.4.1"));

        let snapshot = service.sync_library().await.unwrap();
        assert_eq!(snapshot.games.len(), 1);
        assert_eq!(snapshot.games[0].title, "Ico");
        assert_eq!(snapshot.games[0].system_id.as_deref(), Some("ps2"));
        let cached = service.cached_library().await.unwrap().unwrap();
        assert_eq!(cached, snapshot);

        let status = service.status().await.unwrap();
        assert_eq!(status.cached_rom_count, 1);
        assert!(status.cached_at.is_some());

        offline.store(true, Ordering::SeqCst);
        let error = service.sync_library().await.unwrap_err();
        assert!(matches!(error, RommError::Server { status: 503, .. }));

        // The failed refresh did not wipe the local cache.
        let still_cached = service.cached_library().await.unwrap().unwrap();
        assert_eq!(still_cached, snapshot);
    }

    #[tokio::test]
    async fn sync_without_configuration_is_rejected_clearly() {
        let db = Db::open_in_memory().await.unwrap();
        let secrets = MemorySecretStore::new();
        let service = RommService::new(&db, &secrets);
        let error = service.sync_library().await.unwrap_err();
        assert!(matches!(error, RommError::InvalidConfig(_)));
    }
}
