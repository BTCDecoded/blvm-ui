//! Self-update for the Commons Node console (`blvm-ui-next`).
//!
//! Downloads an official `BTCDecoded/blvm-ui` release asset (preferring the self-contained
//! bundle so `web/` and `geo/` stay in sync with the binary), verifies its SHA-256 against
//! the release's `checksums.sha256`, smoke-tests `--version`, and atomically swaps the
//! executable on disk. Respects `BLVM_UI_UPDATES=store|off` and refuses non-writable
//! system/container installs cleanly.

use crate::installer::find_hash;
use crate::releases::{self, Asset, Release, Source, PLATFORM_UNSUPPORTED};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_CONSOLE_DOWNLOAD: u64 = 150 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct SelfUpdateCheck {
    pub can_self_update: bool,
    pub reason: Option<String>,
}

/// Whether this running `blvm-ui-next` binary can safely update itself in place.
pub fn check_eligibility(channel: &str, platform: &str, exe_override: Option<&Path>) -> SelfUpdateCheck {
    match channel {
        "store" => {
            return SelfUpdateCheck {
                can_self_update: false,
                reason: Some("Update this app from the Umbrel or Start9 App Store.".into()),
            };
        }
        "off" => {
            return SelfUpdateCheck {
                can_self_update: false,
                reason: Some("Updates from inside the console are turned off.".into()),
            };
        }
        _ => {}
    }
    if platform == PLATFORM_UNSUPPORTED {
        return SelfUpdateCheck {
            can_self_update: false,
            reason: Some(format!(
                "No official console release exists for {} {}.",
                std::env::consts::OS,
                std::env::consts::ARCH
            )),
        };
    }
    let exe = match exe_override {
        Some(p) => p.to_path_buf(),
        None => match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                return SelfUpdateCheck {
                    can_self_update: false,
                    reason: Some(format!("Cannot locate the running console binary: {e}")),
                };
            }
        },
    };
    let Some(dir) = exe.parent() else {
        return SelfUpdateCheck {
            can_self_update: false,
            reason: Some("Cannot determine the install directory of this console.".into()),
        };
    };
    if is_system_package_path(&exe) {
        return SelfUpdateCheck {
            can_self_update: false,
            reason: Some(
                "Installed via a system package (/usr/bin). Update with your OS package manager.".into(),
            ),
        };
    }
    if !dir_is_writable(dir) {
        return SelfUpdateCheck {
            can_self_update: false,
            reason: Some(format!(
                "Install folder {} is read-only (container or system install); update via your package or image.",
                dir.display()
            )),
        };
    }
    SelfUpdateCheck { can_self_update: true, reason: None }
}

fn is_system_package_path(exe: &Path) -> bool {
    #[cfg(unix)]
    {
        let s = exe.to_string_lossy();
        s.starts_with("/usr/bin/") || s.starts_with("/bin/") || s.starts_with("/sbin/")
    }
    #[cfg(not(unix))]
    {
        let _ = exe;
        false
    }
}

fn dir_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".blvm-ui-write-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(f) => {
            drop(f);
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Prefer the full self-contained bundle (`blvm-ui-<tag>-<platform>.tar.gz`/`.zip`) so `web/`
/// and `geo/` update alongside the binary; fall back to the standalone binary asset.
pub fn find_console_asset<'a>(r: &'a Release, platform: &str) -> Option<(&'a Asset, bool)> {
    let ver = r.tag.trim_start_matches('v');
    let arch_ext = if platform.starts_with("windows-") { "zip" } else { "tar.gz" };
    for bundle in [
        format!("blvm-ui-{}-{platform}.{arch_ext}", r.tag),
        format!("blvm-ui-{ver}-{platform}.{arch_ext}"),
    ] {
        if let Some(a) = r.asset(&bundle) {
            return Some((a, true));
        }
    }
    let bin_ext = if platform.starts_with("windows-") { ".exe" } else { "" };
    for raw in [
        format!("blvm-ui-{ver}-{platform}{bin_ext}"),
        format!("blvm-ui-{}-{platform}{bin_ext}", r.tag),
    ] {
        if let Some(a) = r.asset(&raw) {
            return Some((a, false));
        }
    }
    None
}

