use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
#[cfg(not(target_os = "windows"))]
use std::process::Command;
use std::sync::{Arc, Mutex};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/t12lve/BloodyRAR/releases/latest";

#[derive(Debug, Clone)]
pub struct ReleaseUpdateInfo {
    pub version: String,
    pub tag_name: String,
    pub html_url: String,
    pub release_notes: String,
    pub asset_name: String,
    pub asset_url: String,
    pub asset_size: u64,
    pub sha256sums_url: Option<String>,
}

#[derive(Debug, Clone)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate(String),
    Available(ReleaseUpdateInfo),
    Downloading {
        version: String,
        bytes_done: u64,
        bytes_total: u64,
    },
    ReadyToRestart {
        version: String,
        installer_path: PathBuf,
        message: String,
    },
    Error(String),
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

/// Client HTTPS. ureq choisit Rustls par défaut et *panique* s'il n'est pas compilé :
/// il faut désigner explicitement le TLS du système.
fn http_agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .user_agent(format!("BloodyRAR/{CURRENT_VERSION}"))
        .timeout_connect(Some(std::time::Duration::from_secs(15)))
        .timeout_recv_response(Some(std::time::Duration::from_secs(30)))
        .build()
        .into()
}

fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let core = clean.split('-').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

fn pick_best_asset<'a>(assets: &'a [GhAsset]) -> Option<&'a GhAsset> {
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with("-setup.exe"))
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".msi"))
            })
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().contains("windows") && a.name.ends_with(".zip"))
            })
    }
    #[cfg(target_os = "macos")]
    {
        let arch_hint = if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else {
            "x64"
        };
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".dmg") && a.name.contains(arch_hint))
            .or_else(|| assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".pkg")))
            .or_else(|| assets.iter().find(|a| a.name.to_ascii_lowercase().ends_with(".dmg")))
    }
    #[cfg(target_os = "linux")]
    {
        let running_appimage = std::env::var_os("APPIMAGE").is_some();
        if running_appimage {
            if let Some(a) = assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".appimage"))
            {
                return Some(a);
            }
        }
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(".deb"))
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".appimage"))
            })
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".rpm"))
            })
    }
}

pub fn spawn_update_check(state: Arc<Mutex<UpdateStatus>>, ctx: egui::Context) {
    if let Ok(mut g) = state.lock() {
        *g = UpdateStatus::Checking;
    }
    std::thread::spawn(move || {
        let res = check_for_updates_blocking();
        if let Ok(mut g) = state.lock() {
            *g = match res {
                Ok(Some(info)) => UpdateStatus::Available(info),
                Ok(None) => UpdateStatus::UpToDate(CURRENT_VERSION.to_string()),
                Err(e) => UpdateStatus::Error(e),
            };
        }
        ctx.request_repaint();
    });
}

