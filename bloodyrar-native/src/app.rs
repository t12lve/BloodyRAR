use crate::archive::{
    self, ArchiveEntryInfo, CompressionLevel, CreateFormat, IntegrityReport, ProgressTracker,
    format_bytes_fr, is_archive_path, strip_archive_ext,
};
use crate::shell_integration::{self, ShellIntegrationStatus};
use crate::theme::{self, BloodySkin, paint_crimson_liquid_bar};
use crate::updater::{self, CURRENT_VERSION, UpdateStatus};
use egui::{Color32, CornerRadius, RichText, Stroke, TextureHandle, Vec2};
use egui_extras::{Column, TableBuilder};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const LOGO_PNG_BYTES: &[u8] = include_bytes!("../../public/bloodyrar-logo.png");

#[derive(Debug, Clone)]
pub enum LaunchMode {
    Manager(Option<PathBuf>),
    ExtractDialog(PathBuf),
    ExtractToFolder(PathBuf),
    ExtractHere(PathBuf),
    TestArchive(PathBuf),
    QuickZip(Vec<PathBuf>),
    AddDialog(Vec<PathBuf>),
}

impl LaunchMode {
    pub fn is_compact(&self) -> bool {
        matches!(
            self,
            Self::ExtractToFolder(_)
                | Self::ExtractHere(_)
                | Self::TestArchive(_)
                | Self::QuickZip(_)
        )
    }
}

