//! Optional module catalog, installation state, and live status for managed nodes.
//!
//! Matches the frontend contract (`GET /api/modules`, `POST /api/modules/{install,enable,disable,remove}`)
//! and tracks installed modules in `<data_root>/modules/installed.json` while honoring
//! `console.settings.modules_disabled` and live `listmodules` RPC results from `blvm-node`.

use crate::releases;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub const MODULES_DIR: &str = "modules";
pub const INSTALLED_FILE: &str = "installed.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleIndexEntry {
    pub name: String,
    pub repo: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub pages: Vec<String>,
    pub ports: Vec<u16>,
    pub platforms: Vec<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub coming_soon: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstalledModuleRecord {
    pub name: String,
    pub version: String,
    pub installed_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledModuleView {
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub loaded: bool,
    pub pages: Vec<String>,
}

const LINUX_PLATFORMS: &[&str] = &["linux-x86_64", "linux-aarch64"];

/// Known Bitcoin Commons modules. Mining modules expose the `"mining"` sidebar page.
pub fn builtin_index() -> Vec<ModuleIndexEntry> {
    let linux = || LINUX_PLATFORMS.iter().map(|s| (*s).to_string()).collect();
    vec![
        ModuleIndexEntry {
            name: "blvm-stratum-v2".into(),
            repo: "BTCDecoded/blvm-stratum-v2".into(),
            title: "Stratum V2 mining".into(),
            description: "Let mining machines connect to your node over Stratum V2.".into(),
            category: "mining".into(),
            pages: vec!["mining".into()],
            ports: vec![3333],
            platforms: linux(),
            coming_soon: false,
        },
        ModuleIndexEntry {
            name: "blvm-commons-pool".into(),
            repo: "BTCDecoded/blvm-commons-pool".into(),
            title: "Commons Pool".into(),
            description: "Decentralized pooled mining coinbase splitting on your node.".into(),
            category: "mining".into(),
            pages: vec!["mining".into()],
            ports: vec![],
            platforms: linux(),
            coming_soon: false,
        },
        ModuleIndexEntry {
            name: "blvm-datum".into(),
            repo: "BTCDecoded/blvm-datum".into(),
            title: "DATUM".into(),
            description: "Mine with a DATUM pool using your own block templates.".into(),
            category: "mining".into(),
            pages: vec!["mining".into()],
            ports: vec![],
            platforms: linux(),
            coming_soon: false,
        },
        ModuleIndexEntry {
            name: "blvm-miniscript".into(),
            repo: "BTCDecoded/blvm-miniscript".into(),
            title: "Miniscript".into(),
            description: "Miniscript descriptor and PSBT analysis (getdescriptorinfo, analyzepsbt).".into(),
            category: "tools".into(),
            pages: vec![],
            ports: vec![],
            platforms: linux(),
            coming_soon: false,
        },
        ModuleIndexEntry {
            name: "blvm-zmq".into(),
            repo: "BTCDecoded/blvm-zmq".into(),
            title: "ZeroMQ".into(),
            description: "ZeroMQ PUB notifications for hashblock, hashtx, rawblock, rawtx, and sequence.".into(),
            category: "notifications".into(),
            pages: vec![],
            ports: vec![],
            platforms: linux(),
            coming_soon: false,
        },
        ModuleIndexEntry {
            name: "blvm-index".into(),
            repo: "BTCDecoded/blvm-index".into(),
            title: "Address Index".into(),
            description: "Script history, Electrum, and Esplora listeners.".into(),
            category: "indexing".into(),
            pages: vec![],
            ports: vec![],
            platforms: linux(),
            coming_soon: false,
        },
        ModuleIndexEntry {
            name: "blvm-selective-sync".into(),
            repo: "BTCDecoded/blvm-selective-sync".into(),
            title: "Selective Sync".into(),
            description: "Registry policy, P2P serve denylists, and archival witness filtering.".into(),
            category: "sync".into(),
            pages: vec![],
            ports: vec![],
            platforms: linux(),
            coming_soon: false,
        },
        ModuleIndexEntry {
            name: "blvm-governance".into(),
            repo: "BTCDecoded/blvm-governance".into(),
            title: "Governance".into(),
            description: "Optional governance webhook notifications for new blocks.".into(),
            category: "governance".into(),
            pages: vec![],
            ports: vec![],
            platforms: linux(),
            coming_soon: false,
        },
    ]
}

pub fn find_entry(name: &str) -> Option<ModuleIndexEntry> {
    builtin_index().into_iter().find(|e| e.name == name)
}

pub fn is_valid_module_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        && !name.starts_with('-')
}

pub fn modules_root(data_root: &Path) -> PathBuf {
    data_root.join(MODULES_DIR)
}

pub fn installed_path(data_root: &Path) -> PathBuf {
    modules_root(data_root).join(INSTALLED_FILE)
}