fn check_for_updates_blocking() -> Result<Option<ReleaseUpdateInfo>, String> {
    let mut resp = http_agent()
        .get(GITHUB_LATEST_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Vérification impossible : {e}"))?;

    let release: GhRelease = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Réponse GitHub invalide : {e}"))?;

    if !is_newer_version(CURRENT_VERSION, &release.tag_name) {
        return Ok(None);
    }

    let asset = pick_best_asset(&release.assets).ok_or_else(|| {
        format!(
            "Version {} trouvée mais aucun installeur compatible pour cet OS.",
            release.tag_name
        )
    })?;
    let sha_url = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
        .map(|a| a.browser_download_url.clone());

    Ok(Some(ReleaseUpdateInfo {
        version: release.tag_name.trim_start_matches(['v', 'V']).to_string(),
        tag_name: release.tag_name,
        html_url: release.html_url,
        release_notes: release.body.unwrap_or_default(),
        asset_name: asset.name.clone(),
        asset_url: asset.browser_download_url.clone(),
        asset_size: asset.size,
        sha256sums_url: sha_url,
    }))
}

fn parse_expected_sha256(sums_text: &str, filename: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name == filename && hash.len() == 64 {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn spawn_download_and_install(
    info: ReleaseUpdateInfo,
    state: Arc<Mutex<UpdateStatus>>,
    should_exit_app: Arc<std::sync::atomic::AtomicBool>,
    ctx: egui::Context,
) {
    if let Ok(mut g) = state.lock() {
        *g = UpdateStatus::Downloading {
            version: info.version.clone(),
            bytes_done: 0,
            bytes_total: info.asset_size,
        };
    }

    std::thread::spawn(move || {
        match download_verify_and_launch(&info, &state) {
            Ok((installer_path, message, exit_now)) => {
                if let Ok(mut g) = state.lock() {
                    *g = UpdateStatus::ReadyToRestart {
                        version: info.version.clone(),
                        installer_path,
                        message,
                    };
                }
                if exit_now {
                    should_exit_app.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            }
            Err(e) => {
                if let Ok(mut g) = state.lock() {
                    *g = UpdateStatus::Error(e);
                }
            }
        }
        ctx.request_repaint();
    });
}

fn download_verify_and_launch(
    info: &ReleaseUpdateInfo,
    state: &Arc<Mutex<UpdateStatus>>,
) -> Result<(PathBuf, String, bool), String> {
    let agent = http_agent();
    let expected_sha = if let Some(sha_url) = &info.sha256sums_url {
        let mut r = agent
            .get(sha_url)
            .call()
            .map_err(|e| format!("Impossible de télécharger SHA256SUMS.txt : {e}"))?;
        let text = r
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("Lecture SHA256SUMS.txt échouée : {e}"))?;
        parse_expected_sha256(&text, &info.asset_name)
    } else {
        None
    }
    .ok_or_else(|| {
        format!(
            "Empreinte SHA-256 de {} introuvable : installation refusée par sécurité.",
            info.asset_name
        )
    })?;

    let dest_dir = std::env::temp_dir().join("BloodyRAR-Updates");
    fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let dest_path = dest_dir.join(&info.asset_name);

    let mut resp = agent
        .get(&info.asset_url)
        .call()
        .map_err(|e| format!("Téléchargement de {} échoué : {e}", info.asset_name))?;

    let mut reader = resp.body_mut().as_reader();
    let mut out_file = File::create(&dest_path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut done = 0u64;

    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        out_file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hasher.update(&buf[..n]);
        done += n as u64;
        if let Ok(mut g) = state.lock() {
            *g = UpdateStatus::Downloading {
                version: info.version.clone(),
                bytes_done: done,
                bytes_total: info.asset_size.max(done),
            };
        }
    }
    drop(out_file);

    let actual_sha = format!("{:x}", hasher.finalize());
    if actual_sha != expected_sha {
        let _ = fs::remove_file(&dest_path);
        return Err(format!(
            "Empreinte SHA-256 invalide pour {} (attendu {expected_sha}, obtenu {actual_sha}). Mise à jour annulée.",
            info.asset_name
        ));
    }

    #[cfg(target_os = "windows")]
    {
        if dest_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("exe"))
            .unwrap_or(false)
        {
            // Passe par le Shell : lancé directement, un installeur qui exige l'UAC échoue (erreur 740).
            open::that(&dest_path)
                .map_err(|e| format!("Lancement de l'installeur échoué : {e}"))?;
            return Ok((
                dest_path,
                format!(
                    "SHA-256 vérifié. Installeur BloodyRAR v{} lancé — fermeture de l'application...",
                    info.version
                ),
                true,
            ));
        }
        let _ = open::that(&dest_path);
        return Ok((
            dest_path,
            format!("SHA-256 vérifié. Paquet v{} ouvert.", info.version),
            true,
        ));
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(appimage_env) = std::env::var_os("APPIMAGE") {
            let current_appimage = PathBuf::from(appimage_env);
            if info.asset_name.to_ascii_lowercase().ends_with(".appimage") {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&dest_path, fs::Permissions::from_mode(0o755));
                }
                let backup = current_appimage.with_extension("AppImage.old");
                let _ = fs::rename(&current_appimage, &backup);
                fs::copy(&dest_path, &current_appimage)
                    .map_err(|e| format!("Remplacement AppImage échoué : {e}"))?;
                let _ = Command::new(&current_appimage).spawn();
                return Ok((
                    current_appimage,
                    format!("SHA-256 vérifié. AppImage v{} remplacée et relancée.", info.version),
                    true,
                ));
            }
        }
        let _ = open::that(&dest_path);
        Ok((
            dest_path,
            format!(
                "SHA-256 vérifié. Paquet v{} téléchargé et ouvert.",
                info.version
            ),
            false,
        ))
    }

    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(&dest_path).spawn();
        Ok((
            dest_path,
            format!(
                "SHA-256 vérifié. Installeur macOS v{} ouvert.",
                info.version
            ),
            false,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions() {
        assert!(is_newer_version("2.0.0", "v2.0.1"));
        assert!(is_newer_version("2.0.0", "2.1.0"));
        assert!(is_newer_version("2.0.9", "v2.0.10"));
        assert!(!is_newer_version("2.0.0", "v2.0.0"));
        assert!(!is_newer_version("2.1.0", "v2.0.9"));
    }

    #[test]
    fn parses_sha256sums_lines() {
        let txt = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  BloodyRAR-2.0.1-windows-x64-setup.exe\n";
        assert_eq!(
            parse_expected_sha256(txt, "BloodyRAR-2.0.1-windows-x64-setup.exe").as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
    }

    /// Régression 2.0.1 : la première requête HTTPS paniquait et fermait toute l'application.
    /// Le port 1 local refuse la connexion ; seule l'absence de panique compte.
    #[test]
    fn https_client_has_a_usable_tls_provider() {
        let config = http_agent();
        assert_eq!(
            config.config().tls_config().provider(),
            ureq::tls::TlsProvider::NativeTls
        );
        assert!(config.get("https://127.0.0.1:1/").call().is_err());
    }
}