#[derive(Debug, Clone)]
struct DiskEntry {
    path: PathBuf,
    name: String,
    is_dir: bool,
    is_archive: bool,
    size: u64,
    kind_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ViewContext {
    Disk(PathBuf),
    Archive {
        path: PathBuf,
        entries: Vec<ArchiveEntryInfo>,
        inner_prefix: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewTab {
    Text,
    Hex,
}

struct ActiveJob {
    title: String,
    subtitle: String,
    tracker: Arc<ProgressTracker>,
    open_dest_after: bool,
    opened_dest_once: bool,
    started_at: std::time::Instant,
}

struct ExtractDialogState {
    archive_path: PathBuf,
    destination: String,
    create_subfolder: bool,
    overwrite: bool,
    open_after: bool,
    password: String,
}

struct CreateDialogState {
    sources: Vec<PathBuf>,
    output_dir: String,
    archive_base_name: String,
    format: CreateFormat,
    level: CompressionLevel,
    password: String,
}

pub struct BloodyRarApp {
    skin: BloodySkin,
    applied_skin: Option<BloodySkin>,
    logo_texture: Option<TextureHandle>,
    compact_mode: bool,

    view: ViewContext,
    disk_entries: Vec<DiskEntry>,
    path_input: String,
    search_query: String,
    selected_indices: BTreeSet<usize>,
    archive_password: String,

    preview_entry_name: Option<String>,
    preview_bytes: Option<Vec<u8>>,
    preview_error: Option<String>,
    preview_tab: PreviewTab,

    active_job: Option<ActiveJob>,
    extract_dialog: Option<ExtractDialogState>,
    create_dialog: Option<CreateDialogState>,
    integrity_modal: Option<IntegrityReport>,
    show_settings_modal: bool,
    new_folder_modal: Option<String>,

    shell_status: ShellIntegrationStatus,
    shell_feedback: Option<String>,
    toast: Option<(String, bool)>,

    update_state: Arc<Mutex<UpdateStatus>>,
    should_exit_for_update: Arc<AtomicBool>,
}

impl BloodyRarApp {
    pub fn new(cc: &eframe::CreationContext<'_>, mode: LaunchMode) -> Self {
        let logo_texture = load_logo_texture(&cc.egui_ctx);
        let default_dir = dirs::desktop_dir()
            .or_else(dirs::download_dir)
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."));

        let update_state = Arc::new(Mutex::new(UpdateStatus::Idle));
        let should_exit_for_update = Arc::new(AtomicBool::new(false));

        let compact_mode = mode.is_compact();
        if !compact_mode {
            updater::spawn_update_check(Arc::clone(&update_state));
        }

        let mut app = Self {
            skin: BloodySkin::Dracula,
            applied_skin: None,
            logo_texture,
            compact_mode,
            view: ViewContext::Disk(default_dir.clone()),
            disk_entries: Vec::new(),
            path_input: default_dir.display().to_string(),
            search_query: String::new(),
            selected_indices: BTreeSet::new(),
            archive_password: String::new(),
            preview_entry_name: None,
            preview_bytes: None,
            preview_error: None,
            preview_tab: PreviewTab::Text,
            active_job: None,
            extract_dialog: None,
            create_dialog: None,
            integrity_modal: None,
            show_settings_modal: false,
            new_folder_modal: None,
            shell_status: shell_integration::inspect_shell_integration(),
            shell_feedback: None,
            toast: None,
            update_state,
            should_exit_for_update,
        };

        match mode {
            LaunchMode::Manager(Some(p)) => {
                if p.is_file() && is_archive_path(&p) {
                    app.open_archive_path(p);
                } else if p.is_dir() {
                    app.navigate_disk(p);
                } else if let Some(parent) = p.parent() {
                    app.navigate_disk(parent.to_path_buf());
                } else {
                    app.navigate_disk(default_dir);
                }
            }
            LaunchMode::Manager(None) => {
                app.navigate_disk(default_dir);
            }
            LaunchMode::ExtractDialog(arc_path) => {
                app.open_archive_path(arc_path.clone());
                app.open_extract_dialog(arc_path);
            }
            LaunchMode::ExtractToFolder(arc_path) => {
                let parent = arc_path
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| default_dir.clone());
                let stem = strip_archive_ext(
                    &arc_path
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Archive".into()),
                );
                let dest = parent.join(stem);
                app.start_extract_job(arc_path, dest, true, false);
            }
            LaunchMode::ExtractHere(arc_path) => {
                let dest = arc_path
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| default_dir.clone());
                app.start_extract_job(arc_path, dest, true, false);
            }
            LaunchMode::TestArchive(arc_path) => {
                app.start_test_job(arc_path);
            }
            LaunchMode::QuickZip(paths) => {
                if let Some(first) = paths.first() {
                    let parent = first
                        .parent()
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| default_dir.clone());
                    let base = first
                        .file_stem()
                        .or_else(|| first.file_name())
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "BloodyRAR_Pack".into());
                    let out = parent.join(format!("{base}.zip"));
                    app.start_create_job(paths, out, CreateFormat::Zip, CompressionLevel::Normal, None);
                }
            }
            LaunchMode::AddDialog(paths) => {
                let parent = paths
                    .first()
                    .and_then(|p| p.parent())
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| default_dir.clone());
                app.navigate_disk(parent);
                app.open_create_dialog(paths);
            }
        }

        app
    }

    fn navigate_disk(&mut self, dir: PathBuf) {
        let mut entries = Vec::new();
        match fs::read_dir(&dir) {
            Ok(rd) => {
                for item in rd.filter_map(Result::ok) {
                    let path = item.path();
                    let name = item.file_name().to_string_lossy().to_string();
                    let meta = item.metadata().ok();
                    let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
                    let size = if is_dir {
                        0
                    } else {
                        meta.as_ref().map(|m| m.len()).unwrap_or(0)
                    };
                    let is_arc = !is_dir && is_archive_path(&path);
                    let kind_label = if is_dir {
                        "Dossier".into()
                    } else if let Some(fmt) = archive::ArchiveFormat::from_path(&path) {
                        format!("Archive {}", fmt.label())
                    } else {
                        path.extension()
                            .and_then(|e| e.to_str())
                            .map(|e| format!("Fichier {}", e.to_ascii_uppercase()))
                            .unwrap_or_else(|| "Fichier".into())
                    };
                    entries.push(DiskEntry {
                        path,
                        name,
                        is_dir,
                        is_archive: is_arc,
                        size,
                        kind_label,
                    });
                }
                entries.sort_by(|a, b| {
                    b.is_dir
                        .cmp(&a.is_dir)
                        .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
                });
                self.path_input = dir.display().to_string();
                self.view = ViewContext::Disk(dir);
                self.disk_entries = entries;
                self.selected_indices.clear();
                self.preview_entry_name = None;
                self.preview_bytes = None;
                self.preview_error = None;
            }
            Err(e) => {
                self.toast = Some((format!("Impossible d'ouvrir {} : {e}", dir.display()), true));
            }
        }
    }

    fn open_archive_path(&mut self, path: PathBuf) {
        let pw = if self.archive_password.is_empty() {
            None
        } else {
            Some(self.archive_password.as_str())
        };
        match archive::list_archive(&path, pw) {
            Ok(entries) => {
                self.path_input = path.display().to_string();
                self.view = ViewContext::Archive {
                    path,
                    entries,
                    inner_prefix: String::new(),
                };
                self.selected_indices.clear();
                self.preview_entry_name = None;
                self.preview_bytes = None;
                self.preview_error = None;
                self.toast = None;
            }
            Err(e) => {
                self.toast = Some((e, true));
            }
        }
    }

    fn go_up(&mut self) {
        match &self.view {
            ViewContext::Disk(dir) => {
                if let Some(parent) = dir.parent() {
                    self.navigate_disk(parent.to_path_buf());
                }
            }
            ViewContext::Archive {
                path, inner_prefix, ..
            } => {
                if !inner_prefix.is_empty() {
                    let trimmed = inner_prefix.trim_end_matches('/');
                    let next_prefix = match trimmed.rfind('/') {
                        Some(pos) => format!("{}/", &trimmed[..pos]),
                        None => String::new(),
                    };
                    if let ViewContext::Archive {
                        inner_prefix: ref mut p,
                        ..
                    } = self.view
                    {
                        *p = next_prefix;
                    }
                    self.selected_indices.clear();
                } else if let Some(parent) = path.parent() {
                    self.navigate_disk(parent.to_path_buf());
                }
            }
        }
    }

    fn refresh_current_view(&mut self) {
        match self.view.clone() {
            ViewContext::Disk(dir) => self.navigate_disk(dir),
            ViewContext::Archive { path, .. } => self.open_archive_path(path),
        }
    }

    fn open_extract_dialog(&mut self, archive_path: PathBuf) {
        let parent = archive_path
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| ".".into());
        self.extract_dialog = Some(ExtractDialogState {
            archive_path,
            destination: parent,
            create_subfolder: true,
            overwrite: true,
            open_after: true,
            password: self.archive_password.clone(),
        });
    }

    fn open_create_dialog(&mut self, sources: Vec<PathBuf>) {
        let output_dir = match &self.view {
            ViewContext::Disk(d) => d.display().to_string(),
            ViewContext::Archive { path, .. } => path
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| ".".into()),
        };
        let base_name = sources
            .first()
            .and_then(|p| p.file_stem().or_else(|| p.file_name()))
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Archive_BloodyRAR".into());
        self.create_dialog = Some(CreateDialogState {
            sources,
            output_dir,
            archive_base_name: base_name,
            format: CreateFormat::Zip,
            level: CompressionLevel::Normal,
            password: String::new(),
        });
    }

    fn start_extract_job(
        &mut self,
        archive_path: PathBuf,
        dest_dir: PathBuf,
        overwrite: bool,
        open_after: bool,
    ) {
        let tracker = ProgressTracker::new();
        let tr = Arc::clone(&tracker);
        let pw = if self.archive_password.is_empty() {
            None
        } else {
            Some(self.archive_password.clone())
        };
        let title = format!(
            "Extraction — {}",
            archive_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        );
        let subtitle = format!("Destination : {}", dest_dir.display());
        let arc_clone = archive_path.clone();
        let dest_clone = dest_dir.clone();

        std::thread::spawn(move || {
            if let Err(e) = archive::extract_archive(
                &arc_clone,
                &dest_clone,
                pw.as_deref(),
                overwrite,
                &tr,
            ) {
                tr.fail(e);
            }
        });

        self.active_job = Some(ActiveJob {
            title,
            subtitle,
            tracker,
            open_dest_after: open_after,
            opened_dest_once: false,
            started_at: std::time::Instant::now(),
        });
    }

    fn start_test_job(&mut self, archive_path: PathBuf) {
        let tracker = ProgressTracker::new();
        let tr = Arc::clone(&tracker);
        let pw = if self.archive_password.is_empty() {
            None
        } else {
            Some(self.archive_password.clone())
        };
        let title = format!(
            "Test CRC32 & Zip-Slip — {}",
            archive_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        );
        let subtitle = archive_path.display().to_string();

        std::thread::spawn(move || {
            if let Err(e) = archive::test_archive(&archive_path, pw.as_deref(), &tr) {
                tr.fail(e);
            }
        });

        self.active_job = Some(ActiveJob {
            title,
            subtitle,
            tracker,
            open_dest_after: false,
            opened_dest_once: false,
            started_at: std::time::Instant::now(),
        });
    }

    fn start_create_job(
        &mut self,
        sources: Vec<PathBuf>,
        out_path: PathBuf,
        format: CreateFormat,
        level: CompressionLevel,
        password: Option<String>,
    ) {
        let tracker = ProgressTracker::new();
        let tr = Arc::clone(&tracker);
        let title = format!(
            "Compression ({}) — {}",
            format.ext().to_uppercase(),
            out_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        );
        let subtitle = format!("Sortie : {}", out_path.display());

        std::thread::spawn(move || {
            if let Err(e) = archive::create_archive(
                &sources,
                &out_path,
                format,
                level,
                password.as_deref(),
                &tr,
            ) {
                tr.fail(e);
            }
        });

        self.active_job = Some(ActiveJob {
            title,
            subtitle,
            tracker,
            open_dest_after: false,
            opened_dest_once: false,
            started_at: std::time::Instant::now(),
        });
    }

    fn selected_disk_paths(&self) -> Vec<PathBuf> {
        self.selected_indices
            .iter()
            .filter_map(|&idx| self.disk_entries.get(idx).map(|e| e.path.clone()))
            .collect()
    }

    fn current_archive_path(&self) -> Option<PathBuf> {
        match &self.view {
            ViewContext::Archive { path, .. } => Some(path.clone()),
            ViewContext::Disk(_) => self
                .selected_disk_paths()
                .into_iter()
                .find(|p| p.is_file() && is_archive_path(p)),
        }
    }

    fn load_preview(&mut self, archive_path: &Path, entry_path: &str) {
        let pw = if self.archive_password.is_empty() {
            None
        } else {
            Some(self.archive_password.as_str())
        };
        self.preview_entry_name = Some(entry_path.to_string());
        match archive::preview_entry(archive_path, entry_path, pw, 256 * 1024) {
            Ok(bytes) => {
                self.preview_bytes = Some(bytes);
                self.preview_error = None;
            }
            Err(e) => {
                self.preview_bytes = None;
                self.preview_error = Some(e);
            }
        }
    }

    fn render_compact_window(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let palette = self.skin.palette();
        let time_secs = ctx.input(|i| i.time);

        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.logo_texture {
                        ui.add(egui::Image::new((tex.id(), Vec2::splat(30.0))));
                    }
                    ui.vertical(|ui| {
                        let title = self
                            .active_job
                            .as_ref()
                            .map(|j| j.title.clone())
                            .unwrap_or_else(|| "BloodyRAR".into());
                        ui.label(
                            RichText::new(title)
                                .strong()
                                .size(15.5)
                                .color(palette.text),
                        );
                        if let Some(job) = &self.active_job {
                            ui.label(
                                RichText::new(&job.subtitle)
                                    .size(11.5)
                                    .color(palette.text_muted),
                            );
                        }
                    });
                });

                ui.add_space(10.0);

                let mut switch_to_manager = false;
                if let Some(job) = &mut self.active_job {
                    let tr = &job.tracker;
                    let finished = tr.finished.load(Ordering::Relaxed);
                    let prog = tr.progress_fraction();
                    let cur = tr
                        .current_item
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    let status = tr
                        .status_message
                        .lock()
                        .map(|g| g.clone())
                        .unwrap_or_default();
                    let err = tr.error_message.lock().ok().and_then(|g| g.clone());
                    let fd = tr.files_done.load(Ordering::Relaxed);
                    let ft = tr.files_total.load(Ordering::Relaxed);
                    let bd = tr.bytes_done.load(Ordering::Relaxed);
                    let elapsed = job.started_at.elapsed().as_secs_f64().max(0.05);
                    let mbps = (bd as f64 / (1024.0 * 1024.0)) / elapsed;

                    let bar_label = if finished && err.is_none() {
                        "100% — Terminé".to_string()
                    } else if err.is_some() {
                        "Erreur".to_string()
                    } else {
                        format!(
                            "{:.0}%  •  {fd}/{ft} fichiers  •  {:.1} Mo/s",
                            prog * 100.0,
                            mbps
                        )
                    };

                    paint_crimson_liquid_bar(ui, if finished && err.is_none() { 1.0 } else { prog }, time_secs, self.skin, &bar_label);
                    if !finished {
                        ctx.request_repaint();
                    }

                    ui.add_space(8.0);
                    if let Some(e) = &err {
                        ui.label(RichText::new(e).color(palette.danger).strong());
                    } else {
                        ui.label(RichText::new(&status).color(if finished { palette.success } else { palette.text }));
                        if !cur.is_empty() && !finished {
                            ui.label(
                                RichText::new(format!("En cours : {cur}"))
                                    .monospace()
                                    .size(11.5)
                                    .color(palette.text_muted),
                            );
                        }
                    }

                    if let Some(report) = tr.report.lock().ok().and_then(|g| g.clone()) {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "Format : {} • Fichiers : {}/{} • Volume : {} • {} ms",
                                report.format,
                                report.passed_files,
                                report.total_files,
                                format_bytes_fr(report.total_bytes),
                                report.elapsed_ms
                            ))
                            .size(12.0)
                            .color(palette.text_muted),
                        );
                        for w in report.warnings.iter().take(4) {
                            ui.label(RichText::new(format!("• {w}")).color(palette.warning).size(11.5));
                        }
                    }

                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if !finished {
                            if ui.button("Annuler").clicked() {
                                tr.cancelled.store(true, Ordering::SeqCst);
                            }
                        } else {
                            let res_path = tr.result_path.lock().ok().and_then(|g| g.clone());
                            if let Some(rp) = res_path {
                                let target_to_open = if rp.is_dir() {
                                    rp.clone()
                                } else {
                                    rp.parent().map(Path::to_path_buf).unwrap_or(rp)
                                };
                                if ui.button("Ouvrir le dossier").clicked() {
                                    let _ = open::that(&target_to_open);
                                }
                            }
                            if ui.button("Ouvrir le gestionnaire BloodyRAR").clicked() {
                                switch_to_manager = true;
                            }
                            if ui.button("Fermer").clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    });
                }
                if switch_to_manager {
                    self.compact_mode = false;
                    self.active_job = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1240.0, 780.0)));
                }
            });
        });
    }

    fn render_update_banner(&mut self, ui: &mut egui::Ui) {
        let palette = self.skin.palette();
        let status = self
            .update_state
            .lock()
            .map(|g| g.clone())
            .unwrap_or(UpdateStatus::Idle);

        match status {
            UpdateStatus::Available(info) => {
                egui::Frame::NONE
                    .fill(palette.accent_soft)
                    .stroke(Stroke::new(1.0, palette.primary))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Mise à jour disponible : BloodyRAR v{} ({} — {})",
                                    info.version,
                                    info.asset_name,
                                    format_bytes_fr(info.asset_size)
                                ))
                                .strong()
                                .color(palette.text),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Voir sur GitHub").clicked() {
                                    let _ = open::that(&info.html_url);
                                }
                                let btn = egui::Button::new(
                                    RichText::new("Télécharger & Installer (SHA-256)")
                                        .color(Color32::WHITE)
                                        .strong(),
                                )
                                .fill(palette.primary);
                                if ui.add(btn).clicked() {
                                    updater::spawn_download_and_install(
                                        info.clone(),
                                        Arc::clone(&self.update_state),
                                        Arc::clone(&self.should_exit_for_update),
                                    );
                                }
                            });
                        });
                    });
                ui.add_space(4.0);
            }
            UpdateStatus::Downloading {
                version,
                bytes_done,
                bytes_total,
            } => {
                let frac = if bytes_total > 0 {
                    bytes_done as f32 / bytes_total as f32
                } else {
                    0.1
                };
                let label = format!(
                    "Téléchargement BloodyRAR v{version} : {} / {} ({:.0}%)",
                    format_bytes_fr(bytes_done),
                    format_bytes_fr(bytes_total),
                    frac * 100.0
                );
                paint_crimson_liquid_bar(ui, frac, ui.ctx().input(|i| i.time), self.skin, &label);
                ui.ctx().request_repaint();
                ui.add_space(4.0);
            }
            UpdateStatus::ReadyToRestart { message, .. } => {
                egui::Frame::NONE
                    .fill(palette.surface_alt)
                    .stroke(Stroke::new(1.0, palette.success))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(RichText::new(message).color(palette.success).strong());
                    });
                ui.add_space(4.0);
            }
            _ => {}
        }
    }

    fn render_manager(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let palette = self.skin.palette();

        // Handle OS drag & drop directly onto the native window!
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            if dropped.len() == 1 && dropped[0].is_file() && is_archive_path(&dropped[0]) {
                self.open_archive_path(dropped[0].clone());
            } else {
                self.open_create_dialog(dropped);
            }
        }

        // Top WinRAR-style native toolbar
        egui::Panel::top("bloodyrar_toolbar")
            .frame(
                egui::Frame::NONE
                    .fill(palette.surface)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(tex) = &self.logo_texture {
                        ui.add(egui::Image::new((tex.id(), Vec2::splat(26.0))));
                    }
                    ui.label(
                        RichText::new("BloodyRAR")
                            .strong()
                            .size(16.0)
                            .color(palette.text),
                    );
                    ui.label(
                        RichText::new(format!("v{CURRENT_VERSION} • Natif GPU"))
                            .size(11.5)
                            .color(palette.text_muted),
                    );
                    ui.separator();

                    let add_btn = egui::Button::new(
                        RichText::new("+ Ajouter").color(Color32::WHITE).strong(),
                    )
                    .fill(palette.primary);
                    if ui.add(add_btn).clicked() {
                        let sel = self.selected_disk_paths();
                        if !sel.is_empty() {
                            self.open_create_dialog(sel);
                        } else if let Some(files) = rfd::FileDialog::new()
                            .set_title("Sélectionner des fichiers à compresser")
                            .pick_files()
                        {
                            self.open_create_dialog(files);
                        }
                    }

                    let active_arc = self.current_archive_path();
                    ui.add_enabled_ui(active_arc.is_some(), |ui| {
                        if ui.button("Extraire vers...").clicked() {
                            if let Some(arc) = active_arc.clone() {
                                self.open_extract_dialog(arc);
                            }
                        }
                        if ui.button("Extraire ici").clicked() {
                            if let Some(arc) = active_arc.clone() {
                                let dest = arc
                                    .parent()
                                    .map(Path::to_path_buf)
                                    .unwrap_or_else(|| PathBuf::from("."));
                                self.start_extract_job(arc, dest, true, false);
                            }
                        }
                        if ui.button("Tester").clicked() {
                            if let Some(arc) = active_arc.clone() {
                                self.start_test_job(arc);
                            }
                        }
                    });

                    if ui.button("Ouvrir archive...").clicked() {
                        if let Some(file) = rfd::FileDialog::new()
                            .set_title("Ouvrir une archive (ZIP, RAR, 7Z, TAR, GZ, ZST)")
                            .add_filter(
                                "Archives",
                                &["zip", "rar", "7z", "tar", "gz", "tgz", "zst", "tzst"],
                            )
                            .pick_file()
                        {
                            self.open_archive_path(file);
                        }
                    }

                    if matches!(self.view, ViewContext::Disk(_)) {
                        if ui.button("Nouveau dossier").clicked() {
                            self.new_folder_modal = Some(String::new());
                        }
                        let sel = self.selected_disk_paths();
                        ui.add_enabled_ui(!sel.is_empty(), |ui| {
                            if ui.button("Supprimer").clicked() {
                                let mut errors = Vec::new();
                                for p in sel {
                                    let res = if p.is_dir() {
                                        fs::remove_dir_all(&p)
                                    } else {
                                        fs::remove_file(&p)
                                    };
                                    if let Err(e) = res {
                                        errors.push(format!("{} : {e}", p.display()));
                                    }
                                }
                                if errors.is_empty() {
                                    self.toast = Some(("Élément(s) supprimé(s).".into(), false));
                                } else {
                                    self.toast = Some((errors.join(" | "), true));
                                }
                                self.refresh_current_view();
                            }
                        });
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for skin_opt in [BloodySkin::Parchment, BloodySkin::Obsidian, BloodySkin::Dracula] {
                            let selected = self.skin == skin_opt;
                            if ui.selectable_label(selected, skin_opt.label()).clicked() {
                                self.skin = skin_opt;
                            }
                        }
                        ui.separator();
                        if ui.button("Menu OS & MAJ").clicked() {
                            self.shell_status = shell_integration::inspect_shell_integration();
                            self.show_settings_modal = true;
                        }
                    });
                });
            });

        // Navigation + Drive bar
        egui::Panel::top("bloodyrar_nav")
            .frame(
                egui::Frame::NONE
                    .fill(palette.bg)
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ui, |ui| {
                self.render_update_banner(ui);

                ui.horizontal(|ui| {
                    if ui.button("⬆ Parent").clicked() {
                        self.go_up();
                    }
                    if ui.button("↻").on_hover_text("Actualiser").clicked() {
                        self.refresh_current_view();
                    }

                    // Quick OS directories + drives
                    if let Some(d) = dirs::desktop_dir() {
                        if ui.button("Bureau").clicked() {
                            self.navigate_disk(d);
                        }
                    }
                    if let Some(d) = dirs::download_dir() {
                        if ui.button("Téléchargements").clicked() {
                            self.navigate_disk(d);
                        }
                    }
                    if let Some(d) = dirs::home_dir() {
                        if ui.button("Accueil").clicked() {
                            self.navigate_disk(d);
                        }
                    }
                    #[cfg(target_os = "windows")]
                    {
                        for letter in ['C', 'D', 'E', 'F', 'G'] {
                            let drv = PathBuf::from(format!("{letter}:\\"));
                            if drv.exists() && ui.button(format!("{letter}:\\")).clicked() {
                                self.navigate_disk(drv);
                            }
                        }
                    }

                    ui.separator();
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.path_input)
                            .desired_width(ui.available_width() - 230.0)
                            .hint_text("Chemin d'un dossier ou d'une archive (.zip, .rar, .7z...)"),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let p = PathBuf::from(self.path_input.trim());
                        if p.is_file() && is_archive_path(&p) {
                            self.open_archive_path(p);
                        } else if p.is_dir() {
                            self.navigate_disk(p);
                        } else {
                            self.toast = Some((format!("Chemin introuvable : {}", p.display()), true));
                        }
                    }
                    if ui.button("Aller").clicked() {
                        let p = PathBuf::from(self.path_input.trim());
                        if p.is_file() && is_archive_path(&p) {
                            self.open_archive_path(p);
                        } else if p.is_dir() {
                            self.navigate_disk(p);
                        }
                    }
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search_query)
                            .desired_width(150.0)
                            .hint_text("Filtrer..."),
                    );
                });
            });

        // Bottom Status Bar
        egui::Panel::bottom("bloodyrar_status")
            .frame(
                egui::Frame::NONE
                    .fill(palette.surface)
                    .inner_margin(egui::Margin::symmetric(12, 5))
                    .stroke(Stroke::new(1.0, palette.border)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    match &self.view {
                        ViewContext::Disk(dir) => {
                            let arc_count = self.disk_entries.iter().filter(|e| e.is_archive).count();
                            ui.label(
                                RichText::new(format!(
                                    "Explorateur : {} • {} élément(s) ({} archive(s)) • {} sélectionné(s)",
                                    dir.display(),
                                    self.disk_entries.len(),
                                    arc_count,
                                    self.selected_indices.len()
                                ))
                                .size(11.5)
                                .color(palette.text_muted),
                            );
                        }
                        ViewContext::Archive { path, entries, .. } => {
                            let total_sz: u64 = entries.iter().map(|e| e.size).sum();
                            let total_pk: u64 = entries.iter().map(|e| e.compressed_size).sum();
                            ui.label(
                                RichText::new(format!(
                                    "Archive : {} • {} entrée(s) • {} ({} compressé)",
                                    path.file_name()
                                        .map(|s| s.to_string_lossy().to_string())
                                        .unwrap_or_default(),
                                    entries.len(),
                                    format_bytes_fr(total_sz),
                                    format_bytes_fr(total_pk)
                                ))
                                .size(11.5)
                                .color(palette.text_muted),
                            );
                        }
                    }
                    if let Some((msg, is_err)) = &self.toast {
                        ui.separator();
                        ui.label(
                            RichText::new(msg)
                                .size(11.5)
                                .color(if *is_err { palette.danger } else { palette.success }),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new("ZIP • RAR • 7Z • TAR.GZ • TAR.ZST • Zip-Slip Guard")
                                .size(11.0)
                                .color(palette.text_muted),
                        );
                    });
                });
            });

        // Right Preview Inspector (when viewing an archive entry)
        if self.preview_entry_name.is_some() {
            egui::Panel::right("bloodyrar_preview")
                .default_size(340.0)
                .size_range(240.0..=580.0)
                .frame(
                    egui::Frame::NONE
                        .fill(palette.surface)
                        .inner_margin(egui::Margin::same(10))
                        .stroke(Stroke::new(1.0, palette.border)),
                )
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Aperçu fichier").strong().size(14.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("✕").clicked() {
                                self.preview_entry_name = None;
                                self.preview_bytes = None;
                                self.preview_error = None;
                            }
                        });
                    });
                    if let Some(name) = &self.preview_entry_name {
                        ui.label(
                            RichText::new(name)
                                .monospace()
                                .size(11.5)
                                .color(palette.text_muted),
                        );
                    }
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.preview_tab, PreviewTab::Text, "Texte UTF-8");
                        ui.selectable_value(&mut self.preview_tab, PreviewTab::Hex, "Hexadécimal");
                    });
                    ui.separator();
                    egui::ScrollArea::both().show(ui, |ui| {
                        if let Some(err) = &self.preview_error {
                            ui.label(RichText::new(err).color(palette.danger));
                        } else if let Some(bytes) = &self.preview_bytes {
                            match self.preview_tab {
                                PreviewTab::Text => {
                                    let text = String::from_utf8_lossy(bytes);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(text.as_ref()).monospace().size(11.5),
                                        )
                                        .selectable(true),
                                    );
                                }
                                PreviewTab::Hex => {
                                    let hex_dump = format_hex_dump(&bytes[..bytes.len().min(4096)]);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(hex_dump).monospace().size(11.0),
                                        )
                                        .selectable(true),
                                    );
                                }
                            }
                        }
                    });
                });
        }

        // Central Table (Real Disk Explorer OR Real Archive Contents)
        egui::CentralPanel::default().show(ui, |ui| {
            let filter_lower = self.search_query.trim().to_ascii_lowercase();

            match self.view.clone() {
                ViewContext::Disk(_) => {
                    let mut open_dir: Option<PathBuf> = None;
                    let mut open_arc: Option<PathBuf> = None;
                    let mut extract_folder_arc: Option<PathBuf> = None;
                    let mut extract_here_arc: Option<PathBuf> = None;
                    let mut test_arc: Option<PathBuf> = None;
                    let mut quick_zip_target: Option<PathBuf> = None;

                    let filtered: Vec<(usize, DiskEntry)> = self
                        .disk_entries
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| {
                            filter_lower.is_empty()
                                || e.name.to_ascii_lowercase().contains(&filter_lower)
                        })
                        .map(|(i, e)| (i, e.clone()))
                        .collect();

                    TableBuilder::new(ui)
                        .striped(true)
                        .resizable(true)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .column(Column::exact(28.0))
                        .column(Column::remainder().at_least(220.0))
                        .column(Column::initial(110.0).at_least(80.0))
                        .column(Column::initial(150.0).at_least(100.0))
                        .column(Column::initial(170.0).at_least(130.0))
                        .header(24.0, |mut header| {
                            header.col(|ui| {
                                let all_sel = !filtered.is_empty()
                                    && filtered.iter().all(|(i, _)| self.selected_indices.contains(i));
                                let mut chk = all_sel;
                                if ui.checkbox(&mut chk, "").changed() {
                                    if chk {
                                        for (i, _) in &filtered {
                                            self.selected_indices.insert(*i);
                                        }
                                    } else {
                                        self.selected_indices.clear();
                                    }
                                }
                            });
                            header.col(|ui| {
                                ui.strong("Nom");
                            });
                            header.col(|ui| {
                                ui.strong("Taille");
                            });
                            header.col(|ui| {
                                ui.strong("Type");
                            });
                            header.col(|ui| {
                                ui.strong("Actions rapides");
                            });
                        })
                        .body(|body| {
                            body.rows(25.0, filtered.len(), |mut row| {
                                let (orig_idx, entry) = &filtered[row.index()];
                                let is_sel = self.selected_indices.contains(orig_idx);
                                row.set_selected(is_sel);

                                row.col(|ui| {
                                    let mut chk = is_sel;
                                    if ui.checkbox(&mut chk, "").changed() {
                                        if chk {
                                            self.selected_indices.insert(*orig_idx);
                                        } else {
                                            self.selected_indices.remove(orig_idx);
                                        }
                                    }
                                });

                                row.col(|ui| {
                                    let icon = if entry.is_dir {
                                        "📁"
                                    } else if entry.is_archive {
                                        "🩸"
                                    } else {
                                        "📄"
                                    };
                                    let color = if entry.is_archive {
                                        palette.primary_hover
                                    } else {
                                        palette.text
                                    };
                                    let resp = ui.selectable_label(
                                        is_sel,
                                        RichText::new(format!("{icon} {}", entry.name)).color(color),
                                    );
                                    if resp.clicked() {
                                        self.selected_indices.clear();
                                        self.selected_indices.insert(*orig_idx);
                                    }
                                    if resp.double_clicked() {
                                        if entry.is_dir {
                                            open_dir = Some(entry.path.clone());
                                        } else if entry.is_archive {
                                            open_arc = Some(entry.path.clone());
                                        } else {
                                            let _ = open::that(&entry.path);
                                        }
                                    }
                                    resp.context_menu(|ui| {
                                        if entry.is_archive {
                                            if ui.button("Ouvrir avec BloodyRAR").clicked() {
                                                open_arc = Some(entry.path.clone());
                                                ui.close();
                                            }
                                            if ui.button("Extraire vers un dossier").clicked() {
                                                extract_folder_arc = Some(entry.path.clone());
                                                ui.close();
                                            }
                                            if ui.button("Extraire ici").clicked() {
                                                extract_here_arc = Some(entry.path.clone());
                                                ui.close();
                                            }
                                            if ui.button("Tester l'archive").clicked() {
                                                test_arc = Some(entry.path.clone());
                                                ui.close();
                                            }
                                            ui.separator();
                                        }
                                        if ui.button("Compresser en .zip").clicked() {
                                            quick_zip_target = Some(entry.path.clone());
                                            ui.close();
                                        }
                                    });
                                });

                                row.col(|ui| {
                                    if !entry.is_dir {
                                        ui.label(format_bytes_fr(entry.size));
                                    } else {
                                        ui.label(RichText::new("—").color(palette.text_muted));
                                    }
                                });

                                row.col(|ui| {
                                    ui.label(
                                        RichText::new(&entry.kind_label).color(palette.text_muted),
                                    );
                                });

                                row.col(|ui| {
                                    if entry.is_archive {
                                        if ui.small_button("Ouvrir").clicked() {
                                            open_arc = Some(entry.path.clone());
                                        }
                                        if ui.small_button("Extraire").clicked() {
                                            extract_folder_arc = Some(entry.path.clone());
                                        }
                                    } else if ui.small_button("Zipper").clicked() {
                                        quick_zip_target = Some(entry.path.clone());
                                    }
                                });
                            });
                        });

                    if let Some(d) = open_dir {
                        self.navigate_disk(d);
                    }
                    if let Some(a) = open_arc {
                        self.open_archive_path(a);
                    }
                    if let Some(a) = extract_folder_arc {
                        let parent = a.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
                        let stem = strip_archive_ext(
                            &a.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
                        );
                        self.start_extract_job(a, parent.join(stem), true, true);
                    }
                    if let Some(a) = extract_here_arc {
                        let parent = a.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
                        self.start_extract_job(a, parent, true, false);
                    }
                    if let Some(a) = test_arc {
                        self.start_test_job(a);
                    }
                    if let Some(t) = quick_zip_target {
                        let parent = t.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
                        let base = t.file_stem().or_else(|| t.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "pack".into());
                        self.start_create_job(vec![t], parent.join(format!("{base}.zip")), CreateFormat::Zip, CompressionLevel::Normal, None);
                    }
                }
                ViewContext::Archive { path, entries, .. } => {
                    let mut preview_req: Option<String> = None;

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Mot de passe archive (si chiffrée) :"))
                                .size(11.5)
                                .color(palette.text_muted),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut self.archive_password)
                                .password(true)
                                .desired_width(180.0),
                        );
                        if ui.small_button("Recharger").clicked() {
                            self.open_archive_path(path.clone());
                        }
                    });
                    ui.add_space(4.0);

                    let filtered: Vec<(usize, ArchiveEntryInfo)> = entries
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| {
                            filter_lower.is_empty()
                                || e.path.to_ascii_lowercase().contains(&filter_lower)
                        })
                        .map(|(i, e)| (i, e.clone()))
                        .collect();

                    TableBuilder::new(ui)
                        .striped(true)
                        .resizable(true)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .column(Column::remainder().at_least(240.0))
                        .column(Column::initial(95.0).at_least(75.0))
                        .column(Column::initial(95.0).at_least(75.0))
                        .column(Column::initial(65.0).at_least(55.0))
                        .column(Column::initial(110.0).at_least(80.0))
                        .column(Column::initial(90.0).at_least(75.0))
                        .header(24.0, |mut header| {
                            header.col(|ui| {
                                ui.strong("Chemin dans l'archive");
                            });
                            header.col(|ui| {
                                ui.strong("Taille");
                            });
                            header.col(|ui| {
                                ui.strong("Compressé");
                            });
                            header.col(|ui| {
                                ui.strong("Ratio");
                            });
                            header.col(|ui| {
                                ui.strong("Méthode");
                            });
                            header.col(|ui| {
                                ui.strong("CRC32");
                            });
                        })
                        .body(|body| {
                            body.rows(24.0, filtered.len(), |mut row| {
                                let (orig_idx, e) = &filtered[row.index()];
                                let is_sel = self.selected_indices.contains(orig_idx);
                                row.set_selected(is_sel);

                                row.col(|ui| {
                                    let icon = if e.is_dir {
                                        "📁"
                                    } else if e.encrypted {
                                        "🔒"
                                    } else {
                                        "📄"
                                    };
                                    let resp = ui.selectable_label(
                                        is_sel,
                                        format!("{icon} {}", e.path),
                                    );
                                    if resp.clicked() {
                                        self.selected_indices.clear();
                                        self.selected_indices.insert(*orig_idx);
                                        if !e.is_dir {
                                            preview_req = Some(e.path.clone());
                                        }
                                    }
                                });
                                row.col(|ui| {
                                    ui.label(if e.is_dir {
                                        "—".into()
                                    } else {
                                        format_bytes_fr(e.size)
                                    });
                                });
                                row.col(|ui| {
                                    ui.label(if e.is_dir {
                                        "—".into()
                                    } else {
                                        format_bytes_fr(e.compressed_size)
                                    });
                                });
                                row.col(|ui| {
                                    ui.label(if e.is_dir {
                                        "—".into()
                                    } else {
                                        format!("{:.0}%", e.ratio_pct())
                                    });
                                });
                                row.col(|ui| {
                                    ui.label(RichText::new(&e.method).color(palette.text_muted));
                                });
                                row.col(|ui| {
                                    ui.label(
                                        RichText::new(e.crc32_hex())
                                            .monospace()
                                            .size(11.5)
                                            .color(palette.text_muted),
                                    );
                                });
                            });
                        });

                    if let Some(entry_path) = preview_req {
                        self.load_preview(&path, &entry_path);
                    }
                }
            }
        });

        // Modals
        self.render_extract_dialog(&ctx);
        self.render_create_dialog(&ctx);
        self.render_job_modal(&ctx);
        self.render_integrity_modal(&ctx);
        self.render_new_folder_modal(&ctx);
        self.render_settings_modal(&ctx);
    }

    fn render_extract_dialog(&mut self, ctx: &egui::Context) {
        let mut launch: Option<(PathBuf, PathBuf, bool, bool, String)> = None;
        let mut close = false;
        let palette = self.skin.palette();

        if let Some(dlg) = &mut self.extract_dialog {
            egui::Window::new("Extraire l'archive — BloodyRAR")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(480.0)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(format!("Archive : {}", dlg.archive_path.display()))
                            .size(12.0)
                            .color(palette.text_muted),
                    );
                    ui.add_space(6.0);
                    ui.label("Dossier de destination :");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.destination).desired_width(360.0),
                        );
                        if ui.button("Parcourir...").clicked() {
                            if let Some(folder) = rfd::FileDialog::new()
                                .set_title("Choisir le dossier d'extraction")
                                .pick_folder()
                            {
                                dlg.destination = folder.display().to_string();
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.checkbox(
                        &mut dlg.create_subfolder,
                        "Créer un sous-dossier portant le nom de l'archive",
                    );
                    ui.checkbox(&mut dlg.overwrite, "Écraser les fichiers existants");
                    ui.checkbox(
                        &mut dlg.open_after,
                        "Ouvrir le dossier de destination une fois terminé",
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Mot de passe (optionnel) :");
                        ui.add(
                            egui::TextEdit::singleline(&mut dlg.password)
                                .password(true)
                                .desired_width(220.0),
                        );
                    });

                    ui.add_space(12.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        let ok_btn = egui::Button::new(
                            RichText::new("Extraire maintenant").color(Color32::WHITE).strong(),
                        )
                        .fill(palette.primary);
                        if ui.add(ok_btn).clicked() {
                            let mut dest = PathBuf::from(dlg.destination.trim());
                            if dlg.create_subfolder {
                                let stem = strip_archive_ext(
                                    &dlg.archive_path
                                        .file_name()
                                        .map(|s| s.to_string_lossy().to_string())
                                        .unwrap_or_else(|| "Archive".into()),
                                );
                                dest = dest.join(stem);
                            }
                            launch = Some((
                                dlg.archive_path.clone(),
                                dest,
                                dlg.overwrite,
                                dlg.open_after,
                                dlg.password.clone(),
                            ));
                            close = true;
                        }
                        if ui.button("Annuler").clicked() {
                            close = true;
                        }
                    });
                });
        }
        if close {
            self.extract_dialog = None;
        }
        if let Some((arc, dest, overwrite, open_after, pw)) = launch {
            self.archive_password = pw;
            self.start_extract_job(arc, dest, overwrite, open_after);
        }
    }

    fn render_create_dialog(&mut self, ctx: &egui::Context) {
        let mut launch: Option<(Vec<PathBuf>, PathBuf, CreateFormat, CompressionLevel, Option<String>)> = None;
        let mut close = false;
        let palette = self.skin.palette();

        if let Some(dlg) = &mut self.create_dialog {
            egui::Window::new("Créer une archive — BloodyRAR")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(510.0)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{} source(s) sélectionnée(s)", dlg.sources.len())).strong());
                        if ui.small_button("+ Fichiers").clicked() {
                            if let Some(files) = rfd::FileDialog::new().pick_files() {
                                dlg.sources.extend(files);
                            }
                        }
                        if ui.small_button("+ Dossier").clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                dlg.sources.push(folder);
                            }
                        }
                    });
                    egui::ScrollArea::vertical().max_height(80.0).show(ui, |ui| {
                        for s in &dlg.sources {
                            ui.label(RichText::new(s.display().to_string()).size(11.0).color(palette.text_muted));
                        }
                    });

                    ui.add_space(6.0);
                    ui.label("Nom de l'archive :");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut dlg.archive_base_name).desired_width(300.0));
                        ui.label(RichText::new(format!(".{}", dlg.format.ext())).strong().color(palette.primary_hover));
                    });

                    ui.label("Dossier de sortie :");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut dlg.output_dir).desired_width(360.0));
                        if ui.button("Parcourir...").clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                dlg.output_dir = folder.display().to_string();
                            }
                        }
                    });

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label("Format :");
                        egui::ComboBox::from_id_salt("create_fmt")
                            .selected_text(dlg.format.label())
                            .show_ui(ui, |ui| {
                                for f in [
                                    CreateFormat::Zip,
                                    CreateFormat::SevenZ,
                                    CreateFormat::TarGz,
                                    CreateFormat::TarZst,
                                    CreateFormat::Tar,
                                ] {
                                    ui.selectable_value(&mut dlg.format, f, f.label());
                                }
                            });
                    });

                    ui.horizontal(|ui| {
                        ui.label("Niveau :");
                        egui::ComboBox::from_id_salt("create_lvl")
                            .selected_text(dlg.level.label())
                            .show_ui(ui, |ui| {
                                for l in [
                                    CompressionLevel::Store,
                                    CompressionLevel::Fast,
                                    CompressionLevel::Normal,
                                    CompressionLevel::Best,
                                ] {
                                    ui.selectable_value(&mut dlg.level, l, l.label());
                                }
                            });
                    });

                    if dlg.format == CreateFormat::Zip {
                        ui.horizontal(|ui| {
                            ui.label("Chiffrement AES-256 (mot de passe optionnel) :");
                            ui.add(
                                egui::TextEdit::singleline(&mut dlg.password)
                                    .password(true)
                                    .desired_width(180.0),
                            );
                        });
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        let ok = egui::Button::new(
                            RichText::new("Créer l'archive").color(Color32::WHITE).strong(),
                        )
                        .fill(palette.primary);
                        if ui.add(ok).clicked() {
                            let base = dlg.archive_base_name.trim();
                            let file_name = if base.is_empty() {
                                format!("BloodyRAR_Archive.{}", dlg.format.ext())
                            } else {
                                format!("{base}.{}", dlg.format.ext())
                            };
                            let out = PathBuf::from(dlg.output_dir.trim()).join(file_name);
                            let pw = if dlg.password.is_empty() {
                                None
                            } else {
                                Some(dlg.password.clone())
                            };
                            launch = Some((dlg.sources.clone(), out, dlg.format, dlg.level, pw));
                            close = true;
                        }
                        if ui.button("Annuler").clicked() {
                            close = true;
                        }
                    });
                });
        }
        if close {
            self.create_dialog = None;
        }
        if let Some((sources, out, fmt, lvl, pw)) = launch {
            self.start_create_job(sources, out, fmt, lvl, pw);
        }
    }

    fn render_job_modal(&mut self, ctx: &egui::Context) {
        let mut close_job = false;
        let mut refresh_after = false;
        let mut finished_report: Option<IntegrityReport> = None;
        let palette = self.skin.palette();
        let time_secs = ctx.input(|i| i.time);

        if let Some(job) = &mut self.active_job {
            let tr = &job.tracker;
            let finished = tr.finished.load(Ordering::Relaxed);
            let prog = tr.progress_fraction();
            let status = tr.status_message.lock().map(|g| g.clone()).unwrap_or_default();
            let cur = tr.current_item.lock().map(|g| g.clone()).unwrap_or_default();
            let err = tr.error_message.lock().ok().and_then(|g| g.clone());
            let fd = tr.files_done.load(Ordering::Relaxed);
            let ft = tr.files_total.load(Ordering::Relaxed);
            let bd = tr.bytes_done.load(Ordering::Relaxed);
            let elapsed = job.started_at.elapsed().as_secs_f64().max(0.05);
            let mbps = (bd as f64 / (1024.0 * 1024.0)) / elapsed;

            if finished && err.is_none() && job.open_dest_after && !job.opened_dest_once {
                job.opened_dest_once = true;
                if let Some(rp) = tr.result_path.lock().ok().and_then(|g| g.clone()) {
                    let _ = open::that(&rp);
                }
            }

            if finished {
                if let Some(rep) = tr.report.lock().ok().and_then(|mut g| g.take()) {
                    finished_report = Some(rep);
                    close_job = true;
                }
            }

            if !close_job {
                egui::Window::new(&job.title)
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                    .default_width(470.0)
                    .show(ctx, |ui| {
                        ui.label(RichText::new(&job.subtitle).size(11.5).color(palette.text_muted));
                        ui.add_space(6.0);
                        let lbl = if finished && err.is_none() {
                            "100% — Terminé".into()
                        } else if err.is_some() {
                            "Erreur".into()
                        } else {
                            format!("{:.0}% • {fd}/{ft} fichiers • {:.1} Mo/s", prog * 100.0, mbps)
                        };
                        paint_crimson_liquid_bar(
                            ui,
                            if finished && err.is_none() { 1.0 } else { prog },
                            time_secs,
                            self.skin,
                            &lbl,
                        );
                        if !finished {
                            ctx.request_repaint();
                        }
                        ui.add_space(6.0);
                        if let Some(e) = &err {
                            ui.label(RichText::new(e).color(palette.danger).strong());
                        } else {
                            ui.label(RichText::new(&status).color(if finished { palette.success } else { palette.text }));
                            if !cur.is_empty() && !finished {
                                ui.label(RichText::new(cur).monospace().size(11.0).color(palette.text_muted));
                            }
                        }
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if !finished {
                                if ui.button("Annuler").clicked() {
                                    tr.cancelled.store(true, Ordering::SeqCst);
                                }
                            } else {
                                if let Some(rp) = tr.result_path.lock().ok().and_then(|g| g.clone()) {
                                    let open_target = if rp.is_dir() {
                                        rp
                                    } else {
                                        rp.parent().map(Path::to_path_buf).unwrap_or(rp)
                                    };
                                    if ui.button("Ouvrir le dossier").clicked() {
                                        let _ = open::that(&open_target);
                                    }
                                }
                                if ui.button("Fermer").clicked() {
                                    close_job = true;
                                    refresh_after = true;
                                }
                            }
                        });
                    });
            }
        }

        if close_job {
            self.active_job = None;
        }
        if let Some(rep) = finished_report {
            self.integrity_modal = Some(rep);
        }
        if refresh_after {
            self.refresh_current_view();
        }
    }

    fn render_integrity_modal(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let palette = self.skin.palette();
        if let Some(rep) = &self.integrity_modal {
            egui::Window::new("Rapport d'intégrité CRC32 & Zip-Slip")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(450.0)
                .show(ctx, |ui| {
                    let headline = if rep.ok() {
                        format!("✓ Archive saine : {}", rep.archive_name)
                    } else {
                        format!("⚠ Anomalies détectées : {}", rep.archive_name)
                    };
                    ui.label(
                        RichText::new(headline)
                            .strong()
                            .size(14.5)
                            .color(if rep.ok() { palette.success } else { palette.danger }),
                    );
                    ui.add_space(6.0);
                    ui.label(format!("Format : {}", rep.format));
                    ui.label(format!("Fichiers vérifiés : {} / {}", rep.passed_files, rep.total_files));
                    ui.label(format!("Volume contrôlé : {}", format_bytes_fr(rep.total_bytes)));
                    ui.label(format!("Durée : {} ms", rep.elapsed_ms));
                    if !rep.warnings.is_empty() {
                        ui.add_space(6.0);
                        ui.separator();
                        for w in &rep.warnings {
                            ui.label(RichText::new(format!("• {w}")).color(palette.warning));
                        }
                    }
                    ui.add_space(10.0);
                    if ui.button("Fermer").clicked() {
                        close = true;
                    }
                });
        }
        if close {
            self.integrity_modal = None;
        }
    }

    fn render_new_folder_modal(&mut self, ctx: &egui::Context) {
        let mut create_name: Option<String> = None;
        let mut close = false;
        if let Some(name) = &mut self.new_folder_modal {
            egui::Window::new("Nouveau dossier")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(name)
                            .hint_text("Nom du dossier")
                            .desired_width(260.0),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Créer").clicked() && !name.trim().is_empty() {
                            create_name = Some(name.trim().to_string());
                            close = true;
                        }
                        if ui.button("Annuler").clicked() {
                            close = true;
                        }
                    });
                });
        }
        if close {
            self.new_folder_modal = None;
        }
        if let Some(folder_name) = create_name {
            if let ViewContext::Disk(dir) = &self.view {
                match fs::create_dir_all(dir.join(&folder_name)) {
                    Ok(_) => {
                        self.toast = Some((format!("Dossier '{folder_name}' créé."), false));
                        self.refresh_current_view();
                    }
                    Err(e) => self.toast = Some((format!("Erreur : {e}"), true)),
                }
            }
        }
    }

    fn render_settings_modal(&mut self, ctx: &egui::Context) {
        if !self.show_settings_modal {
            return;
        }
        let mut open = self.show_settings_modal;
        let palette = self.skin.palette();

        egui::Window::new("Intégration OS & Mises à jour automatiques")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.label(RichText::new("Menu contextuel système").strong().size(14.0));
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if self.shell_status.classic_menu_installed {
                            "● Menu classique actif"
                        } else {
                            "○ Menu classique inactif"
                        })
                        .size(12.0)
                        .color(if self.shell_status.classic_menu_installed {
                            palette.success
                        } else {
                            palette.text_muted
                        }),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(if self.shell_status.modern_menu_installed {
                            "● Menu principal Win11 / Natif actif"
                        } else {
                            "○ Menu principal Win11 / Natif inactif"
                        })
                        .size(12.0)
                        .color(if self.shell_status.modern_menu_installed {
                            palette.success
                        } else {
                            palette.text_muted
                        }),
                    );
                });
                ui.label(
                    RichText::new(&self.shell_status.details)
                        .size(11.5)
                        .color(palette.text_muted),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let reg_btn = egui::Button::new(
                        RichText::new("Enregistrer / Réparer le menu contextuel")
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(palette.primary);
                    if ui.add(reg_btn).clicked() {
                        match shell_integration::register_shell_integration() {
                            Ok(m) => self.shell_feedback = Some(m),
                            Err(e) => self.shell_feedback = Some(format!("Erreur : {e}")),
                        }
                        self.shell_status = shell_integration::inspect_shell_integration();
                    }
                    if ui.button("Désinstaller le menu").clicked() {
                        match shell_integration::unregister_shell_integration() {
                            Ok(m) => self.shell_feedback = Some(m),
                            Err(e) => self.shell_feedback = Some(format!("Erreur : {e}")),
                        }
                        self.shell_status = shell_integration::inspect_shell_integration();
                    }
                    #[cfg(target_os = "windows")]
                    if ui.button("Redémarrer Explorer").clicked() {
                        shell_integration::restart_windows_explorer();
                        self.shell_feedback = Some("Explorateur Windows relancé.".into());
                    }
                });
                if let Some(fb) = &self.shell_feedback {
                    ui.add_space(4.0);
                    ui.label(RichText::new(fb).size(11.5).color(palette.success));
                }

                ui.add_space(12.0);
                ui.separator();
                ui.add_space(8.0);

                ui.label(RichText::new("Mises à jour automatiques (GitHub Releases + SHA-256)").strong().size(14.0));
                ui.label(
                    RichText::new(format!("Version installée : BloodyRAR v{CURRENT_VERSION}"))
                        .size(12.0)
                        .color(palette.text_muted),
                );
                ui.add_space(4.0);

                let upd = self
                    .update_state
                    .lock()
                    .map(|g| g.clone())
                    .unwrap_or(UpdateStatus::Idle);
                match upd {
                    UpdateStatus::Idle => {
                        ui.label("Vérification automatique active au démarrage.");
                    }
                    UpdateStatus::Checking => {
                        ui.label("Recherche d'une nouvelle version sur GitHub...");
                    }
                    UpdateStatus::UpToDate(v) => {
                        ui.label(
                            RichText::new(format!("✓ BloodyRAR v{v} est à jour."))
                                .color(palette.success),
                        );
                    }
                    UpdateStatus::Available(info) => {
                        ui.label(
                            RichText::new(format!(
                                "Nouvelle version {} ({}) disponible",
                                info.tag_name, info.asset_name
                            ))
                            .color(palette.primary_hover)
                            .strong(),
                        );
                        if !info.release_notes.trim().is_empty() {
                            let preview_notes: String =
                                info.release_notes.chars().take(240).collect();
                            ui.label(
                                RichText::new(preview_notes)
                                    .size(11.0)
                                    .color(palette.text_muted),
                            );
                        }
                        if ui.button("Installer la mise à jour maintenant").clicked() {
                            updater::spawn_download_and_install(
                                info,
                                Arc::clone(&self.update_state),
                                Arc::clone(&self.should_exit_for_update),
                            );
                        }
                    }
                    UpdateStatus::Downloading {
                        version,
                        bytes_done,
                        bytes_total,
                    } => {
                        ui.label(format!(
                            "Téléchargement v{version} : {} / {}",
                            format_bytes_fr(bytes_done),
                            format_bytes_fr(bytes_total)
                        ));
                    }
                    UpdateStatus::ReadyToRestart {
                        version,
                        installer_path,
                        message,
                    } => {
                        ui.label(
                            RichText::new(format!("v{version} — {message}")).color(palette.success),
                        );
                        ui.label(
                            RichText::new(installer_path.display().to_string())
                                .monospace()
                                .size(10.5)
                                .color(palette.text_muted),
                        );
                    }
                    UpdateStatus::Error(e) => {
                        ui.label(RichText::new(e).color(palette.danger));
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Vérifier les mises à jour maintenant").clicked() {
                        updater::spawn_update_check(Arc::clone(&self.update_state));
                    }
                    if ui.button("Page GitHub Releases").clicked() {
                        let _ = open::that("https://github.com/t12lve/BloodyRAR/releases");
                    }
                });
            });

        self.show_settings_modal = open;
    }
}

