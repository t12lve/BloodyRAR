#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod archive;
mod shell_integration;
mod theme;
mod updater;

use app::{BloodyRarApp, LaunchMode, load_window_icon};
use egui::Vec2;
use std::path::PathBuf;

fn parse_launch_mode<I>(args: I) -> LaunchMode
where
    I: IntoIterator<Item = String>,
{
    let list: Vec<String> = args.into_iter().collect();
    if list.is_empty() {
        return LaunchMode::Manager(None);
    }

    match list[0].as_str() {
        "--open" => LaunchMode::Manager(list.get(1).map(PathBuf::from)),
        "--extract-dialog" => match list.get(1) {
            Some(p) => LaunchMode::ExtractDialog(PathBuf::from(p)),
            None => LaunchMode::Manager(None),
        },
        "--extract-to-folder" => match list.get(1) {
            Some(p) => LaunchMode::ExtractToFolder(PathBuf::from(p)),
            None => LaunchMode::Manager(None),
        },
        "--extract-here" => match list.get(1) {
            Some(p) => LaunchMode::ExtractHere(PathBuf::from(p)),
            None => LaunchMode::Manager(None),
        },
        "--test" => match list.get(1) {
            Some(p) => LaunchMode::TestArchive(PathBuf::from(p)),
            None => LaunchMode::Manager(None),
        },
        "--quick-zip" => {
            let paths: Vec<PathBuf> = list.iter().skip(1).map(PathBuf::from).collect();
            if paths.is_empty() {
                LaunchMode::Manager(None)
            } else {
                LaunchMode::QuickZip(paths)
            }
        }
        "--add-dialog" => {
            let paths: Vec<PathBuf> = list.iter().skip(1).map(PathBuf::from).collect();
            if paths.is_empty() {
                LaunchMode::Manager(None)
            } else {
                LaunchMode::AddDialog(paths)
            }
        }
        other if !other.starts_with('-') => LaunchMode::Manager(Some(PathBuf::from(other))),
        _ => LaunchMode::Manager(None),
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--version")
        || args.first().map(String::as_str) == Some("-V")
    {
        println!("BloodyRAR {} (Natif GPU)", updater::CURRENT_VERSION);
        return Ok(());
    }

    let mode = parse_launch_mode(args);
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
        ..Default::default()
    };

    eframe::run_native(
        "BloodyRAR",
        options,
        Box::new(move |cc| Ok(Box::new(BloodyRarApp::new(cc, mode)))),
    )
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
}
