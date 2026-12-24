use crate::state::APP_VERSION;
use serde::Serialize;
use serde_json::Value;

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/narotechindia-code/Deotix/releases/latest";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheckResult {
    pub ok: bool,
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub download_url: String,
    pub asset_name: String,
}

pub fn compare_versions(latest: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.trim()
            .trim_start_matches(|c| c == 'v' || c == 'V')
            .split(|c| c == '.' || c == '+' || c == '-')
            .filter_map(|part| part.parse::<u64>().ok())
            .collect()
    };
    let a = parse(latest);
    let b = parse(current);
    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        let va = *a.get(i).unwrap_or(&0);
        let vb = *b.get(i).unwrap_or(&0);
        if va > vb {
            return true;
        }
        if va < vb {
            return false;
        }
    }
    false
}

pub async fn check_latest_release(client: &reqwest::Client) -> Result<UpdateCheckResult, String> {
    let resp = client
        .get(LATEST_RELEASE_API)
        .header("User-Agent", "Deotix-Updater/1.0")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| "Unable to contact release server.".to_string())?;

    if !resp.status().is_success() {
        return Err("No published release found yet.".to_string());
    }

    let json: Value = resp
        .json()
        .await
        .map_err(|_| "Invalid release metadata.".to_string())?;

    let tag = json["tag_name"].as_str().unwrap_or(APP_VERSION);
    let latest_clean = tag.trim_start_matches(|c| c == 'v' || c == 'V').to_string();

    let mut download_url = String::new();
    let mut asset_name = String::new();
    if let Some(assets) = json["assets"].as_array() {
        for asset in assets {
            let name = asset["name"].as_str().unwrap_or("");
            let lower = name.to_ascii_lowercase();
            if lower.contains("setup") && lower.ends_with(".exe") {
                download_url = asset["browser_download_url"].as_str().unwrap_or("").to_string();
                asset_name = name.to_string();
                break;
            }
        }
    }

    let update_available = compare_versions(&latest_clean, APP_VERSION) && !download_url.is_empty();
    Ok(UpdateCheckResult {
        ok: true,
        current_version: APP_VERSION.to_string(),
        latest_version: latest_clean,
        update_available,
        download_url,
        asset_name,
    })
}

pub async fn download_and_launch(client: &reqwest::Client, url: &str, asset_name: &str) -> Result<(), String> {
    if !url.starts_with("https://github.com/") && !url.starts_with("https://objects.githubusercontent.com/") {
        return Err("Untrusted download origin.".to_string());
    }
    let resp = client
        .get(url)
        .header("User-Agent", "Deotix-Updater/1.0")
        .send()
        .await
        .map_err(|_| "Download failed.".to_string())?;

    if !resp.status().is_success() {
        return Err("Installer download failed.".to_string());
    }

    let bytes = resp.bytes().await.map_err(|_| "Failed to read installer bytes.".to_string())?;
    let safe_name = if asset_name.ends_with(".exe") { asset_name } else { "Deotix-Setup-x64.exe" };
    let out_path = std::env::temp_dir().join(safe_name);
    tokio::fs::write(&out_path, &bytes)
        .await
        .map_err(|_| "Failed to write installer.".to_string())?;

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new(&out_path)
            .spawn()
            .map_err(|_| "Failed to launch installer.".to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::compare_versions;

    #[test]
    fn semver_comparison() {
        assert!(compare_versions("26.12.26", "26.12.25"));
        assert!(compare_versions("v27.01.01", "26.12.25"));
        assert!(!compare_versions("26.12.25", "26.12.25"));
        assert!(!compare_versions("26.12.24", "26.12.25"));
    }
}
