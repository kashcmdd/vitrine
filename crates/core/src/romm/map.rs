use chrono::Datelike;
use reqwest::Url;
use serde::Deserialize;

use super::model::{RommGame, RommPlatform};

#[derive(Debug, Deserialize)]
pub(crate) struct HeartbeatResponse {
    #[serde(rename = "SYSTEM")]
    pub system: Option<HeartbeatSystem>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct HeartbeatSystem {
    #[serde(rename = "VERSION")]
    pub version: Option<String>,
    #[serde(rename = "SHOW_SETUP_WIZARD")]
    pub show_setup_wizard: Option<bool>,
}

impl HeartbeatResponse {
    pub(crate) fn version(&self) -> Option<String> {
        self.system
            .as_ref()
            .and_then(|s| s.version.as_deref())
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
    }

    pub(crate) fn show_setup_wizard(&self) -> bool {
        self.system
            .as_ref()
            .and_then(|s| s.show_setup_wizard)
            .unwrap_or(false)
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct PlatformItem {
    pub id: i64,
    pub slug: Option<String>,
    pub fs_slug: Option<String>,
    pub name: Option<String>,
    pub display_name: Option<String>,
    pub rom_count: Option<u64>,
    pub custom_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RomListPage {
    #[serde(default)]
    pub items: Vec<RomItem>,
    pub total: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RomItem {
    pub id: i64,
    pub name: Option<String>,
    pub fs_name: Option<String>,
    pub fs_name_no_ext: Option<String>,
    pub platform_id: Option<i64>,
    pub platform_slug: Option<String>,
    pub platform_fs_slug: Option<String>,
    pub platform_display_name: Option<String>,
    pub platform_custom_name: Option<String>,
    pub summary: Option<String>,
    pub fs_size_bytes: Option<u64>,
    pub path_cover_small: Option<String>,
    pub path_cover_large: Option<String>,
    pub url_cover: Option<String>,
    #[serde(default)]
    pub has_file_on_disk: bool,
    #[serde(default)]
    pub missing_from_fs: bool,
    #[serde(default)]
    pub has_multiple_files: bool,
    pub metadatum: Option<RomMetadatum>,
    pub rom_user: Option<RomUser>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RomMetadatum {
    #[serde(default)]
    pub genres: Vec<String>,
    pub first_release_date: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RomUser {
    pub rating: Option<i32>,
    pub last_played: Option<String>,
}

fn clean(value: Option<&String>) -> Option<&str> {
    value
        .map(String::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
}

fn normalized_key(value: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true;
    for c in value.trim().to_ascii_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// Maps a RomM platform identifier/name onto a seeded Vitrine `systems.id`.
///
/// RomM exposes several identifiers (slug, fs_slug, display name); any of them
/// can match. Unknown platforms return `None` and remain visible in the remote
/// library with fallback geometry.
pub fn system_id_for_platform(
    slug: &str,
    fs_slug: &str,
    display_name: &str,
) -> Option<&'static str> {
    [slug, fs_slug, display_name]
        .into_iter()
        .map(normalized_key)
        .find_map(|key| match key.as_str() {
            "ps2" | "playstation-2" | "sony-playstation-2" | "playstation2" => Some("ps2"),
            "psx" | "ps1" | "playstation" | "sony-playstation" | "playstation-1" => Some("ps1"),
            "gc" | "ngc" | "gamecube" | "nintendo-gamecube" | "nintendo-game-cube" => {
                Some("gamecube")
            }
            "snes"
            | "super-nintendo"
            | "super-nintendo-entertainment-system"
            | "super-famicom"
            | "sfc" => Some("snes"),
            "gba" | "game-boy-advance" | "gameboy-advance" | "nintendo-game-boy-advance" => {
                Some("gba")
            }
            "switch" | "ns" | "nsw" | "nintendo-switch" => Some("switch"),
            "n64" | "nintendo-64" => Some("n64"),
            "nes" | "famicom" | "nintendo-entertainment-system" => Some("nes"),
            "genesis" | "md" | "megadrive" | "mega-drive" | "sega-genesis" | "sega-mega-drive" => {
                Some("genesis")
            }
            "dc" | "dreamcast" | "sega-dreamcast" => Some("dreamcast"),
            "gb" | "gameboy" | "game-boy" | "nintendo-game-boy" => Some("gb"),
            "gbc" | "gameboy-color" | "game-boy-color" | "nintendo-game-boy-color" => {
                Some("gba_v2")
            }
            "psp" | "playstation-portable" | "sony-psp" => Some("psp"),
            "nds" | "ds" | "nintendo-ds" => Some("nds"),
            "wii" | "nintendo-wii" => Some("wii"),
            "saturn" | "sega-saturn" => Some("saturn"),
            _ => None,
        })
}

/// Builds the URL RomM serves library resources from. Segments are encoded by
/// `Url`, so spaces and non-ASCII file names in a path are safe.
pub(crate) fn resource_url(base_url: &str, path: &str) -> Option<String> {
    let trimmed = path.trim().trim_start_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let mut url = Url::parse(base_url).ok()?;
    {
        let mut segments = url.path_segments_mut().ok()?;
        segments.pop_if_empty();
        segments.push("assets");
        segments.push("romm");
        segments.push("resources");
        for part in trimmed.split('/') {
            if part.is_empty() || part == "." || part == ".." {
                continue;
            }
            segments.push(part);
        }
    }
    Some(url.to_string())
}

fn safe_external_url(value: Option<&String>) -> Option<String> {
    let raw = clean(value)?;
    let url = Url::parse(raw).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    Some(url.to_string())
}

pub(crate) fn map_platform(raw: &PlatformItem) -> RommPlatform {
    let slug = clean(raw.slug.as_ref())
        .or_else(|| clean(raw.fs_slug.as_ref()))
        .unwrap_or_default()
        .to_owned();
    let fs_slug = clean(raw.fs_slug.as_ref())
        .or_else(|| clean(raw.slug.as_ref()))
        .unwrap_or_default()
        .to_owned();
    let name = clean(raw.name.as_ref())
        .or_else(|| clean(raw.custom_name.as_ref()))
        .or_else(|| clean(raw.display_name.as_ref()))
        .unwrap_or(&slug)
        .to_owned();
    let display_name = clean(raw.display_name.as_ref())
        .or_else(|| clean(raw.custom_name.as_ref()))
        .or_else(|| clean(raw.name.as_ref()))
        .unwrap_or(&name)
        .to_owned();
    let system_id = system_id_for_platform(&slug, &fs_slug, &display_name).map(str::to_owned);

    RommPlatform {
        id: raw.id,
        slug,
        fs_slug,
        name,
        display_name,
        rom_count: raw.rom_count.unwrap_or(0),
        system_id,
    }
}

pub(crate) fn map_rom(
    raw: &RomItem,
    base_url: &str,
    platforms: &[RommPlatform],
) -> Option<RommGame> {
    if raw.id <= 0 {
        return None;
    }

    let title = clean(raw.name.as_ref())
        .or_else(|| clean(raw.fs_name_no_ext.as_ref()))
        .or_else(|| clean(raw.fs_name.as_ref()))
        .map(str::to_owned)
        .unwrap_or_else(|| format!("ROM {}", raw.id));
    let platform_id = raw.platform_id.unwrap_or(0);
    let known_platform = platforms.iter().find(|p| p.id == platform_id);

    let platform_slug = clean(raw.platform_slug.as_ref())
        .map(str::to_owned)
        .or_else(|| known_platform.map(|p| p.slug.clone()))
        .unwrap_or_default();
    let platform_fs_slug = clean(raw.platform_fs_slug.as_ref())
        .map(str::to_owned)
        .or_else(|| known_platform.map(|p| p.fs_slug.clone()))
        .unwrap_or_default();
    let platform_name = clean(raw.platform_display_name.as_ref())
        .or_else(|| clean(raw.platform_custom_name.as_ref()))
        .or_else(|| known_platform.map(|p| p.display_name.as_str()))
        .or_else(|| known_platform.map(|p| p.name.as_str()))
        .unwrap_or("Unknown platform")
        .to_owned();

    let system_id = known_platform
        .and_then(|p| p.system_id.clone())
        .or_else(|| {
            system_id_for_platform(&platform_slug, &platform_fs_slug, &platform_name)
                .map(str::to_owned)
        });

    let cover_url = clean(raw.path_cover_large.as_ref())
        .and_then(|path| resource_url(base_url, path))
        .or_else(|| {
            clean(raw.path_cover_small.as_ref()).and_then(|path| resource_url(base_url, path))
        })
        .or_else(|| safe_external_url(raw.url_cover.as_ref()));
    let cover_small_url = clean(raw.path_cover_small.as_ref())
        .and_then(|path| resource_url(base_url, path))
        .or_else(|| {
            clean(raw.path_cover_large.as_ref()).and_then(|path| resource_url(base_url, path))
        })
        .or_else(|| safe_external_url(raw.url_cover.as_ref()));

    let metadatum = raw.metadatum.as_ref();
    let genres = metadatum
        .map(|m| {
            m.genres
                .iter()
                .map(|g| g.trim())
                .filter(|g| !g.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let first_release_year = metadatum
        .and_then(|m| m.first_release_date)
        .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
        .map(|date| date.year());

    Some(RommGame {
        id: raw.id,
        title: title.clone(),
        sort_title: title.to_lowercase(),
        platform_id,
        platform_slug,
        platform_fs_slug,
        platform_name,
        system_id,
        description: clean(raw.summary.as_ref()).map(str::to_owned),
        cover_url,
        cover_small_url,
        open_url: format!("{base_url}/rom/{}", raw.id),
        size_bytes: raw.fs_size_bytes.unwrap_or(0),
        has_file_on_disk: raw.has_file_on_disk,
        missing_from_fs: raw.missing_from_fs,
        has_multiple_files: raw.has_multiple_files,
        genres,
        first_release_year,
        user_rating: raw.rom_user.as_ref().and_then(|u| u.rating),
        last_played: raw
            .rom_user
            .as_ref()
            .and_then(|u| clean(u.last_played.as_ref()))
            .map(str::to_owned),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_aliases_map_to_seeded_systems() {
        let cases = [
            ("ps2", "", "PlayStation 2", Some("ps2")),
            ("psx", "psx", "PlayStation", Some("ps1")),
            ("gc", "gc", "Nintendo GameCube", Some("gamecube")),
            ("snes", "snes", "Super Nintendo", Some("snes")),
            ("gba", "gba", "Game Boy Advance", Some("gba")),
            ("switch", "switch", "Nintendo Switch", Some("switch")),
            ("n64", "n64", "Nintendo 64", Some("n64")),
            ("nes", "nes", "Nintendo Entertainment System", Some("nes")),
            ("genesis", "genesis", "Sega Genesis", Some("genesis")),
            ("dc", "dc", "Dreamcast", Some("dreamcast")),
            ("gb", "gb", "Game Boy", Some("gb")),
            ("gbc", "gbc", "Game Boy Color", Some("gba_v2")),
            ("psp", "psp", "PlayStation Portable", Some("psp")),
            ("nds", "nds", "Nintendo DS", Some("nds")),
            ("wii", "wii", "Nintendo Wii", Some("wii")),
            ("saturn", "saturn", "Sega Saturn", Some("saturn")),
            ("unknown-system", "unknown", "Some New Console", None),
            ("", "", "PlayStation 2", Some("ps2")),
        ];
        for (slug, fs_slug, name, expected) in cases {
            assert_eq!(
                system_id_for_platform(slug, fs_slug, name),
                expected,
                "{slug}/{fs_slug}/{name}"
            );
        }
    }

    #[test]
    fn resource_urls_encode_path_segments_and_preserve_subpath() {
        assert_eq!(
            resource_url("https://romm.example.com", "roms/ps2/cover big.png").as_deref(),
            Some("https://romm.example.com/assets/romm/resources/roms/ps2/cover%20big.png")
        );
        assert_eq!(
            resource_url("https://example.com/romm", "/roms/a/b.webp").as_deref(),
            Some("https://example.com/romm/assets/romm/resources/roms/a/b.webp")
        );
        assert_eq!(resource_url("https://romm.example.com", "  "), None);
        assert_eq!(
            resource_url("https://romm.example.com", "../secret.png").as_deref(),
            Some("https://romm.example.com/assets/romm/resources/secret.png")
        );
    }

    fn raw_rom() -> RomItem {
        RomItem {
            id: 42,
            name: Some("Shadow of the Colossus".into()),
            fs_name: Some("Shadow of the Colossus.chd".into()),
            fs_name_no_ext: Some("Shadow of the Colossus".into()),
            platform_id: Some(7),
            platform_slug: Some("ps2".into()),
            platform_fs_slug: Some("ps2".into()),
            platform_display_name: Some("PlayStation 2".into()),
            platform_custom_name: None,
            summary: Some("A boy and his horse.".into()),
            fs_size_bytes: Some(1_234_567),
            path_cover_small: Some("roms/ps2/42/cover/small.webp".into()),
            path_cover_large: Some("roms/ps2/42/cover/big.webp".into()),
            url_cover: None,
            has_file_on_disk: true,
            missing_from_fs: false,
            has_multiple_files: true,
            metadatum: Some(RomMetadatum {
                genres: vec!["Action".into(), "Adventure".into()],
                first_release_date: Some(1_065_513_600),
            }),
            rom_user: Some(RomUser {
                rating: Some(9),
                last_played: Some("2026-12-01T10:00:00Z".into()),
            }),
        }
    }

    #[test]
    fn roms_map_to_library_entries_with_metadata_and_urls() {
        let platforms = vec![map_platform(&PlatformItem {
            id: 7,
            slug: Some("ps2".into()),
            fs_slug: Some("ps2".into()),
            name: Some("PlayStation 2".into()),
            display_name: Some("PlayStation 2".into()),
            rom_count: Some(12),
            custom_name: None,
        })];

        let game = map_rom(&raw_rom(), "https://romm.example.com", &platforms).unwrap();
        assert_eq!(game.id, 42);
        assert_eq!(game.title, "Shadow of the Colossus");
        assert_eq!(game.platform_name, "PlayStation 2");
        assert_eq!(game.system_id.as_deref(), Some("ps2"));
        assert_eq!(game.open_url, "https://romm.example.com/rom/42");
        assert_eq!(
            game.cover_url.as_deref(),
            Some("https://romm.example.com/assets/romm/resources/roms/ps2/42/cover/big.webp")
        );
        assert_eq!(game.size_bytes, 1_234_567);
        assert_eq!(game.genres, vec!["Action", "Adventure"]);
        assert!(game.first_release_year.is_some());
        assert_eq!(game.user_rating, Some(9));
        assert!(game.has_multiple_files);
        assert!(game.has_file_on_disk);
    }

    #[test]
    fn missing_name_falls_back_to_file_name_then_id() {
        let mut raw = raw_rom();
        raw.name = None;
        raw.fs_name_no_ext = Some("  ".into());
        raw.fs_name = Some("fallback.chd".into());
        let game = map_rom(&raw, "https://romm.example.com", &[]).unwrap();
        assert_eq!(game.title, "fallback.chd");

        raw.fs_name = None;
        let game = map_rom(&raw, "https://romm.example.com", &[]).unwrap();
        assert_eq!(game.title, "ROM 42");
    }

    #[test]
    fn external_web_cover_is_used_when_no_resource_path_exists() {
        let mut raw = raw_rom();
        raw.path_cover_small = None;
        raw.path_cover_large = None;
        raw.url_cover = Some("https://images.example.com/cover.jpg".into());
        let game = map_rom(&raw, "https://romm.example.com", &[]).unwrap();
        assert_eq!(
            game.cover_url.as_deref(),
            Some("https://images.example.com/cover.jpg")
        );

        raw.url_cover = Some("file:///etc/passwd".into());
        let game = map_rom(&raw, "https://romm.example.com", &[]).unwrap();
        assert_eq!(game.cover_url, None);
    }

    #[test]
    fn invalid_rom_ids_are_skipped() {
        let mut raw = raw_rom();
        raw.id = 0;
        assert!(map_rom(&raw, "https://romm.example.com", &[]).is_none());
    }
}
