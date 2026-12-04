//! GitHub Releases auto-update checker, downloader, and restart-to-install launcher.

use crate::settings::UpdateChannel;
use serde::Deserialize;
use std::cmp::Ordering;
use std::path::PathBuf;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_LATEST_URL: &str =
    "https://api.github.com/repos/jcksprwx/TiyaPhotos/releases/latest";
const GITHUB_RELEASES_URL: &str =
    "https://api.github.com/repos/jcksprwx/TiyaPhotos/releases?per_page=15";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub latest_version: String,
    pub asset_name: String,
    pub download_url: String,
    pub release_notes: String,
    pub is_prerelease: bool,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    body: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedSemver {
    major: u64,
    minor: u64,
    patch: u64,
    is_stable: bool,
    pre: String,
}

fn parse_semver(v: &str) -> ParsedSemver {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = match clean.split_once('-') {
        Some((c, p)) => (c, p.to_ascii_lowercase()),
        None => (clean, String::new()),
    };
    let mut parts = core.split('.').map(|p| {
        p.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .unwrap_or(0)
    });
    ParsedSemver {
        major: parts.next().unwrap_or(0),
        minor: parts.next().unwrap_or(0),
        patch: parts.next().unwrap_or(0),
        is_stable: pre.is_empty(),
        pre,
    }
}

fn compare_semver(a: &str, b: &str) -> Ordering {
    let pa = parse_semver(a);
    let pb = parse_semver(b);
    (pa.major, pa.minor, pa.patch)
        .cmp(&(pb.major, pb.minor, pb.patch))
        .then_with(|| pa.is_stable.cmp(&pb.is_stable))
        .then_with(|| pa.pre.cmp(&pb.pre))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    compare_semver(latest, current) == Ordering::Greater
}

/// Query GitHub Releases API for the latest Tiya Photos release matching `channel`.
pub async fn check_for_updates(channel: UpdateChannel) -> Result<Option<UpdateInfo>, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("TiyaPhotos/{CURRENT_VERSION}"))
        .build()
        .map_err(|e| e.to_string())?;

    let url = match channel {
        UpdateChannel::Stable => GITHUB_LATEST_URL,
        UpdateChannel::Beta => GITHUB_RELEASES_URL,
    };

    let resp = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(format!("GitHub API returned {}", resp.status()));
    }

    let release: GhRelease = match channel {
        UpdateChannel::Stable => resp.json().await.map_err(|e| e.to_string())?,
        UpdateChannel::Beta => {
            let list: Vec<GhRelease> = resp.json().await.map_err(|e| e.to_string())?;
            let Some(best) = list
                .into_iter()
                .filter(|r| !r.draft && !r.assets.is_empty())
                .max_by(|a, b| compare_semver(&a.tag_name, &b.tag_name))
            else {
                return Ok(None);
            };
            best
        }
    };

    if !is_newer_version(CURRENT_VERSION, &release.tag_name) {
        return Ok(None);
    }

    let target_setup = if cfg!(target_arch = "aarch64") {
        "TiyaPhotos-Setup-arm64.exe"
    } else {
        "TiyaPhotos-Setup-x64.exe"
    };

    // Prefer architecture-matched Inno Setup installer, fall back to x64 setup or portable exe
    let preferred_asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(target_setup))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case("TiyaPhotos-Setup-x64.exe"))
        })
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case("TiyaPhotos.exe"))
        })
        .ok_or_else(|| {
            "Release found, but no Windows installer/executable asset attached.".to_string()
        })?;

    Ok(Some(UpdateInfo {
        latest_version: release.tag_name,
        asset_name: preferred_asset.name.clone(),
        download_url: preferred_asset.browser_download_url.clone(),
        release_notes: release.body.unwrap_or_default(),
        is_prerelease: release.prerelease,
    }))
}

/// Download the update asset to `%TEMP%\TiyaPhotos-Update` and launch it to update & restart.
pub async fn download_and_launch_update(info: UpdateInfo) -> Result<PathBuf, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("TiyaPhotos/{CURRENT_VERSION}"))
        .build()
        .map_err(|e| e.to_string())?;

    let bytes = client
        .get(&info.download_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Download HTTP error: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Failed reading download stream: {e}"))?;

    let update_dir = std::env::temp_dir().join("TiyaPhotos-Update");
    tokio::fs::create_dir_all(&update_dir)
        .await
        .map_err(|e| e.to_string())?;

    let target_file = update_dir.join(&info.asset_name);
    tokio::fs::write(&target_file, &bytes)
        .await
        .map_err(|e| e.to_string())?;

    if info.asset_name.to_ascii_lowercase().contains("setup") {
        std::process::Command::new(&target_file)
            .args(["/SILENT", "/CLOSEAPPLICATIONS", "/RESTARTAPPLICATIONS"])
            .spawn()
            .map_err(|e| format!("Failed to launch installer: {e}"))?;
    } else if let Ok(current_exe) = std::env::current_exe() {
        let pid = std::process::id();
        let script = format!(
            "while (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{ Start-Sleep -Milliseconds 200 }}; Copy-Item -Force '{}' '{}'; Start-Process '{}'",
            target_file.display(),
            current_exe.display(),
            current_exe.display()
        );
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .spawn()
            .map_err(|e| format!("Failed to launch updater script: {e}"))?;
    }

    Ok(target_file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_works() {
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("0.1.0", "0.2.0"));
        assert!(is_newer_version("0.1.0", "v1.0.0"));
        assert!(!is_newer_version("0.1.0", "v0.1.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(is_newer_version("0.1.4", "v0.1.5-beta.1"));
        assert!(is_newer_version("0.1.5-beta.1", "v0.1.5-beta.2"));
        assert!(is_newer_version("0.1.5-beta.1", "v0.1.5"));
        assert!(!is_newer_version("0.1.5", "v0.1.5-beta.1"));
    }
}
