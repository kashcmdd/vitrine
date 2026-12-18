use std::time::Duration;

use serde::de::DeserializeOwned;

use super::config::{normalize_server_url, RommToken};
use super::error::{Result, RommError};
use super::map::{map_platform, map_rom, HeartbeatResponse, PlatformItem, RomListPage};
use super::model::{RommConnectionTest, RommGame, RommLibrarySnapshot, RommPlatform};

const USER_AGENT: &str = concat!("Vitrine/", env!("CARGO_PKG_VERSION"), " (RomM provider)");
const PAGE_SIZE: u64 = 100;
const MAX_PAGES: usize = 200;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// HTTP client for one configured RomM server.
///
/// Deliberately has no `Debug` implementation so the bearer token cannot be
/// printed by accident. Tokens are only placed in the `Authorization` header,
/// never in query strings or error messages.
pub struct RommClient {
    http: reqwest::Client,
    base_url: String,
    token: RommToken,
}

impl RommClient {
    pub fn new(server_url: impl AsRef<str>, token: RommToken) -> Result<Self> {
        Self::with_timeout(server_url, token, REQUEST_TIMEOUT)
    }

    fn with_timeout(
        server_url: impl AsRef<str>,
        token: RommToken,
        timeout: Duration,
    ) -> Result<Self> {
        let base_url = normalize_server_url(server_url.as_ref())?;
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(CONNECT_TIMEOUT.min(timeout))
            .user_agent(USER_AGENT)
            .build()
            .map_err(map_reqwest_error)?;
        Ok(Self {
            http,
            base_url,
            token,
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Lightweight authenticated check used by the settings form.
    pub async fn test_connection(&self) -> Result<RommConnectionTest> {
        let heartbeat = self.heartbeat().await?;
        if heartbeat.show_setup_wizard() {
            return Err(RommError::SetupRequired);
        }
        let page: RomListPage = self
            .get_json(
                "/api/roms",
                &[
                    ("limit".to_owned(), "1".to_owned()),
                    ("offset".to_owned(), "0".to_owned()),
                ],
            )
            .await?;
        Ok(RommConnectionTest {
            server_version: heartbeat.version(),
            rom_count: page.total.unwrap_or(page.items.len() as u64),
        })
    }

    /// Fetches all platforms and every page of ROM metadata into one snapshot.
    ///
    /// Only metadata and artwork URLs are fetched. This client never requests
    /// ROM files or firmware content.
    pub async fn fetch_library(&self) -> Result<RommLibrarySnapshot> {
        let heartbeat = self.heartbeat().await?;
        let server_version = heartbeat.version();
        if heartbeat.show_setup_wizard() {
            return Err(RommError::SetupRequired);
        }

        let raw_platforms: Vec<PlatformItem> = self.get_json("/api/platforms", &[]).await?;
        let platforms: Vec<RommPlatform> = raw_platforms.iter().map(map_platform).collect();

        let mut games: Vec<RommGame> = Vec::new();
        let mut offset: u64 = 0;
        let mut total: Option<u64> = None;
        let mut truncated = false;
        let mut pages = 0usize;

        loop {
            if pages >= MAX_PAGES {
                truncated = true;
                break;
            }
            let page: RomListPage = self
                .get_json(
                    "/api/roms",
                    &[
                        ("limit".to_owned(), PAGE_SIZE.to_string()),
                        ("offset".to_owned(), offset.to_string()),
                    ],
                )
                .await?;
            pages += 1;

            if page.items.is_empty() {
                break;
            }
            let count = page.items.len() as u64;
            if page.total.is_some() {
                total = page.total;
            }
            for raw in &page.items {
                if let Some(game) = map_rom(raw, &self.base_url, &platforms) {
                    games.push(game);
                }
            }
            offset += count;

            match total {
                Some(t) if offset >= t => break,
                None if count < PAGE_SIZE => break,
                _ => {}
            }
        }

        games.sort_by(|a, b| {
            a.sort_title
                .cmp(&b.sort_title)
                .then_with(|| a.id.cmp(&b.id))
        });

        Ok(RommLibrarySnapshot {
            server_url: self.base_url.clone(),
            server_version,
            fetched_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            truncated,
            platforms,
            games,
        })
    }

    async fn heartbeat(&self) -> Result<HeartbeatResponse> {
        self.get_json("/api/heartbeat", &[]).await
    }

    async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(String, String)],
    ) -> Result<T> {
        let url = format!("{}{}", self.base_url, path);
        let response = self
            .http
            .get(url)
            .bearer_auth(self.token.expose_secret())
            .query(query)
            .send()
            .await
            .map_err(map_reqwest_error)?;

        if !response.status().is_success() {
            return Err(response_error(response).await);
        }

        let bytes = response.bytes().await.map_err(map_reqwest_error)?;
        serde_json::from_slice(&bytes)
            .map_err(|error| RommError::InvalidResponse(sanitize_message(&error.to_string(), 200)))
    }
}

fn map_reqwest_error(error: reqwest::Error) -> RommError {
    let timed_out = error.is_timeout();
    let failed_to_send = error.is_connect() || error.is_request();
    if timed_out {
        return RommError::Timeout;
    }
    let message = sanitize_message(&error.without_url().to_string(), 200);
    if failed_to_send {
        RommError::Unreachable(if message.is_empty() {
            "connection failed".into()
        } else {
            message
        })
    } else {
        RommError::InvalidResponse(if message.is_empty() {
            "request failed".into()
        } else {
            message
        })
    }
}

async fn response_error(response: reqwest::Response) -> RommError {
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    let body = response.text().await.unwrap_or_default();

    match status {
        401 => RommError::Unauthorized,
        403 => RommError::Forbidden,
        429 => RommError::RateLimited {
            retry_after_seconds: retry_after,
        },
        _ => RommError::Server {
            status,
            message: error_detail(&body, status),
        },
    }
}

fn error_detail(body: &str, status: u16) -> String {
    let from_json = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| value.get("detail").cloned())
        .and_then(|detail| match detail {
            serde_json::Value::String(text) => Some(text),
            serde_json::Value::Array(_) | serde_json::Value::Object(_) => Some(detail.to_string()),
            _ => None,
        });

