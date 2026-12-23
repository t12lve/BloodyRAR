#[cfg(not(target_os = "windows"))]
use std::path::PathBuf;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
use std::process::Command;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Default)]
pub struct ShellIntegrationStatus {
    pub classic_menu_installed: bool,
    pub modern_menu_installed: bool,
    pub details: String,
}

/// Le chemin est inséré dans une chaîne PowerShell entre apostrophes.
#[cfg(target_os = "windows")]
fn ps_quote(path: &std::path::Path) -> String {
    path.display().to_string().replace('\'', "''")
}

/// Lent sous Windows (PowerShell) : à n'appeler que depuis un thread secondaire.
pub fn inspect_shell_integration() -> ShellIntegrationStatus {
    #[cfg(target_os = "windows")]
    {
        let hklm_ok = Command::new("reg")
            .args(["query", r"HKLM\Software\Classes\*\shell\BloodyRAR"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        let hkcu_ok = Command::new("reg")
            .args(["query", r"HKCU\Software\Classes\*\shell\BloodyRAR"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        let classic = hklm_ok || hkcu_ok;

        let modern = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-InputFormat",
                "None",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "$ProgressPreference='SilentlyContinue'; if (Get-AppxPackage -Name 'BloodyRAR.Shell' -ErrorAction SilentlyContinue) { exit 0 } else { exit 1 }",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

        let details = format!(
            "Menu classique Explorer : {} | Menu principal Windows 11 (Sparse MSIX + IExplorerCommand) : {}",
            if classic { "Actif" } else { "Inactif" },
            if modern { "Actif" } else { "Inactif" }
        );
        ShellIntegrationStatus {
            classic_menu_installed: classic,
            modern_menu_installed: modern,
            details,
        }
    }

    #[cfg(target_os = "linux")]
    {
        let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let kio_user = home.join(".local/share/kio/servicemenus/bloodyrar-servicemenu.desktop");
        let kio_sys = PathBuf::from("/usr/share/kio/servicemenus/bloodyrar-servicemenu.desktop");
        let nautilus = home.join(".local/share/nautilus/scripts/BloodyRAR - Extraire ici");
        let classic = kio_user.exists() || kio_sys.exists();
        let modern = nautilus.exists();
        ShellIntegrationStatus {
            classic_menu_installed: classic,
            modern_menu_installed: modern,
            details: format!(
                "KDE Dolphin ServiceMenu : {} | Scripts GNOME Nautilus : {}",
                if classic { "Actif" } else { "Inactif" },
                if modern { "Actif" } else { "Inactif" }
            ),
        }
    }

    #[cfg(target_os = "macos")]
    {
        let app_sys = PathBuf::from("/Applications/BloodyRAR.app");
        let app_user = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Applications/BloodyRAR.app");
        let installed = app_sys.exists() || app_user.exists();
        ShellIntegrationStatus {
            classic_menu_installed: installed,
            modern_menu_installed: installed,
            details: if installed {
                "BloodyRAR.app enregistré dans Applications (associations .zip/.rar/.7z actives)."
                    .into()
            } else {
                "Déplacez BloodyRAR.app dans /Applications pour activer les associations Finder."
                    .into()
            },
        }
    }
}

pub fn register_shell_integration() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let dir = exe
            .parent()
            .ok_or_else(|| "Dossier d'installation introuvable".to_string())?;
        let ps_script = dir.join("register-windows-shell.ps1");
        if ps_script.exists() {
            let status = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-InputFormat",
                    "None",
                    "-WindowStyle",
                    "Hidden",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    &format!(
                        "$ProgressPreference='SilentlyContinue'; Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile -NonInteractive -InputFormat None -WindowStyle Hidden -ExecutionPolicy Bypass -File \"{}\" -InstallDir \"{}\"'",
                        ps_quote(&ps_script),
                        ps_quote(dir)
                    ),
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("Échec du lancement PowerShell : {e}"))?;
            if status.success() {
                return Ok("Menu contextuel Windows 11 (principal) et menu classique enregistrés. Si nécessaire, redémarrez l'Explorateur Windows.".into());
            }
        }
        // Fallback HKCU immediate registration without UAC
        let exe_s = exe.display().to_string();
        let icon_val = format!("{exe_s},0");
        let add = |key: &str, args: &[&str]| {
            let _ = Command::new("reg")
                .args(["add", key])
                .args(args)
                .arg("/f")
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        };
        let archive_verbs = [
            ("01_open", "Ouvrir avec BloodyRAR", "--open"),
            ("02_extract_dialog", "Extraire les fichiers...", "--extract-dialog"),
            ("03_extract_folder", "Extraire vers un dossier", "--extract-to-folder"),
            ("04_extract_here", "Extraire ici", "--extract-here"),
            ("05_test", "Tester l'archive", "--test"),
        ];
        let create_verbs = [
            ("06_add_dialog", "Ajouter à l'archive...", "--add-dialog"),
            ("07_quick_zip", "Compresser en .zip", "--quick-zip"),
        ];
        for (class, with_archive_verbs) in [("*", true), ("Directory", false)] {
            let root = format!(r"HKCU\Software\Classes\{class}\shell\BloodyRAR");
            add(&root, &["/v", "MUIVerb", "/d", "BloodyRAR"]);
            add(&root, &["/v", "Icon", "/d", &icon_val]);
            add(&root, &["/v", "SubCommands", "/d", ""]);
            let shown = archive_verbs
                .iter()
                .filter(|_| with_archive_verbs)
                .chain(create_verbs.iter());
            for (sub, label, flag) in shown {
                let key = format!(r"{root}\shell\{sub}");
                add(&key, &["/v", "MUIVerb", "/d", label]);
                add(&key, &["/v", "Icon", "/d", &icon_val]);
                let command = format!("\"{exe_s}\" {flag} \"%1\"");
                add(&format!(r"{key}\command"), &["/ve", "/d", &command]);
            }
        }
        Ok("Menu contextuel classique enregistré dans HKCU.".into())
    }

    #[cfg(target_os = "linux")]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_s = exe.display();
        let home = dirs::home_dir().ok_or_else(|| "Dossier HOME introuvable".to_string())?;
        let kio_dir = home.join(".local/share/kio/servicemenus");
        let nautilus_dir = home.join(".local/share/nautilus/scripts");
        std::fs::create_dir_all(&kio_dir).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&nautilus_dir).map_err(|e| e.to_string())?;

        let desktop = format!(
            "[Desktop Entry]\nType=Service\nMimeType=application/zip;application/x-rar;application/x-7z-compressed;application/x-tar;application/gzip;application/zstd;inode/directory;application/octet-stream;\nActions=Open;ExtractDialog;ExtractFolder;ExtractHere;Test;QuickZip;\nX-KDE-Submenu=BloodyRAR\nIcon=bloodyrar\n\n[Desktop Action Open]\nName=Ouvrir avec BloodyRAR\nIcon=bloodyrar\nExec=\"{exe_s}\" --open %f\n\n[Desktop Action ExtractDialog]\nName=Extraire les fichiers...\nIcon=bloodyrar\nExec=\"{exe_s}\" --extract-dialog %f\n\n[Desktop Action ExtractFolder]\nName=Extraire vers le dossier de l'archive\nIcon=bloodyrar\nExec=\"{exe_s}\" --extract-to-folder %f\n\n[Desktop Action ExtractHere]\nName=Extraire ici\nIcon=bloodyrar\nExec=\"{exe_s}\" --extract-here %f\n\n[Desktop Action Test]\nName=Tester l'archive\nIcon=bloodyrar\nExec=\"{exe_s}\" --test %f\n\n[Desktop Action QuickZip]\nName=Compresser en .zip\nIcon=bloodyrar\nExec=\"{exe_s}\" --quick-zip %F\n"
        );
        std::fs::write(kio_dir.join("bloodyrar-servicemenu.desktop"), desktop)
            .map_err(|e| e.to_string())?;

        let n1 = format!("#!/usr/bin/env bash\n\"{exe_s}\" --extract-here \"$1\"\n");
        let n2 = format!("#!/usr/bin/env bash\n\"{exe_s}\" --quick-zip \"$@\"\n");
        let p1 = nautilus_dir.join("BloodyRAR - Extraire ici");
        let p2 = nautilus_dir.join("BloodyRAR - Compresser en ZIP");
        std::fs::write(&p1, n1).map_err(|e| e.to_string())?;
        std::fs::write(&p2, n2).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&p1, std::fs::Permissions::from_mode(0o755));
            let _ = std::fs::set_permissions(&p2, std::fs::Permissions::from_mode(0o755));
        }
        Ok("ServiceMenu KDE Dolphin et scripts GNOME Nautilus installés.".into())
    }

    #[cfg(target_os = "macos")]
    {
        Ok("Sur macOS, glissez BloodyRAR.app dans /Applications pour activer les associations Finder.".into())
    }
}

