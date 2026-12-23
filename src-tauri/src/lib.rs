use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

const MAX_ARCHIVE_READ_BYTES: u64 = 128 * 1024 * 1024; // 128 MiB

struct LaunchState {
    files: Mutex<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopInfo {
    pub os: String,
    pub arch: String,
    pub version: String,
    pub has_blood_cli: bool,
    pub blood_cli_path: Option<String>,
    pub blood_cli_version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BloodCliOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub cli_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalArchivePayload {
    pub path: String,
    pub name: String,
    pub size: usize,
    pub base64: String,
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn parse_launch_files<I>(args: I) -> Vec<String>
where
    I: IntoIterator<Item = String>,
{
    let mut files = Vec::new();
    let mut iter = args.into_iter().peekable();
    while let Some(arg) = iter.next() {
        if arg == "--open" || arg == "--extract-dialog" || arg == "--test" {
            if let Some(target) = iter.next() {
                if !target.starts_with('-') {
                    files.push(target);
                }
            }
            continue;
        }
        if arg.starts_with('-') {
            continue;
        }
        files.push(arg);
    }
    files
}

fn find_blood_cli() -> Option<PathBuf> {
    let current_exe = std::env::current_exe().ok();
    let current_canon = current_exe.as_ref().and_then(|p| fs::canonicalize(p).ok());

    let candidate_names: &[&str] = if cfg!(target_os = "windows") {
        &["bloodyrar-cli.exe", "bloodyrar-win-x64.exe"]
    } else {
        &[
            "bloodyrar-cli",
            "bloodyrar-linux-x64",
            "bloodyrar-linux-arm64",
            "bloodyrar-macos-arm64",
            "bloodyrar-macos-x64",
        ]
    };

    if let Some(dir) = current_exe.as_ref().and_then(|p| p.parent()) {
        for name in candidate_names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                if let (Some(curr), Ok(cand)) = (&current_canon, fs::canonicalize(&candidate)) {
                    if curr == &cand {
                        continue;
                    }
                }
                return Some(candidate);
            }
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in candidate_names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    if let (Some(curr), Ok(cand)) = (&current_canon, fs::canonicalize(&candidate)) {
                        if curr == &cand {
                            continue;
                        }
                    }
                    return Some(candidate);
                }
            }
        }
    }

    None
}

fn exec_blood_cli(cli_path: &Path, args: &[String]) -> Result<BloodCliOutput, String> {
    let mut cmd = Command::new(cli_path);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Impossible d'exécuter le moteur Blood 0.0.19 : {e}"))?;

    Ok(BloodCliOutput {
        exit_code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).trim().to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        cli_path: cli_path.display().to_string(),
    })
}

#[tauri::command]
fn get_desktop_info() -> DesktopInfo {
    let cli_path = find_blood_cli();
    let blood_cli_version = cli_path.as_deref().and_then(|path| {
        exec_blood_cli(path, &["--version".to_string()])
            .ok()
            .filter(|out| out.exit_code == 0 && !out.stdout.is_empty())
            .map(|out| out.stdout)
    });

    DesktopInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        has_blood_cli: cli_path.is_some(),
        blood_cli_path: cli_path.map(|p| p.display().to_string()),
        blood_cli_version,
    }
}

#[tauri::command]
fn get_launch_files(state: tauri::State<'_, LaunchState>) -> Vec<String> {
    state
        .files
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn read_local_archive(path: String) -> Result<LocalArchivePayload, String> {
    let file_path = PathBuf::from(&path);
    let metadata = fs::metadata(&file_path)
        .map_err(|e| format!("Impossible d'accéder au fichier '{path}' : {e}"))?;

    if !metadata.is_file() {
        return Err(format!("'{path}' n'est pas un fichier standard."));
    }
    if metadata.len() > MAX_ARCHIVE_READ_BYTES {
        return Err(format!(
            "Archive trop volumineuse pour l'aperçu mémoire ({} octets > {} octets).",
            metadata.len(),
            MAX_ARCHIVE_READ_BYTES
        ));
    }

    let bytes =
        fs::read(&file_path).map_err(|e| format!("Impossible de lire '{path}' : {e}"))?;
    let name = file_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "archive.zip".to_string());

    Ok(LocalArchivePayload {
        path,
        name,
        size: bytes.len(),
        base64: encode_base64(&bytes),
    })
}

#[tauri::command]
fn run_blood_cli(args: Vec<String>) -> Result<BloodCliOutput, String> {
    let cli_path = find_blood_cli().ok_or_else(|| {
        "Le moteur CLI natif Blood 0.0.19 (bloodyrar-cli) n'a pas été trouvé à côté de l'application."
            .to_string()
    })?;
    exec_blood_cli(&cli_path, &args)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_files = parse_launch_files(std::env::args().skip(1));

    tauri::Builder::default()
        .manage(LaunchState {
            files: Mutex::new(initial_files),
        })
        .invoke_handler(tauri::generate_handler![
            get_desktop_info,
            get_launch_files,
            read_local_archive,
            run_blood_cli
        ])
        .run(tauri::generate_context!())
        .expect("Erreur lors du démarrage de BloodyRAR");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_base64_rfc4648() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"BloodyRAR"), "Qmxvb2R5UkFS");
    }

    #[test]
    fn parses_launch_arguments_for_shell_and_double_click() {
        let parsed = parse_launch_files(vec![
            "--open".to_string(),
            "C:\\Archives\\demo.zip".to_string(),
            "--unknown-flag".to_string(),
            "/tmp/pack.zip".to_string(),
        ]);
        assert_eq!(
            parsed,
            vec![
                "C:\\Archives\\demo.zip".to_string(),
                "/tmp/pack.zip".to_string()
            ]
        );
    }
}
