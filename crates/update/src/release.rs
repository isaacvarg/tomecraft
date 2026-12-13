//! The latest release on GitHub, and whether it's newer than this build.

use std::time::Duration;

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::{Error, REPO, VERSION};

/// A published release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    /// Without the leading "v", e.g. "0.2.0".
    pub version: String,
    /// The release page.
    pub url: String,
    /// The release notes (Markdown), possibly empty.
    pub notes: String,
    /// When it was published (RFC 3339), if GitHub says.
    pub published: Option<String>,
    pub assets: Vec<Asset>,
}

/// A file attached to a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
}

/// The result of comparing this build with the latest release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub current: String,
    pub latest: Release,
    /// The latest release is newer than this build.
    pub newer: bool,
}

/// The file listing SHA-256 checksums of the other assets, as `sha256sum` writes it.
pub(crate) const CHECKSUMS: &str = "SHA256SUMS";

impl Release {
    /// This machine's build of the file ending in `suffix` (".AppImage", ".deb").
    pub fn asset_for_this_machine(&self, suffix: &str) -> Option<&Asset> {
        self.asset_for(std::env::consts::ARCH, suffix)
    }

    /// The asset ending in `suffix` for CPU `arch` (as in `std::env::consts::ARCH`).
    /// Tauri names files like `Tomecraft_0.2.0_amd64.AppImage`, and calls
    /// 64-bit ARM `aarch64` in AppImages but `arm64` in .debs.
    pub fn asset_for(&self, arch: &str, suffix: &str) -> Option<&Asset> {
        let names: &[&str] = match arch {
            "x86_64" => &["amd64", "x86_64"],
            "aarch64" => &["aarch64", "arm64"],
            _ => return None,
        };
        self.assets.iter().find(|a| names.iter().any(|n| a.name.ends_with(&format!("_{n}{suffix}"))))
    }

    pub(crate) fn asset(&self, name: &str) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name == name)
    }
}

/// Whether `latest` is a newer version than `current`. Either may start with "v".
pub fn is_newer(current: &str, latest: &str) -> Result<bool, Error> {
    Ok(parse_version(latest)? > parse_version(current)?)
}

fn parse_version(v: &str) -> Result<Version, Error> {
    Version::parse(v.trim().trim_start_matches('v')).map_err(|e| Error::new(format!("{v:?} isn't a version number: {e}")))
}

/// Ask GitHub for the latest release and compare it with this build.
pub fn check() -> Result<Check, Error> {
    let latest = latest()?;
    Ok(Check { newer: is_newer(VERSION, &latest.version)?, current: VERSION.to_string(), latest })
}

/// The latest published release (drafts and pre-releases don't count).
pub fn latest() -> Result<Release, Error> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut response = match agent(Some(Duration::from_secs(20)))
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .call()
    {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404)) => return Err(Error::new("Tomecraft hasn't published any releases yet.")),
        Err(ureq::Error::StatusCode(403 | 429)) => {
            return Err(Error::new("GitHub is limiting requests from this network. Try again in an hour."));
        }
        Err(e) => return Err(network_error(e)),
    };
    let release: GitHubRelease =
        response.body_mut().read_json().map_err(|e| Error::new(format!("GitHub sent an unexpected answer: {e}")))?;
    release.into_release()
}

/// GitHub's description of a release, as far as it's needed.
#[derive(Deserialize)]
pub(crate) struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

impl GitHubRelease {
    pub(crate) fn into_release(self) -> Result<Release, Error> {
        Ok(Release {
            version: parse_version(&self.tag_name)?.to_string(),
            url: self.html_url,
            notes: self.body.unwrap_or_default(),
            published: self.published_at,
            assets: self
                .assets
                .into_iter()
                .map(|a| Asset { name: a.name, url: a.browser_download_url, size: a.size })
                .collect(),
        })
    }
}

/// An HTTP client that names itself, as GitHub asks. `timeout` bounds the whole
/// request; downloads pass `None` and rely on the connect and response timeouts.
pub(crate) fn agent(timeout: Option<Duration>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .user_agent(format!("tomecraft/{VERSION}"))
        .timeout_global(timeout)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .build()
        .into()
}

pub(crate) fn network_error(e: ureq::Error) -> Error {
    match e {
        ureq::Error::StatusCode(code) => Error::new(format!("GitHub answered with HTTP {code}.")),
        e => Error::new(format!("Couldn't reach GitHub: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(assets: &[&str]) -> Release {
        Release {
            version: "0.2.0".into(),
            url: "https://github.com/isaacvarg/tomecraft/releases/tag/v0.2.0".into(),
            notes: String::new(),
            published: None,
            assets: assets
                .iter()
                .map(|n| Asset { name: n.to_string(), url: format!("https://example.invalid/{n}"), size: 1 })
                .collect(),
        }
    }

    #[test]
    fn compares_versions() {
        assert_eq!(is_newer("0.1.0", "v0.2.0"), Ok(true));
        assert_eq!(is_newer("0.2.0", "0.2.0"), Ok(false));
        assert_eq!(is_newer("0.10.0", "0.9.1"), Ok(false));
        assert_eq!(is_newer("0.2.0-rc.1", "0.2.0"), Ok(true));
        assert!(is_newer("0.1.0", "latest").is_err());
    }

    #[test]
    fn picks_the_asset_for_the_machine() {
        let r = release(&[
            "SHA256SUMS",
            "Tomecraft_0.2.0_amd64.AppImage",
            "Tomecraft_0.2.0_aarch64.AppImage",
            "Tomecraft_0.2.0_amd64.deb",
            "Tomecraft_0.2.0_arm64.deb",
        ]);
        let name = |arch, suffix| r.asset_for(arch, suffix).map(|a| a.name.as_str());
        assert_eq!(name("x86_64", ".AppImage"), Some("Tomecraft_0.2.0_amd64.AppImage"));
        assert_eq!(name("aarch64", ".AppImage"), Some("Tomecraft_0.2.0_aarch64.AppImage"));
        assert_eq!(name("x86_64", ".deb"), Some("Tomecraft_0.2.0_amd64.deb"));
        assert_eq!(name("aarch64", ".deb"), Some("Tomecraft_0.2.0_arm64.deb"));
        assert_eq!(name("riscv64", ".deb"), None);
        assert_eq!(release(&["SHA256SUMS"]).asset_for("x86_64", ".AppImage"), None);
    }

    #[test]
    fn reads_a_github_release() {
        let gh = GitHubRelease {
            tag_name: "v0.2.0".into(),
            html_url: "https://github.com/isaacvarg/tomecraft/releases/tag/v0.2.0".into(),
            body: None,
            published_at: Some("2026-12-01T10:00:00Z".into()),
            assets: vec![GitHubAsset {
                name: "SHA256SUMS".into(),
                browser_download_url: "https://example.invalid/SHA256SUMS".into(),
                size: 200,
            }],
        };
        let r = gh.into_release().unwrap();
        assert_eq!(r.version, "0.2.0");
        assert_eq!(r.notes, "");
        assert_eq!(r.asset(CHECKSUMS).map(|a| a.size), Some(200));
    }
}