impl eframe::App for BloodyRarApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.applied_skin != Some(self.skin) {
            theme::apply_skin(ui.ctx(), self.skin);
            self.applied_skin = Some(self.skin);
        }

        if self.should_exit_for_update.load(Ordering::Relaxed) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if self.compact_mode {
            self.render_compact_window(ui);
        } else {
            self.render_manager(ui);
        }
    }
}

fn load_logo_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = image::load_from_memory(LOGO_PNG_BYTES).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_img = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture("bloodyrar_logo", color_img, egui::TextureOptions::LINEAR))
}

pub fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(LOGO_PNG_BYTES).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width: w,
        height: h,
    })
}

fn format_hex_dump(bytes: &[u8]) -> String {
    let mut out = String::new();
    for (row_idx, chunk) in bytes.chunks(16).enumerate() {
        out.push_str(&format!("{:08X}  ", row_idx * 16));
        for i in 0..16 {
            if let Some(b) = chunk.get(i) {
                out.push_str(&format!("{b:02X} "));
            } else {
                out.push_str("   ");
            }
            if i == 7 {
                out.push(' ');
            }
        }
        out.push_str(" |");
        for &b in chunk {
            if (0x20..=0x7E).contains(&b) {
                out.push(b as char);
            } else {
                out.push('.');
            }
        }
        out.push_str("|\n");
    }
    out
}