    let message = sanitize_message(from_json.as_deref().unwrap_or(body), 200);
    if message.is_empty() {
        reqwest::StatusCode::from_u16(status)
            .ok()
            .and_then(|code| code.canonical_reason())
            .unwrap_or("request failed")
            .to_owned()
    } else {
        message
    }
}

fn sanitize_message(raw: &str, max_chars: usize) -> String {
    let collapsed = raw
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>();
    let mut out = String::new();
    for word in collapsed.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    let mut chars: Vec<char> = out.chars().collect();
    if chars.len() > max_chars {
        chars.truncate(max_chars);
        let mut truncated: String = chars.into_iter().collect();
        truncated.push_str("...");
        truncated
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    #[derive(Debug, Clone)]
    struct SeenRequest {
        path: String,
        authorization: Option<String>,
    }

    struct MockReply {
        status: u16,
        body: String,
        content_type: &'static str,
        headers: Vec<(&'static str, &'static str)>,
    }

    impl MockReply {
        fn json(status: u16, body: impl Into<String>) -> Self {
            Self {
                status,
                body: body.into(),
                content_type: "application/json",
                headers: Vec::new(),
            }
        }

        fn header(mut self, name: &'static str, value: &'static str) -> Self {
            self.headers.push((name, value));
            self
        }
    }

    async fn start_mock(
        handler: impl Fn(&str) -> MockReply + Send + Sync + 'static,
    ) -> (String, Arc<Mutex<Vec<SeenRequest>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let seen_clone = Arc::clone(&seen);
        let handler = Arc::new(handler);

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let handler = Arc::clone(&handler);
                let seen = Arc::clone(&seen_clone);
                tokio::spawn(async move {
                    let mut buffer = Vec::new();
                    let mut chunk = [0u8; 2048];
                    loop {
                        let Ok(n) = socket.read(&mut chunk).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        buffer.extend_from_slice(&chunk[..n]);
                        if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    let text = String::from_utf8_lossy(&buffer);
                    let mut lines = text.split("\r\n");
                    let first = lines.next().unwrap_or_default();
                    let path = first.split_whitespace().nth(1).unwrap_or("/").to_owned();
                    let mut authorization = None;
                    for line in lines {
                        if let Some((name, value)) = line.split_once(':') {
                            if name.eq_ignore_ascii_case("authorization") {
                                authorization = Some(value.trim().to_owned());
                            }
                        }
                    }
                    seen.lock().expect("seen lock").push(SeenRequest {
                        path: path.clone(),
                        authorization,
                    });

                    let reply = handler(&path);
                    let reason = match reply.status {
                        200 => "OK",
                        401 => "Unauthorized",
                        403 => "Forbidden",
                        429 => "Too Many Requests",
                        500 => "Internal Server Error",
                        _ => "Response",
                    };
                    let mut head = format!(
                        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                        reply.status,
                        reason,
                        reply.content_type,
                        reply.body.len()
                    );
                    for (name, value) in reply.headers {
                        head.push_str(&format!("{name}: {value}\r\n"));
                    }
                    head.push_str("\r\n");
                    let _ = socket.write_all(head.as_bytes()).await;
                    let _ = socket.write_all(reply.body.as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });

        (format!("http://{addr}"), seen)
    }

    fn token() -> RommToken {
        RommToken::parse("rmm_test_token_123").unwrap()
    }

    fn rom_json(id: i64, name: &str, platform_id: i64, platform: &str) -> String {
        format!(
            r#"{{
                "id": {id},
                "name": "{name}",
                "fs_name": "{name}.chd",
                "fs_name_no_ext": "{name}",
                "platform_id": {platform_id},
                "platform_slug": "{platform}",
                "platform_fs_slug": "{platform}",
                "platform_display_name": "PlayStation 2",
                "summary": "A description.",
                "fs_size_bytes": 2048,
                "path_cover_small": "roms/ps2/{id}/cover/small.webp",
                "path_cover_large": "roms/ps2/{id}/cover/big.webp",
                "url_cover": null,
                "has_file_on_disk": true,
                "missing_from_fs": false,
                "has_multiple_files": false,
                "metadatum": {{"genres": ["Action"], "first_release_date": 1065576000}},
                "rom_user": {{"rating": 8, "last_played": null}}
            }}"#
        )
    }

    const PLATFORMS: &str = r#"[{"id":7,"slug":"ps2","fs_slug":"ps2","name":"PlayStation 2","display_name":"PlayStation 2","rom_count":3}]"#;
    const HEARTBEAT_OK: &str =
        r#"{"SYSTEM":{"VERSION":"5.4.1","SHOW_SETUP_WIZARD":false},"FILESYSTEM":{}}"#;

    #[tokio::test]
    async fn fetches_paginated_library_with_auth_and_maps_entries() {
        let (base, seen) = start_mock(|path| match path {
            "/api/heartbeat" => MockReply::json(200, HEARTBEAT_OK),
            "/api/platforms" => MockReply::json(200, PLATFORMS),
            p if p.starts_with("/api/roms") && p.contains("offset=0") => MockReply::json(
                200,
                format!(
                    r#"{{"items":[{} , {}],"total":3,"limit":100,"offset":0}}"#,
                    rom_json(2, "Ico", 7, "ps2"),
                    rom_json(1, "Shadow of the Colossus", 7, "ps2")
                ),
            ),
            p if p.starts_with("/api/roms") && p.contains("offset=2") => MockReply::json(
                200,
                format!(
                    r#"{{"items":[{}],"total":3,"limit":100,"offset":2}}"#,
                    rom_json(3, "Katamari Damacy", 7, "ps2")
                ),
            ),
            _ => MockReply::json(404, r#"{"detail":"unexpected path"}"#),
        })
        .await;

        let client = RommClient::new(&base, token()).unwrap();
        let snapshot = client.fetch_library().await.unwrap();

        assert_eq!(snapshot.server_url, base);
        assert_eq!(snapshot.server_version.as_deref(), Some("5.4.1"));
        assert!(!snapshot.truncated);
        assert_eq!(snapshot.platforms.len(), 1);
        assert_eq!(snapshot.platforms[0].system_id.as_deref(), Some("ps2"));
        assert_eq!(
            snapshot
                .games
                .iter()
                .map(|g| g.title.as_str())
                .collect::<Vec<_>>(),
            vec!["Ico", "Katamari Damacy", "Shadow of the Colossus"]
        );
        let first = &snapshot.games[0];
        assert_eq!(first.system_id.as_deref(), Some("ps2"));
        assert_eq!(first.open_url, format!("{base}/rom/2"));
        assert_eq!(
            first.cover_url.as_deref(),
            Some(format!("{base}/assets/romm/resources/roms/ps2/2/cover/big.webp").as_str())
        );
        assert_eq!(first.genres, vec!["Action"]);
        assert_eq!(first.user_rating, Some(8));

        let requests = seen.lock().unwrap();
        assert_eq!(requests.len(), 4);
        assert!(requests
            .iter()
            .all(|r| { r.authorization.as_deref() == Some("Bearer rmm_test_token_123") }));
        assert!(requests.iter().any(|r| r.path.contains("offset=0")));
        assert!(requests.iter().any(|r| r.path.contains("offset=2")));
    }

    #[tokio::test]
    async fn connection_test_reports_version_and_count() {
        let (base, _seen) = start_mock(|path| match path {
            "/api/heartbeat" => MockReply::json(200, HEARTBEAT_OK),
            p if p.starts_with("/api/roms") => {
                MockReply::json(200, r#"{"items":[],"total":42,"limit":1,"offset":0}"#)
            }
            _ => MockReply::json(404, "{}"),
        })
        .await;

        let client = RommClient::new(&base, token()).unwrap();
        let result = client.test_connection().await.unwrap();
        assert_eq!(result.server_version.as_deref(), Some("5.4.1"));
        assert_eq!(result.rom_count, 42);
    }

    #[tokio::test]
    async fn setup_wizard_is_reported_before_any_library_fetch() {
        let (base, seen) = start_mock(|path| match path {
            "/api/heartbeat" => MockReply::json(
                200,
                r#"{"SYSTEM":{"VERSION":"5.4.1","SHOW_SETUP_WIZARD":true}}"#,
            ),
            _ => MockReply::json(500, "should not be requested"),
        })
        .await;

        let client = RommClient::new(&base, token()).unwrap();
        let error = client.fetch_library().await.unwrap_err();
        assert_eq!(error, RommError::SetupRequired);
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn unauthorized_and_forbidden_are_distinct_and_never_leak_token() {
        let (base, _seen) = start_mock(|path| {
            if path == "/api/heartbeat" {
                MockReply::json(200, HEARTBEAT_OK)
            } else {
                MockReply::json(401, r#"{"detail":"Invalid token rmm_test_token_123"}"#)
            }
        })
        .await;
        let client = RommClient::new(&base, token()).unwrap();
        let error = client.test_connection().await.unwrap_err();
        assert_eq!(error, RommError::Unauthorized);
        assert!(!error.to_string().contains("rmm_test_token_123"));

        let (base, _seen) = start_mock(|path| {
            if path == "/api/heartbeat" {
                MockReply::json(200, HEARTBEAT_OK)
            } else {
                MockReply::json(403, r#"{"detail":"Missing scope"}"#)
            }
        })
        .await;
        let client = RommClient::new(&base, token()).unwrap();
        let error = client.test_connection().await.unwrap_err();
        assert_eq!(error, RommError::Forbidden);
    }

    #[tokio::test]
    async fn rate_limit_carries_retry_after() {
        let (base, _seen) = start_mock(|_path| {
            MockReply::json(429, r#"{"detail":"slow down"}"#).header("Retry-After", "30")
        })
        .await;
        let client = RommClient::new(&base, token()).unwrap();
        let error = client.fetch_library().await.unwrap_err();
        assert_eq!(
            error,
            RommError::RateLimited {
                retry_after_seconds: Some(30)
            }
        );
    }

    #[tokio::test]
    async fn server_errors_are_sanitized_and_bounded() {
        let detail = format!("boom\n{}", "x".repeat(400));
        let body = serde_json::json!({ "detail": detail }).to_string();
        let (base, _seen) = start_mock(move |_path| MockReply::json(500, body.clone())).await;
        let client = RommClient::new(&base, token()).unwrap();
        let error = client.fetch_library().await.unwrap_err();
        match error {
            RommError::Server { status, message } => {
                assert_eq!(status, 500);
                assert!(!message.contains('\n'));
                assert!(
                    message.chars().count() <= 203,
                    "message was {}",
                    message.len()
                );
                assert!(message.starts_with("boom x"));
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[tokio::test]
    async fn invalid_json_maps_to_invalid_response() {
        let (base, _seen) = start_mock(|_path| MockReply {
            status: 200,
            body: "not json".into(),
            content_type: "application/json",
            headers: Vec::new(),
        })
        .await;
        let client = RommClient::new(&base, token()).unwrap();
        let error = client.fetch_library().await.unwrap_err();
        assert!(matches!(error, RommError::InvalidResponse(_)));
    }

    #[tokio::test]
    async fn unreachable_server_maps_to_unreachable() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);

        let client = RommClient::new(format!("http://{addr}"), token()).unwrap();
        let error = client.fetch_library().await.unwrap_err();
        assert!(matches!(error, RommError::Unreachable(_)), "{error:?}");
    }

    #[tokio::test]
    async fn slow_server_maps_to_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((_socket, _)) = listener.accept().await {
                tokio::time::sleep(Duration::from_millis(300)).await;
            }
        });

        let client =
            RommClient::with_timeout(format!("http://{addr}"), token(), Duration::from_millis(40))
                .unwrap();
        let error = client.fetch_library().await.unwrap_err();
        assert_eq!(error, RommError::Timeout);
    }
}
