use prizel_core::branding::{is_newer_version, parse_semver, APP_VERSION};
use serde::{Deserialize, Serialize};
use std::time::Duration;

const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/bartutpc/prizel/releases/latest";
const GITHUB_RELEASES_PAGE: &str = "https://github.com/bartutpc/prizel/releases";
const ALLOWED_RELEASE_PREFIX: &str = "https://github.com/bartutpc/prizel/";
const MAX_RESPONSE_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub published_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubLatestRelease {
    tag_name: String,
    html_url: Option<String>,
    published_at: Option<String>,
    draft: Option<bool>,
    prerelease: Option<bool>,
}

pub(crate) fn parse_release_payload(
    current_version: &str,
    body: &[u8],
) -> Result<UpdateCheckResult, String> {
    let release: GithubLatestRelease =
        serde_json::from_slice(body).map_err(|_| "invalid_response".to_string())?;
    let trimmed_tag = release.tag_name.trim();
    if parse_semver(trimmed_tag).is_none() {
        return Err("invalid_response".to_string());
    }
    let latest_version = trimmed_tag
        .strip_prefix('v')
        .or_else(|| trimmed_tag.strip_prefix('V'))
        .unwrap_or(trimmed_tag)
        .to_string();

    let release_url = match release.html_url {
        Some(url) if url.starts_with(ALLOWED_RELEASE_PREFIX) => url,
        _ => GITHUB_RELEASES_PAGE.to_string(),
    };

    let is_unstable = release.draft == Some(true) || release.prerelease == Some(true);
    let update_available = !is_unstable && is_newer_version(current_version, &latest_version);

    Ok(UpdateCheckResult {
        current_version: current_version.to_string(),
        latest_version,
        update_available,
        release_url,
        published_at: release.published_at,
    })
}

pub async fn check_latest_release() -> Result<UpdateCheckResult, String> {
    crate::engine_installer::ensure_rustls_provider();

    let client = reqwest::Client::builder()
        .user_agent(concat!("Prizel/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|err| format!("http_client_error:{err}"))?;

    let resp = client
        .get(GITHUB_LATEST_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|err| format!("network_error:{err}"))?;

    let status = resp.status();
    if status.as_u16() == 403 || status.as_u16() == 429 {
        return Err("rate_limited".to_string());
    }
    if !status.is_success() {
        return Err(format!("http_{}", status.as_u16()));
    }
    if let Some(len) = resp.content_length() {
        if len > MAX_RESPONSE_BYTES as u64 {
            return Err("response_too_large".to_string());
        }
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|err| format!("network_error:{err}"))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err("response_too_large".to_string());
    }

    parse_release_payload(APP_VERSION, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_newer_release() {
        let payload = br#"{
            "tag_name": "v1.3.0",
            "html_url": "https://github.com/bartutpc/prizel/releases/tag/v1.3.0",
            "published_at": "2026-12-28T10:00:00Z",
            "draft": false,
            "prerelease": false
        }"#;
        let res = parse_release_payload("1.2.0", payload).unwrap();
        assert_eq!(res.current_version, "1.2.0");
        assert_eq!(res.latest_version, "1.3.0");
        assert!(res.update_available);
        assert_eq!(
            res.release_url,
            "https://github.com/bartutpc/prizel/releases/tag/v1.3.0"
        );
        assert_eq!(res.published_at.as_deref(), Some("2026-12-28T10:00:00Z"));
    }

    #[test]
    fn reports_up_to_date_for_same_or_older_version() {
        let same = br#"{"tag_name": "v1.2.0"}"#;
        let res_same = parse_release_payload("1.2.0", same).unwrap();
        assert!(!res_same.update_available);

        let older = br#"{"tag_name": "v1.1.0"}"#;
        let res_older = parse_release_payload("1.2.0", older).unwrap();
        assert!(!res_older.update_available);
    }

    #[test]
    fn ignores_draft_and_prerelease_updates() {
        let draft = br#"{"tag_name": "v2.0.0", "draft": true}"#;
        assert!(!parse_release_payload("1.2.0", draft).unwrap().update_available);

        let pre = br#"{"tag_name": "v2.0.0", "prerelease": true}"#;
        assert!(!parse_release_payload("1.2.0", pre).unwrap().update_available);
    }

    #[test]
    fn falls_back_on_disallowed_release_url() {
        let payload = br#"{
            "tag_name": "v1.3.0",
            "html_url": "https://evil.example/download"
        }"#;
        let res = parse_release_payload("1.2.0", payload).unwrap();
        assert!(res.update_available);
        assert_eq!(res.release_url, GITHUB_RELEASES_PAGE);
    }

    #[test]
    fn rejects_invalid_semver_tag() {
        let payload = br#"{"tag_name": "not-a-version"}"#;
        assert_eq!(
            parse_release_payload("1.2.0", payload).unwrap_err(),
            "invalid_response"
        );
    }
}
