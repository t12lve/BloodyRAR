#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod archive;
mod shell_integration;
mod theme;
mod updater;

use app::{BloodyRarApp, LaunchMode, load_window_icon};
use egui::Vec2;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

/// `"%V"` sur une racine de lecteur donne `"D:\"` : le guillemet échappé se retrouve dans l'argument.
fn clean_path_arg(arg: &OsStr) -> PathBuf {
    match arg.to_str() {
        Some(s) if s.ends_with('"') => PathBuf::from(s.trim_end_matches('"').to_string() + "\\"),
        _ => PathBuf::from(arg),
    }
}

/// Fichier liste `@...` passé par l'extension Explorer, à supprimer une fois la fenêtre ouverte.
/// Pas avant : la relance en Direct3D (voir `report_start_failure`) doit pouvoir le relire.
fn list_file(args: &[OsString]) -> Option<PathBuf> {
    match args {
        [_, only] => only.to_str()?.strip_prefix('@').map(PathBuf::from),
        _ => None,
    }
}

/// Développe `@fichier` : l'extension Explorer y écrit la sélection quand elle dépasse
/// la longueur maximale d'une ligne de commande Windows.
fn expand_paths(args: &[OsString]) -> Vec<PathBuf> {
    if let [only] = args {
        if let Some(list) = only.to_str().and_then(|s| s.strip_prefix('@')) {
            if let Ok(text) = std::fs::read_to_string(list) {
                return text
                    .trim_start_matches('\u{feff}')
                    .lines()
                    .filter(|l| !l.is_empty())
                    .map(PathBuf::from)
                    .collect();
            }
        }
    }
    args.iter().map(|a| clean_path_arg(a)).collect()
}

fn parse_launch_mode<I>(args: I) -> LaunchMode
where
    I: IntoIterator<Item = OsString>,
{
    let list: Vec<OsString> = args.into_iter().collect();
    let Some(first) = list.first() else {
        return LaunchMode::Manager(None);
    };
    let paths = expand_paths(&list[1..]);
    let one = |make: fn(PathBuf) -> LaunchMode| match paths.first() {
        Some(p) => make(p.clone()),
        None => LaunchMode::Manager(None),
    };

    match first.to_string_lossy().as_ref() {
        "--open" => LaunchMode::Manager(paths.first().cloned()),
        "--extract-dialog" => one(LaunchMode::ExtractDialog),
        "--extract-to-folder" => one(LaunchMode::ExtractToFolder),
        "--extract-here" => one(LaunchMode::ExtractHere),
        "--test" => one(LaunchMode::TestArchive),
        "--quick-zip" if !paths.is_empty() => LaunchMode::QuickZip(paths),
        "--add-dialog" if !paths.is_empty() => LaunchMode::AddDialog(paths),
        other if !other.starts_with('-') => LaunchMode::Manager(Some(clean_path_arg(first))),
        _ => LaunchMode::Manager(None),
    }
}

/// Sans console sous Windows, une erreur interne serait invisible : on la consigne dans un fichier.
fn install_crash_log() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let path = std::env::temp_dir().join("BloodyRAR-crash.log");
        if let Ok(mut f) = std::fs::File::options().create(true).append(true).open(path) {
            let _ = writeln!(
                f,
                "[{}] BloodyRAR {} : {info}",
                chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
                updater::CURRENT_VERSION
            );
        }
        default_hook(info);
    }));
}

#[cfg(windows)]
const RENDERER_VAR: &str = "BLOODYRAR_RENDERER";

/// OpenGL par défaut ; Direct3D quand `BLOODYRAR_RENDERER=wgpu` (voir `report_start_failure`).
fn choose_renderer() -> eframe::Renderer {
    #[cfg(windows)]
    if std::env::var_os(RENDERER_VAR).is_some_and(|v| v == "wgpu") {
        return eframe::Renderer::Wgpu;
    }
    eframe::Renderer::Glow
}

/// OpenGL indisponible (Bureau à distance, VM, pilote générique) : on se relance en Direct3D.
/// winit n'autorise qu'une boucle d'évènements par processus, d'où le nouveau processus.
fn report_start_failure(err: &eframe::Error, args: &[OsString]) {
    #[cfg(windows)]
    if choose_renderer() == eframe::Renderer::Glow {
        let relaunched = std::env::current_exe().and_then(|exe| {
            std::process::Command::new(exe)
                .args(args)
                .env(RENDERER_VAR, "wgpu")
                .spawn()
        });
        if relaunched.is_ok() {
            return;
        }
    }
    let _ = args;
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("BloodyRAR")
        .set_description(format!(
            "L'affichage n'a pas pu démarrer :\n{err}\n\nMettez à jour le pilote de votre carte graphique puis réessayez."
        ))
        .show();
}

fn main() {
    install_crash_log();
    // `args_os` : `args` panique sur un nom de fichier qui n'est pas de l'Unicode valide.
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--version" || a == "-V") {
        println!("BloodyRAR {} (Natif GPU)", updater::CURRENT_VERSION);
        return;
    }

    let mode = parse_launch_mode(args.clone());
    let list = list_file(&args);
    let compact = mode.is_compact();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("BloodyRAR")
        .with_inner_size(if compact {
            Vec2::new(540.0, 275.0)
        } else {
            Vec2::new(1240.0, 780.0)
        })
        .with_min_inner_size(if compact {
            Vec2::new(420.0, 220.0)
        } else {
            Vec2::new(820.0, 520.0)
        })
        .with_drag_and_drop(true);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: choose_renderer(),
        centered: true,
        ..Default::default()
    };

    let result = eframe::run_native(
        "BloodyRAR",
        options,
        Box::new(move |cc| {
            if let Some(list) = list {
                let _ = std::fs::remove_file(list);
            }
            Ok(Box::new(BloodyRarApp::new(cc, mode)))
        }),
    );
    if let Err(e) = result {
        report_start_failure(&e, &args);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shell_context_menu_flags() {
        assert!(matches!(
            parse_launch_mode(vec!["--extract-to-folder".into(), "demo.zip".into()]),
            LaunchMode::ExtractToFolder(p) if p == PathBuf::from("demo.zip")
        ));
        assert!(matches!(
            parse_launch_mode(vec!["--quick-zip".into(), "a.txt".into(), "b.txt".into()]),
            LaunchMode::QuickZip(v) if v.len() == 2
        ));
        assert!(matches!(
            parse_launch_mode(vec!["archive.rar".into()]),
            LaunchMode::Manager(Some(p)) if p == PathBuf::from("archive.rar")
        ));
    }

    #[test]
    fn reads_selection_from_list_file() {
        let list = std::env::temp_dir().join(format!("bloodyrar-test-{}.lst", std::process::id()));
        std::fs::write(&list, "\u{feff}C:\\a b.psd\r\nC:\\é.txt\r\n").unwrap();
        let arg = format!("@{}", list.display());
        assert!(matches!(
            parse_launch_mode(vec!["--add-dialog".into(), arg.into()]),
            LaunchMode::AddDialog(v) if v == [PathBuf::from("C:\\a b.psd"), PathBuf::from("C:\\é.txt")]
        ));
        assert_eq!(list_file(&["--add-dialog".into(), format!("@{}", list.display()).into()]), Some(list.clone()));
        std::fs::remove_file(list).unwrap();
    }

    #[test]
    fn repairs_drive_root_argument() {
        assert_eq!(clean_path_arg(OsStr::new("D:\"")), PathBuf::from("D:\\"));
    }
}
