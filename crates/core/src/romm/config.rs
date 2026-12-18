use std::fmt;

use reqwest::Url;

use super::error::{Result, RommError};

const MAX_TOKEN_LEN: usize = 4096;

/// A validated RomM Client API token. Its `Debug` output is redacted so it
/// cannot leak through tracing, errors or panic output.
#[derive(Clone, PartialEq, Eq)]
pub struct RommToken(String);

impl RommToken {
    /// Accepts a raw token, or one pasted with a leading `Bearer ` prefix.
    pub fn parse(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        let stripped = if trimmed.len() >= 6 && trimmed[..6].eq_ignore_ascii_case("bearer") {
            let rest = &trimmed[6..];
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                rest.trim()
            } else {
                trimmed
            }
        } else {
            trimmed
        };

        if stripped.is_empty() {
            return Err(RommError::InvalidToken("the token is empty".into()));
        }
        if stripped.len() > MAX_TOKEN_LEN {
            return Err(RommError::InvalidToken("the token is too long".into()));
        }
        if stripped
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(RommError::InvalidToken(
                "the token must not contain whitespace or control characters".into(),
            ));
        }

        Ok(Self(stripped.to_owned()))
    }

    pub(crate) fn expose_secret(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for RommToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RommToken(<redacted>)")
    }
}

/// Normalises a user-entered RomM base URL.
///
/// Accepts `host`, `host:port`, or a full URL; defaults to HTTPS when no scheme
/// is given. Strips a trailing `/api` and trailing slash so both the origin and
/// the `ROMM_BASE_URL` advertised by the server work when pasted.
pub fn normalize_server_url(input: &str) -> Result<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(RommError::InvalidConfig(
            "the server URL is required".into(),
        ));
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(RommError::InvalidConfig(
            "the server URL must not contain whitespace".into(),
        ));
    }

    let candidate = if trimmed.contains("://") {
        trimmed.to_owned()
    } else {
        format!("https://{trimmed}")
    };

    let mut url = Url::parse(&candidate).map_err(|_| {
        RommError::InvalidConfig("write a valid URL, e.g. https://romm.example.com".into())
    })?;

    match url.scheme() {
        "http" | "https" => {}
        other => {
            return Err(RommError::InvalidConfig(format!(
                "unsupported scheme '{other}'; use http or https"
            )));
        }
    }
    if url.host_str().is_none() {
        return Err(RommError::InvalidConfig("the URL is missing a host".into()));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(RommError::InvalidConfig(
            "do not put credentials in the server URL; use the token field".into(),
        ));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(RommError::InvalidConfig(
            "the server URL must not contain a query or fragment".into(),
        ));
    }

    let mut path = url.path().trim_end_matches('/').to_owned();
    if path.len() >= 4 && path[path.len() - 4..].eq_ignore_ascii_case("/api") {
        path.truncate(path.len() - 4);
    }
    url.set_path(if path.is_empty() { "/" } else { &path });
    url.set_query(None);
    url.set_fragment(None);

    Ok(url.as_str().trim_end_matches('/').to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_normalisation_accepts_common_forms() {
        assert_eq!(
            normalize_server_url("romm.example.com").unwrap(),
            "https://romm.example.com"
        );
        assert_eq!(
            normalize_server_url("  https://romm.example.com/  ").unwrap(),
            "https://romm.example.com"
        );
        assert_eq!(
            normalize_server_url("https://romm.example.com/api/").unwrap(),
            "https://romm.example.com"
        );
        assert_eq!(
            normalize_server_url("https://romm.example.com/romm/api").unwrap(),
            "https://romm.example.com/romm"
        );
        assert_eq!(
            normalize_server_url("http://localhost:8081").unwrap(),
            "http://localhost:8081"
        );
        assert_eq!(
            normalize_server_url("https://nitro.taild1c05c.ts.net:8450/").unwrap(),
            "https://nitro.taild1c05c.ts.net:8450"
        );
    }

    #[test]
    fn url_normalisation_rejects_unsafe_or_unusable_values() {
        assert!(matches!(
            normalize_server_url(""),
            Err(RommError::InvalidConfig(_))
        ));
        assert!(matches!(
            normalize_server_url("ftp://romm.example.com"),
            Err(RommError::InvalidConfig(_))
        ));
        assert!(matches!(
            normalize_server_url("https://user:pass@romm.example.com"),
            Err(RommError::InvalidConfig(_))
        ));
        assert!(matches!(
            normalize_server_url("https://romm.example.com/?x=1"),
            Err(RommError::InvalidConfig(_))
        ));
        assert!(matches!(
            normalize_server_url("https://romm.example.com/#frag"),
            Err(RommError::InvalidConfig(_))
        ));
        assert!(matches!(
            normalize_server_url("https://romm example.com"),
            Err(RommError::InvalidConfig(_))
        ));
    }

    #[test]
    fn tokens_are_validated_and_redacted() {
        let token = RommToken::parse("  Bearer rmm_abc123  ").unwrap();
        assert_eq!(token.expose_secret(), "rmm_abc123");
        assert_eq!(format!("{token:?}"), "RommToken(<redacted>)");
        assert!(!format!("{token:?}").contains("rmm_"));

        assert!(RommToken::parse("   ").is_err());
        assert!(RommToken::parse("Bearer ").is_err());
        assert!(RommToken::parse("rmm_abc def").is_err());
        assert!(RommToken::parse("rmm_abc\nX-Evil: 1").is_err());
    }
}