/// Perform a verified self-update of `target_exe` (normally `std::env::current_exe()`) from
/// `cache` to `tag_in` (or the latest release).
pub async fn run_self_update(
    cache: &releases::Cache,
    channel: &str,
    platform: &str,
    current_version: &str,
    tag_in: Option<&str>,
    target_exe: Option<&Path>,
) -> Result<Value, (u16, String)> {
    let elig = check_eligibility(channel, platform, target_exe);
    if !elig.can_self_update {
        return Err((400, elig.reason.unwrap_or_else(|| "Self-update is not available here.".into())));
    }
    let exe = match target_exe {
        Some(p) => p.to_path_buf(),
        None => std::env::current_exe().map_err(|e| (500, format!("Cannot locate console binary: {e}")))?,
    };
    let exe_dir = exe
        .parent()
        .ok_or_else(|| (500, "Cannot determine console install directory.".to_string()))?
        .to_path_buf();

    let tag = match tag_in.map(str::trim).filter(|s| !s.is_empty()) {
        Some(t) => releases::normalize_tag(t)
            .ok_or_else(|| (400, format!("\"{t}\" is not a valid release version.")))?,
        None => {
            let fetched = cache.get(true).await;
            releases::latest(&fetched.releases)
                .map(|r| r.tag.clone())
                .ok_or_else(|| {
                    (
                        502,
                        fetched
                            .error
                            .unwrap_or_else(|| "Could not check for console releases.".into()),
                    )
                })?
        }
    };
    let current_tag = releases::normalize_tag(current_version).unwrap_or_else(|| format!("v{current_version}"));
    if tag == current_tag {
        return Err((400, format!("Commons Node is already on {tag}.")));
    }

    let release = cache.release(&tag).await.map_err(|e| (502, e))?;
    let (asset, is_archive) = find_console_asset(&release, platform).ok_or_else(|| {
        (
            404,
            format!("Release {tag} has no console build for {platform}. Nothing was changed."),
        )
    })?;
    let asset = asset.clone();
    if asset.size > MAX_CONSOLE_DOWNLOAD {
        return Err((400, "Console download exceeds 150 MB safety limit.".into()));
    }
    let source = cache.source();
    if !source.download_url_ok(&asset.url) {
        return Err((400, "Refusing console download from an untrusted URL.".into()));
    }

    let client = source.client().map_err(|e| (500, e))?;
    let expected = expected_console_checksum(&client, source, &release, &asset.name, platform)
        .await
        .map_err(|e| (502, e))?;

    let stage_dir = exe_dir.join(format!(".blvm-ui-update-{}-{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&stage_dir);
    std::fs::create_dir_all(&stage_dir)
        .map_err(|e| (500, format!("Cannot create staging folder: {e}")))?;

    let res = perform_staged_swap(
        &client,
        &asset,
        is_archive,
        &expected,
        &stage_dir,
        &exe,
        &exe_dir,
        platform,
    )
    .await;
    let _ = std::fs::remove_dir_all(&stage_dir);

    let sha = res?;
    Ok(json!({
        "ok": true,
        "previous": current_tag,
        "tag": tag,
        "asset": asset.name,
        "sha256": sha,
        "restart_required": true,
        "message": format!("Updated Commons Node to {tag}. Restart the console to run the new version."),
    }))
}

#[allow(clippy::too_many_arguments)]
async fn perform_staged_swap(
    client: &reqwest::Client,
    asset: &Asset,
    is_archive: bool,
    expected_sha: &str,
    stage_dir: &Path,
    exe: &Path,
    exe_dir: &Path,
    platform: &str,
) -> Result<String, (u16, String)> {
    let download_path = stage_dir.join(&asset.name);
    let resp = client
        .get(&asset.url)
        .send()
        .await
        .map_err(|e| (502, format!("Could not download {}: {e}", asset.name)))?;
    if !resp.status().is_success() {
        return Err((502, format!("Download failed with HTTP {}.", resp.status().as_u16())));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| (502, format!("Could not read {}: {e}", asset.name)))?;
    if bytes.len() as u64 > MAX_CONSOLE_DOWNLOAD {
        return Err((400, "Console download exceeds 150 MB safety limit.".into()));
    }
    let mut h = Sha256::new();
    h.update(&bytes);
    let actual_sha = format!("{:x}", h.finalize());
    if actual_sha != expected_sha {
        return Err((
            400,
            format!(
                "Checksum mismatch for {} (expected {}..., got {}...). Nothing was changed.",
                asset.name,
                &expected_sha[..12],
                &actual_sha[..12]
            ),
        ));
    }
    std::fs::write(&download_path, &bytes)
        .map_err(|e| (500, format!("Cannot write staged download: {e}")))?;

    let running_name = exe.file_name().and_then(|n| n.to_str());
    let (staged_bin, companion_bin, staged_web, staged_geo) = if is_archive {
        extract_console_bundle(&download_path, stage_dir, platform, running_name)
            .map_err(|e| (500, e))?
    } else {
        (download_path.clone(), None, None, None)
    };

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged_bin, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| (500, format!("Cannot mark updated binary executable: {e}")))?;
    }

    // Smoke-test `--version` before touching the live binary.
    smoke_test_console(&staged_bin).await.map_err(|e| (500, e))?;

    // Atomic binary replacement with rollback backup.
    let backup_name = format!(
        "{}.prev",
        exe.file_name().and_then(|n| n.to_str()).unwrap_or("blvm-ui-next")
    );
    let backup_path = exe_dir.join(&backup_name);
    let new_in_dir = exe_dir.join(format!(".blvm-ui-next.new.{}", std::process::id()));
    std::fs::copy(&staged_bin, &new_in_dir)
        .map_err(|e| (500, format!("Cannot stage updated binary: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&new_in_dir, std::fs::Permissions::from_mode(0o755));
    }

    let _ = std::fs::remove_file(&backup_path);
    // On Windows a running exe cannot be overwritten, only renamed aside first.
    if exe.exists() {
        std::fs::rename(exe, &backup_path)
            .map_err(|e| {
                let _ = std::fs::remove_file(&new_in_dir);
                (500, format!("Cannot back up current console binary: {e}"))
            })?;
    }
    if let Err(e) = std::fs::rename(&new_in_dir, exe) {
        let _ = std::fs::rename(&backup_path, exe);
        let _ = std::fs::remove_file(&new_in_dir);
        return Err((500, format!("Cannot install updated console binary: {e}")));
    }
    // Keep companion binary (`blvm-ui-next.exe` beside `commons-node.exe` or vice versa) in sync.
    if let Some((comp_name, comp_src)) = companion_bin {
        let comp_dst = exe_dir.join(&comp_name);
        if comp_dst.is_file() {
            let comp_tmp = exe_dir.join(format!(".{comp_name}.new.{}", std::process::id()));
            if std::fs::copy(&comp_src, &comp_tmp).is_ok() {
                let comp_prev = exe_dir.join(format!("{comp_name}.prev"));
                let _ = std::fs::remove_file(&comp_prev);
                if std::fs::rename(&comp_dst, &comp_prev).is_ok() {
                    if std::fs::rename(&comp_tmp, &comp_dst).is_err() {
                        let _ = std::fs::rename(&comp_prev, &comp_dst);
                    }
                }
                let _ = std::fs::remove_file(&comp_tmp);
            }
        }
    }
    let _ = crate::fsutil::sync_dir(exe_dir);

    // Update sibling `web/` and `geo/` assets when bundled alongside the binary.
    if let Some(new_web) = staged_web {
        let live_web = exe_dir.join("web");
        if live_web.is_dir() {
            let web_prev = exe_dir.join("web.prev");
            let _ = std::fs::remove_dir_all(&web_prev);
            if std::fs::rename(&live_web, &web_prev).is_ok() {
                if std::fs::rename(&new_web, &live_web).is_err() {
                    let _ = std::fs::rename(&web_prev, &live_web);
                } else {
                    let _ = std::fs::remove_dir_all(&web_prev);
                }
            }
        }
    }
    if let Some(new_geo) = staged_geo {
        let live_geo = exe_dir.join("geo");
        if live_geo.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&new_geo) {
                for ent in rd.flatten() {
                    let src = ent.path();
                    if src.is_file() {
                        let dst = live_geo.join(ent.file_name());
                        let _ = std::fs::copy(&src, &dst);
                    }
                }
            }
        }
    }

    Ok(actual_sha)
}

