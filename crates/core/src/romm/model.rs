use serde::{Deserialize, Serialize};

/// A platform as RomM knows it, mapped onto Vitrine's `systems` taxonomy when
/// there is a match. Unknown platforms remain visible with `system_id: None`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RommPlatform {
    pub id: i64,
    pub slug: String,
    pub fs_slug: String,
    pub name: String,
    pub display_name: String,
    pub rom_count: u64,
    pub system_id: Option<String>,
}

/// One title in the remote RomM library.
///
/// `cover_url` points at RomM's public library-resource route; `open_url` is
/// the canonical RomM web page for the title, used by "Open in RomM".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RommGame {
    pub id: i64,
    pub title: String,
    pub sort_title: String,
    pub platform_id: i64,
    pub platform_slug: String,
    pub platform_fs_slug: String,
    pub platform_name: String,
    pub system_id: Option<String>,
    pub description: Option<String>,
    pub cover_url: Option<String>,
    pub cover_small_url: Option<String>,
    pub open_url: String,
    pub size_bytes: u64,
    pub has_file_on_disk: bool,
    pub missing_from_fs: bool,
    pub has_multiple_files: bool,
    pub genres: Vec<String>,
    pub first_release_year: Option<i32>,
    pub user_rating: Option<i32>,
    pub last_played: Option<String>,
}

/// A complete library snapshot, cached locally so the shelf survives offline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RommLibrarySnapshot {
    pub server_url: String,
    pub server_version: Option<String>,
    pub fetched_at: String,
    pub truncated: bool,
    pub platforms: Vec<RommPlatform>,
    pub games: Vec<RommGame>,
}

/// Non-secret connection status for the settings UI. The token itself never
/// crosses this boundary; only whether one is stored in the OS keychain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RommStatus {
    pub configured: bool,
    pub server_url: Option<String>,
    pub has_token: bool,
    pub cached_at: Option<String>,
    pub cached_rom_count: usize,
}

/// Input for saving the connection. An omitted/blank token keeps the existing
/// keychain entry, so the URL can be edited without retyping the secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RommConfigInput {
    pub server_url: String,
    pub token: Option<String>,
}

/// Input for testing a connection before saving it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RommConnectionInput {
    pub server_url: String,
    pub token: Option<String>,
}

/// What a successful connection test learned: server build and library size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RommConnectionTest {
    pub server_version: Option<String>,
    pub rom_count: u64,
}