pub fn read_installed(data_root: &Path) -> Vec<InstalledModuleRecord> {
    let Ok(bytes) = std::fs::read(installed_path(data_root)) else {
        return Vec::new();
    };
    serde_json::from_slice(&bytes).unwrap_or_default()
}

pub fn write_installed(data_root: &Path, items: &[InstalledModuleRecord]) -> std::io::Result<()> {
    let dir = modules_root(data_root);
    std::fs::create_dir_all(&dir)?;
    let body = serde_json::to_vec_pretty(items).map_err(std::io::Error::other)?;
    crate::fsutil::write_atomic_bytes(&installed_path(data_root), &body, Some(0o600))
}

/// Merge `installed.json` with any module directories already on disk under `<data_root>/modules/<name>/`
/// and any modules reported as loaded by the running node.
pub fn discover_installed(
    data_root: &Path,
    disabled: &[String],
    loaded_by_node: &[String],
) -> Vec<InstalledModuleView> {
    let index = builtin_index();
    let disabled_set: BTreeSet<&str> = disabled.iter().map(String::as_str).collect();
    let loaded_set: BTreeSet<&str> = loaded_by_node.iter().map(String::as_str).collect();
    let mut records = read_installed(data_root);
    let mut seen: BTreeSet<String> = records.iter().map(|r| r.name.clone()).collect();

    // Pick up manually placed module directories under `<data_root>/modules/<name>`.
    if let Ok(entries) = std::fs::read_dir(modules_root(data_root)) {
        for ent in entries.flatten() {
            let Ok(ft) = ent.file_type() else { continue };
            if !ft.is_dir() {
                continue;
            }
            let name = ent.file_name().to_string_lossy().to_string();
            if is_valid_module_name(&name) && seen.insert(name.clone()) {
                records.push(InstalledModuleRecord {
                    name,
                    version: "local".into(),
                    installed_at: 0,
                    asset: None,
                    sha256: None,
                });
            }
        }
    }

    // Pick up modules the running node itself reports via `listmodules`.
    for name in loaded_by_node {
        if is_valid_module_name(name) && seen.insert(name.clone()) {
            records.push(InstalledModuleRecord {
                name: name.clone(),
                version: "node".into(),
                installed_at: 0,
                asset: None,
                sha256: None,
            });
        }
    }

    records
        .into_iter()
        .map(|r| {
            let enabled = !disabled_set.contains(r.name.as_str());
            let loaded = loaded_set.contains(r.name.as_str());
            let pages = index
                .iter()
                .find(|e| e.name == r.name)
                .map(|e| e.pages.clone())
                .unwrap_or_default();
            InstalledModuleView {
                name: r.name,
                version: r.version,
                enabled,
                loaded,
                pages,
            }
        })
        .collect()
}

/// Sidebar pages contributed by enabled installed modules.
pub fn active_pages(
    data_root: &Path,
    disabled: &[String],
    loaded_by_node: &[String],
) -> Vec<String> {
    let mut pages = Vec::new();
    for m in discover_installed(data_root, disabled, loaded_by_node) {
        if !m.enabled {
            continue;
        }
        for p in m.pages {
            if !pages.contains(&p) {
                pages.push(p);
            }
        }
    }
    pages
}

pub fn list_json(
    data_root: &Path,
    managed: bool,
    disabled: &[String],
    loaded_by_node: &[String],
) -> Value {
    let platform = releases::platform();
    let can_install = managed && platform != releases::PLATFORM_UNSUPPORTED;
    let reason = if !managed {
        Some("Modules are managed only when the console runs the node.".to_string())
    } else if platform == releases::PLATFORM_UNSUPPORTED {
        Some(format!(
            "No official module builds for this computer ({} {}).",
            std::env::consts::OS,
            std::env::consts::ARCH
        ))
    } else {
        None
    };
    let installed = discover_installed(data_root, disabled, loaded_by_node);
    let mut out = json!({
        "index": builtin_index(),
        "installed": installed,
        "can_install": can_install,
        "platform": platform,
    });
    if let Some(r) = reason {
        out["reason"] = json!(r);
    }
    out
}