async fn expected_console_checksum(
    client: &reqwest::Client,
    source: &Source,
    release: &Release,
    asset_name: &str,
    platform: &str,
) -> Result<String, String> {
    let per_platform = format!("SHA256SUMS-blvm-ui-{platform}");
    let candidates = ["checksums.sha256", "SHA256SUMS", per_platform.as_str()];
    let mut last_err = None;
    for file in candidates {
        let Some(a) = release.asset(file) else { continue };
        if !source.download_url_ok(&a.url) {
            continue;
        }
        match client.get(&a.url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(text) => {
                    if let Some(h) = find_hash(&text, asset_name) {
                        return Ok(h);
                    }
                }
                Err(e) => last_err = Some(e.to_string()),
            },
            Ok(resp) => last_err = Some(format!("HTTP {}", resp.status().as_u16())),
            Err(e) => last_err = Some(e.to_string()),
        }
    }
    Err(match last_err {
        Some(e) => format!("Could not fetch console checksum file ({e}). Nothing was changed."),
        None => format!("Release has no SHA-256 checksum for {asset_name}. Nothing was changed."),
    })
}

type ExtractedBundle = (
    PathBuf,
    Option<(String, PathBuf)>,
    Option<PathBuf>,
    Option<PathBuf>,
);

fn extract_console_bundle(
    archive: &Path,
    stage_dir: &Path,
    platform: &str,
    running_name: Option<&str>,
) -> Result<ExtractedBundle, String> {
    let out_dir = stage_dir.join("extracted");
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("Cannot create extract dir: {e}"))?;
    let name = archive.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    if name.ends_with(".tar.gz") {
        let status = std::process::Command::new("tar")
            .args(["-xzf"])
            .arg(archive)
            .arg("-C")
            .arg(&out_dir)
            .status()
            .map_err(|e| format!("Cannot run tar: {e}"))?;
        if !status.success() {
            return Err(format!("tar failed to extract {name}."));
        }
    } else if name.ends_with(".zip") {
        #[cfg(windows)]
        let status = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                    archive.display().to_string().replace('\'', "''"),
                    out_dir.display().to_string().replace('\'', "''"),
                ),
            ])
            .status()
            .map_err(|e| format!("Cannot extract {name}: {e}"))?;
        #[cfg(not(windows))]
        let status = std::process::Command::new("unzip")
            .args(["-o"])
            .arg(archive)
            .arg("-d")
            .arg(&out_dir)
            .status()
            .map_err(|e| format!("Cannot run unzip: {e}"))?;
        if !status.success() {
            return Err(format!("Failed to extract {name}."));
        }
    } else {
        return Err(format!("Unsupported console archive format: {name}"));
    }

    let default_bin = if platform.starts_with("windows-") {
        "blvm-ui-next.exe"
    } else {
        "blvm-ui-next"
    };
    let want_desktop = platform.starts_with("windows-")
        && running_name.is_some_and(|n| n.eq_ignore_ascii_case("commons-node.exe"));
    let mut found_cli = None;
    let mut found_desktop = None;
    let mut found_web = None;
    let mut found_geo = None;
    let mut stack = vec![out_dir];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for ent in rd.flatten() {
            let p = ent.path();
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if p.is_dir() {
                if fname == "web" && p.join("index.html").is_file() {
                    found_web = Some(p);
                } else if fname == "geo" {
                    found_geo = Some(p);
                } else {
                    stack.push(p);
                }
            } else if fname.eq_ignore_ascii_case(default_bin) {
                found_cli = Some(p);
            } else if platform.starts_with("windows-") && fname.eq_ignore_ascii_case("commons-node.exe") {
                found_desktop = Some(p);
            }
        }
    }
    let (bin, companion) = if want_desktop {
        let bin = found_desktop
            .ok_or_else(|| format!("Bundle {name} does not contain commons-node.exe."))?;
        let comp = found_cli.map(|p| ("blvm-ui-next.exe".to_string(), p));
        (bin, comp)
    } else {
        let bin = found_cli
            .ok_or_else(|| format!("Bundle {name} does not contain {default_bin}."))?;
        let comp = found_desktop.map(|p| ("commons-node.exe".to_string(), p));
        (bin, comp)
    };
    Ok((bin, companion, found_web, found_geo))
}

