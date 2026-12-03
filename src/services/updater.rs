//! GitHub Releases auto-update checker, downloader, and restart-to-install launcher.

use serde::Deserialize;
use std::path::PathBuf;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_LATEST_URL: &str =
    "https://api.github.com/repos/jcksprwx/TiyaPhotos/releases/latest";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub latest_version: String,
    pub asset_name: String,
    pub download_url: String,
    pub release_notes: String,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    body: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

fn parse_semver(v: &str) -> (u64, u64, u64) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.').map(|p| {
        p.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

/// Query GitHub Releases API for the latest Tiya Photos release.
pub async fn check_for_updates() -> Result<Option<UpdateInfo>, String> {
    let client = reqwest::Client::builder()
        .user_agent(format!("TiyaPhotos/{CURRENT_VERSION}"))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(GITHUB_LATEST_URL)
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

    let release: GhRelease = resp.json().await.map_err(|e| e.to_string())?;
    if !is_newer_version(CURRENT_VERSION, &release.tag_name) {
        return Ok(None);
    }

    // Prefer Inno Setup installer, fall back to portable TiyaPhotos.exe
    let preferred_asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("TiyaPhotos-Setup-x64.exe"))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case("TiyaPhotos.exe"))
        })
        .ok_or_else(|| "Release found, but no Windows installer/executable asset attached.".to_string())?;

    Ok(Some(UpdateInfo {
        latest_version: release.tag_name,
        asset_name: preferred_asset.name.clone(),
        download_url: preferred_asset.browser_download_url.clone(),
        release_notes: release.body.unwrap_or_default(),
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
    }
}