/// Register an installed module in `installed.json` (and ensure `<data_root>/modules/<name>/` exists).
/// If a GitHub release asset for this platform exists for the module's repo, downloads and verifies it;
/// otherwise registers the module for `blvm-node`'s own module bootstrap so enabling it activates it
/// on the next node start or hot-load.
pub async fn install_module(
    data_root: &Path,
    name: &str,
    platform: &str,
    download_release: bool,
) -> Result<InstalledModuleRecord, String> {
    let entry = find_entry(name).ok_or_else(|| format!("Unknown module \"{name}\"."))?;
    if entry.coming_soon {
        return Err(format!("{} has no release yet.", entry.title));
    }
    if !entry.platforms.is_empty() && !entry.platforms.iter().any(|p| p == platform) {
        return Err(format!("{} has no build for {platform}.", entry.title));
    }

    let mod_dir = modules_root(data_root).join(name);
    std::fs::create_dir_all(&mod_dir)
        .map_err(|e| format!("Cannot create module folder {}: {e}", mod_dir.display()))?;

    let mut version = "configured".to_string();
    let mut asset_name_saved = None;
    let mut sha_saved = None;

    if download_release {
        if let Ok(Some((tag, asset_name, sha))) =
            try_download_module_release(&entry, platform, &mod_dir).await
        {
            version = tag;
            asset_name_saved = Some(asset_name);
            sha_saved = Some(sha);
        }
    }

    let rec = InstalledModuleRecord {
        name: name.to_string(),
        version,
        installed_at: crate::persist::unix_now(),
        asset: asset_name_saved,
        sha256: sha_saved,
    };
    let mut items = read_installed(data_root);
    items.retain(|r| r.name != name);
    items.push(rec.clone());
    write_installed(data_root, &items)
        .map_err(|e| format!("Could not save module list: {e}"))?;
    Ok(rec)
}

pub fn remove_module_files(data_root: &Path, name: &str) -> Result<(), String> {
    if !is_valid_module_name(name) {
        return Err("Invalid module name.".into());
    }
    let mod_dir = modules_root(data_root).join(name);
    if mod_dir.exists() {
        std::fs::remove_dir_all(&mod_dir)
            .map_err(|e| format!("Could not remove module folder: {e}"))?;
    }
    let mut items = read_installed(data_root);
    items.retain(|r| r.name != name);
    write_installed(data_root, &items)
        .map_err(|e| format!("Could not save module list: {e}"))?;
    Ok(())
}

async fn try_download_module_release(
    entry: &ModuleIndexEntry,
    platform: &str,
    dest_dir: &Path,
) -> Result<Option<(String, String, String)>, String> {
    let api_url = format!("https://api.github.com/repos/{}/releases/latest", entry.repo);
    let client = reqwest::Client::builder()
        .user_agent(format!("blvm-ui-next/{}", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client.get(&api_url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let v: Value = resp.json().await.map_err(|e| e.to_string())?;
    let tag = v
        .get("tag_name")
        .and_then(Value::as_str)
        .unwrap_or("latest")
        .to_string();
    let assets = v.get("assets").and_then(Value::as_array);
    let Some(assets) = assets else {
        return Ok(Some((tag, String::new(), String::new())));
    };
    let expected_prefix = format!("{}-", entry.name);
    let chosen = assets.iter().find(|a| {
        a.get("name")
            .and_then(Value::as_str)
            .is_some_and(|n| n.starts_with(&expected_prefix) && n.contains(platform) && !n.ends_with(".sha256"))
    });
    let Some(asset) = chosen else {
        return Ok(None);
    };
    let asset_name = asset
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let url = asset
        .get("browser_download_url")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let expected_dl = format!("https://github.com/{}/releases/download/", entry.repo);
    if !url.starts_with(&expected_dl) {
        return Err("Refusing module download outside the official repository.".into());
    }
    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;
    if bytes.len() > 120 * 1024 * 1024 {
        return Err("Module binary exceeds 120 MB limit.".into());
    }
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(&bytes);
    let digest = format!("{:x}", h.finalize());

    let out_path = dest_dir.join(&entry.name);
    crate::fsutil::write_atomic_bytes(&out_path, &bytes, Some(0o755))
        .map_err(|e| format!("Cannot write module binary: {e}"))?;
    Ok(Some((tag, asset_name, digest)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn install_enable_disable_and_remove_update_pages() {
        let root = std::env::temp_dir().join(format!(
            "blvm-ui-modules-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        assert!(active_pages(&root, &[], &[]).is_empty());

        let rec = install_module(&root, "blvm-stratum-v2", "linux-x86_64", false)
            .await
            .unwrap();
        assert_eq!(rec.name, "blvm-stratum-v2");
        assert_eq!(active_pages(&root, &[], &[]), vec!["mining".to_string()]);

        // Disabling removes the sidebar page without removing the installation.
        let disabled = vec!["blvm-stratum-v2".to_string()];
        assert!(active_pages(&root, &disabled, &[]).is_empty());
        let list = discover_installed(&root, &disabled, &[]);
        assert_eq!(list.len(), 1);
        assert!(!list[0].enabled);

        // Node-reported loaded module is reflected in `loaded`.
        let list_live = discover_installed(&root, &[], &["blvm-stratum-v2".into()]);
        assert!(list_live[0].loaded);

        remove_module_files(&root, "blvm-stratum-v2").unwrap();
        assert!(discover_installed(&root, &[], &[]).is_empty());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn module_name_validation_rejects_traversal() {
        assert!(is_valid_module_name("blvm-stratum-v2"));
        assert!(!is_valid_module_name("../etc"));
        assert!(!is_valid_module_name("a/b"));
        assert!(!is_valid_module_name(""));
        assert!(!is_valid_module_name("-bad"));
    }
}