async fn smoke_test_console(bin: &Path) -> Result<(), String> {
    let out = tokio::time::timeout(
        Duration::from_secs(10),
        tokio::process::Command::new(bin).arg("--version").output(),
    )
    .await
    .map_err(|_| "Updated console binary timed out during --version check.".to_string())?
    .map_err(|e| format!("Updated console binary could not start ({e})."))?;
    if !out.status.success() {
        return Err(format!(
            "Updated console binary failed --version check (exit {:?}).",
            out.status.code()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let lower = text.to_ascii_lowercase();
    if !lower.contains("blvm-ui") && !lower.contains("commons-node") {
        return Err(format!("Unexpected --version output from updated binary: {}", text.trim()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eligibility_respects_channel_and_system_paths() {
        let tmp = std::env::temp_dir().join(format!("blvm-self-elig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        let exe = tmp.join("blvm-ui-next");

        assert!(check_eligibility("self", "linux-x86_64", Some(&exe)).can_self_update);
        assert!(!check_eligibility("store", "linux-x86_64", Some(&exe)).can_self_update);
        assert!(!check_eligibility("off", "linux-x86_64", Some(&exe)).can_self_update);
        assert!(!check_eligibility("self", PLATFORM_UNSUPPORTED, Some(&exe)).can_self_update);
        #[cfg(unix)]
        assert!(!check_eligibility("self", "linux-x86_64", Some(Path::new("/usr/bin/blvm-ui-next"))).can_self_update);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[cfg(unix)]
    #[test]
    fn windows_bundle_extracts_matching_desktop_and_companion_binaries() {
        let tmp = std::env::temp_dir().join(format!("blvm-self-winzip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let src = tmp.join("blvm-ui-v9.9.9-windows-x86_64");
        std::fs::create_dir_all(src.join("web")).unwrap();
        std::fs::create_dir_all(src.join("geo")).unwrap();
        std::fs::write(src.join("commons-node.exe"), b"MZdesktop").unwrap();
        std::fs::write(src.join("blvm-ui-next.exe"), b"MZcli").unwrap();
        std::fs::write(src.join("web/index.html"), b"<html></html>").unwrap();
        std::fs::write(src.join("geo/zone.tab"), b"# zone\n").unwrap();

        let archive = tmp.join("blvm-ui-v9.9.9-windows-x86_64.zip");
        let zip_ok = std::process::Command::new("zip")
            .args(["-q", "-r"])
            .arg(&archive)
            .arg("blvm-ui-v9.9.9-windows-x86_64")
            .current_dir(&tmp)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if zip_ok {
            let stage_desktop = tmp.join("stage-desktop");
            let (bin, comp, web, geo) = extract_console_bundle(
                &archive,
                &stage_desktop,
                "windows-x86_64",
                Some("commons-node.exe"),
            )
            .unwrap();
            assert_eq!(bin.file_name().and_then(|n| n.to_str()), Some("commons-node.exe"));
            assert_eq!(comp.as_ref().map(|(n, _)| n.as_str()), Some("blvm-ui-next.exe"));
            assert!(web.is_some());
            assert!(geo.is_some());

            let stage_cli = tmp.join("stage-cli");
            let (bin2, comp2, _, _) = extract_console_bundle(
                &archive,
                &stage_cli,
                "windows-x86_64",
                Some("blvm-ui-next.exe"),
            )
            .unwrap();
            assert_eq!(bin2.file_name().and_then(|n| n.to_str()), Some("blvm-ui-next.exe"));
            assert_eq!(comp2.as_ref().map(|(n, _)| n.as_str()), Some("commons-node.exe"));
        }

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn self_update_verifies_checksum_smoke_tests_and_swaps_binary() {
        use std::os::unix::fs::PermissionsExt;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let new_bin = b"#!/bin/sh\necho 'blvm-ui-next 9.9.9'\n".to_vec();
        let mut h = Sha256::new();
        h.update(&new_bin);
        let good_sha = format!("{:x}", h.finalize());

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let base = format!("http://{addr}");
        let base_srv = base.clone();
        let bin_dl = new_bin.clone();
        let sums = format!("{good_sha}  blvm-ui-9.9.9-linux-x86_64\n");

        let server = tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { break };
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let raw_path = req.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/");
                let path = raw_path.split('?').next().unwrap_or(raw_path);
                let rel_obj = json!({
                    "tag_name": "v9.9.9",
                    "draft": false,
                    "prerelease": false,
                    "html_url": format!("{base_srv}/tag/v9.9.9"),
                    "assets": [
                        {"name": "blvm-ui-9.9.9-linux-x86_64", "size": bin_dl.len(), "browser_download_url": format!("{base_srv}/dl/v9.9.9/blvm-ui-9.9.9-linux-x86_64")},
                        {"name": "checksums.sha256", "size": sums.len(), "browser_download_url": format!("{base_srv}/dl/v9.9.9/checksums.sha256")}
                    ]
                });
                let (ct, body): (&str, Vec<u8>) = match path {
                    "/releases" => ("application/json", serde_json::to_vec(&json!([rel_obj])).unwrap()),
                    "/releases/tags/v9.9.9" => ("application/json", serde_json::to_vec(&rel_obj).unwrap()),
                    "/dl/v9.9.9/blvm-ui-9.9.9-linux-x86_64" => ("application/octet-stream", bin_dl.clone()),
                    "/dl/v9.9.9/checksums.sha256" => ("text/plain", sums.as_bytes().to_vec()),
                    _ => ("text/plain", b"not found".to_vec()),
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {ct}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = sock.write_all(head.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            }
        });

        let root = std::env::temp_dir().join(format!("blvm-self-upd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let live_exe = root.join("blvm-ui-next");
        std::fs::write(&live_exe, b"#!/bin/sh\necho 'blvm-ui-next 0.2.5'\n").unwrap();
        std::fs::set_permissions(&live_exe, std::fs::Permissions::from_mode(0o755)).unwrap();

        let source = Source {
            api_url: format!("{base}/releases"),
            download_prefix: format!("{base}/dl/"),
            extra_hosts: vec!["127.0.0.1".into()],
            https_only: false,
        };
        let cache = releases::Cache::new(source);

        let v = run_self_update(&cache, "self", "linux-x86_64", "0.2.5", None, Some(&live_exe))
            .await
            .unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["tag"], "v9.9.9");
        assert_eq!(v["restart_required"], true);
        assert_eq!(std::fs::read(&live_exe).unwrap(), new_bin);
        assert!(root.join("blvm-ui-next.prev").is_file());

        server.abort();
        let _ = std::fs::remove_dir_all(&root);
    }
}