pub fn unregister_shell_integration() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let dir = exe
            .parent()
            .ok_or_else(|| "Dossier d'installation introuvable".to_string())?;
        let ps_script = dir.join("register-windows-shell.ps1");
        if ps_script.exists() {
            let _ = Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-InputFormat",
                    "None",
                    "-WindowStyle",
                    "Hidden",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    &format!(
                        "$ProgressPreference='SilentlyContinue'; Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile -NonInteractive -InputFormat None -WindowStyle Hidden -ExecutionPolicy Bypass -File \"{}\" -InstallDir \"{}\" -Uninstall'",
                        ps_quote(&ps_script),
                        ps_quote(dir)
                    ),
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
        for class in ["*", "Directory"] {
            let _ = Command::new("reg")
                .args(["delete", &format!(r"HKCU\Software\Classes\{class}\shell\BloodyRAR"), "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
        }
        Ok("Intégration menu contextuel supprimée.".into())
    }

    #[cfg(target_os = "linux")]
    {
        let home = dirs::home_dir().ok_or_else(|| "Dossier HOME introuvable".to_string())?;
        let _ = std::fs::remove_file(home.join(".local/share/kio/servicemenus/bloodyrar-servicemenu.desktop"));
        let _ = std::fs::remove_file(home.join(".local/share/nautilus/scripts/BloodyRAR - Extraire ici"));
        let _ = std::fs::remove_file(home.join(".local/share/nautilus/scripts/BloodyRAR - Compresser en ZIP"));
        Ok("Menus Dolphin et Nautilus supprimés.".into())
    }

    #[cfg(target_os = "macos")]
    {
        Ok("Supprimez BloodyRAR.app de /Applications pour désinstaller.".into())
    }
}

#[cfg(target_os = "windows")]
pub fn restart_windows_explorer() {
    let _ = Command::new("cmd")
        .args(["/C", "taskkill /f /im explorer.exe && start explorer.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

