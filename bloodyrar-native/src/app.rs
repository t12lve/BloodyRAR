use crate::archive::{
    self, ArchiveEntryInfo, CompressionLevel, CreateFormat, IntegrityReport, ProgressTracker,
    default_archive_base, format_bytes_fr, is_archive_path, strip_archive_ext, unique_output_path,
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
use std::sync::mpsc::{self, Receiver, TryRecvError};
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
        entries: Arc<Vec<ArchiveEntryInfo>>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewTab {
    Text,
    Hex,
}

/// Ce qu'il faut pour relancer une tâche avec un autre mot de passe.
#[derive(Clone)]
enum JobSpec {
    Extract {
        archive: PathBuf,
        dest: PathBuf,
        overwrite: bool,
        open_after: bool,
    },
    Test(PathBuf),
    Create,
}

/// État de l'intégration système, rempli par un thread secondaire.
#[derive(Default)]
struct ShellPanel {
    status: Option<ShellIntegrationStatus>,
    feedback: Option<String>,
    busy: bool,
}

type ListResult = Result<Vec<ArchiveEntryInfo>, String>;

struct ActiveJob {
    spec: JobSpec,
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
    disk_entries: Arc<Vec<DiskEntry>>,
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

    delete_modal: Option<Vec<PathBuf>>,
    /// Archive dont le sommaire est chiffré : (chemin, message d'erreur).
    password_prompt: Option<(PathBuf, String)>,

    ctx: egui::Context,
    file_dialog: rfd::FileDialog,
    quick_dirs: Vec<(&'static str, PathBuf)>,
    drives: Arc<Mutex<Vec<PathBuf>>>,
    pending_open: Option<(PathBuf, Receiver<ListResult>)>,
    pending_preview: Option<Receiver<Result<Vec<u8>, String>>>,
    pending_delete: Option<Receiver<Result<(), String>>>,

    shell_panel: Arc<Mutex<ShellPanel>>,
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
            updater::spawn_update_check(Arc::clone(&update_state), cc.egui_ctx.clone());
        }

        let mut app = Self {
            skin: BloodySkin::Dracula,
            applied_skin: None,
            logo_texture,
            compact_mode,
            view: ViewContext::Disk(default_dir.clone()),
            disk_entries: Arc::default(),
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
            delete_modal: None,
            password_prompt: None,
            ctx: cc.egui_ctx.clone(),
            file_dialog: rfd::FileDialog::new().set_parent(cc),
            quick_dirs: [
                ("Bureau", dirs::desktop_dir()),
                ("Téléchargements", dirs::download_dir()),
                ("Accueil", dirs::home_dir()),
            ]
            .into_iter()
            .filter_map(|(label, dir)| Some((label, dir?)))
            .collect(),
            drives: Arc::default(),
            pending_open: None,
            pending_preview: None,
            pending_delete: None,
            shell_panel: Arc::default(),
            toast: None,
            update_state,
            should_exit_for_update,
        };

        if !compact_mode {
            app.refresh_drives();
        }
        // L'Explorateur nous lance en arrière-plan : on demande le premier plan.
        cc.egui_ctx
            .send_viewport_cmd(egui::ViewportCommand::Focus);

        match mode {
            LaunchMode::Manager(Some(p)) => {
                if p.is_file() && is_archive_path(&p) {
                    if let Some(parent) = p.parent() {
                        app.navigate_disk(parent.to_path_buf());
                    }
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
                if let Some(parent) = arc_path.parent() {
                    app.navigate_disk(parent.to_path_buf());
                }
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
                    let out = unique_output_path(&parent, &default_archive_base(first), "zip");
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
                self.disk_entries = Arc::new(entries);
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

    /// Lit le sommaire dans un thread : un gros .tar.gz doit être décompressé en entier pour être listé.
    fn open_archive_path(&mut self, path: PathBuf) {
        let (tx, rx) = mpsc::channel();
        let (target, pw, ctx) = (path.clone(), self.password(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(guarded(|| archive::list_archive(&target, pw.as_deref())));
            ctx.request_repaint();
        });
        self.toast = Some((format!("Lecture de {}...", path.display()), false));
        self.pending_open = Some((path, rx));
    }

    fn password(&self) -> Option<String> {
        (!self.archive_password.is_empty()).then(|| self.archive_password.clone())
    }

    /// Récupère les résultats des threads secondaires, sans jamais bloquer l'affichage.
    fn poll_background(&mut self) {
        if let Some((path, rx)) = &self.pending_open {
            if let Some(res) = poll(rx) {
                let path = path.clone();
                self.pending_open = None;
                match res {
                    Ok(entries) => {
                        self.path_input = path.display().to_string();
                        self.view = ViewContext::Archive {
                            path,
                            entries: Arc::new(entries),
                        };
                        self.selected_indices.clear();
                        self.close_preview();
                        self.toast = None;
                    }
                    Err(e) if needs_password(&e) && self.extract_dialog.is_none() => {
                        self.toast = None;
                        self.password_prompt = Some((path, e));
                    }
                    Err(e) => self.toast = Some((e, true)),
                }
            }
        }
        if let Some(res) = self.pending_preview.as_ref().and_then(poll) {
            self.pending_preview = None;
            match res {
                Ok(bytes) => self.preview_bytes = Some(bytes),
                Err(e) => self.preview_error = Some(e),
            }
        }
        if let Some(res) = self.pending_delete.as_ref().and_then(poll) {
            self.pending_delete = None;
            self.refresh_current_view();
            self.toast = Some(match res {
                Ok(()) => ("Élément(s) placé(s) dans la corbeille.".into(), false),
                Err(e) => (format!("Suppression impossible : {e}"), true),
            });
        }
    }

    fn close_preview(&mut self) {
        self.pending_preview = None;
        self.preview_entry_name = None;
        self.preview_bytes = None;
        self.preview_error = None;
    }

    /// Un lecteur réseau déconnecté peut bloquer plusieurs secondes : jamais sur le thread d'affichage.
    fn refresh_drives(&self) {
        #[cfg(target_os = "windows")]
        {
            let (drives, ctx) = (Arc::clone(&self.drives), self.ctx.clone());
            std::thread::spawn(move || {
                let found = ('C'..='Z')
                    .map(|l| PathBuf::from(format!("{l}:\\")))
                    .filter(|d| d.exists())
                    .collect();
                if let Ok(mut g) = drives.lock() {
                    *g = found;
                }
                ctx.request_repaint();
            });
        }
    }

    /// Exécute une opération d'intégration système (PowerShell, UAC) hors du thread d'affichage.
    fn run_shell_task(&self, action: Option<fn() -> Result<String, String>>) {
        if let Ok(mut g) = self.shell_panel.lock() {
            if g.busy {
                return;
            }
            g.busy = true;
        }
        let (panel, ctx) = (Arc::clone(&self.shell_panel), self.ctx.clone());
        std::thread::spawn(move || {
            let feedback = action.map(|f| guarded(f).unwrap_or_else(|e| format!("Erreur : {e}")));
            let status = guarded(|| Ok(shell_integration::inspect_shell_integration())).ok();
            if let Ok(mut g) = panel.lock() {
                g.status = status;
                if feedback.is_some() {
                    g.feedback = feedback;
                }
                g.busy = false;
            }
            ctx.request_repaint();
        });
    }

    fn go_up(&mut self) {
        match &self.view {
            ViewContext::Disk(dir) => {
                if let Some(parent) = dir.parent() {
                    self.navigate_disk(parent.to_path_buf());
                }
            }
            ViewContext::Archive { path, .. } => {
                if let Some(parent) = path.parent() {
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
        let first = sources.first().cloned().unwrap_or_default();
        let output_dir = match (first.parent(), &self.view) {
            (Some(p), _) if !p.as_os_str().is_empty() => p.to_path_buf(),
            (_, ViewContext::Disk(d)) => d.clone(),
            (_, ViewContext::Archive { path, .. }) => {
                path.parent().map(Path::to_path_buf).unwrap_or_default()
            }
        };
        // Nom libre par défaut, pour ne pas proposer d'écraser une archive (ou la source elle-même).
        let proposed = unique_output_path(&output_dir, &default_archive_base(&first), "zip");
        let base_name = proposed
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        self.create_dialog = Some(CreateDialogState {
            sources,
            output_dir: output_dir.display().to_string(),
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
        let pw = self.password();
        let title = format!(
            "Extraction — {}",
            archive_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        );
        let subtitle = format!("Destination : {}", dest_dir.display());
        let spec = JobSpec::Extract {
            archive: archive_path.clone(),
            dest: dest_dir.clone(),
            overwrite,
            open_after,
        };
        self.spawn_job(spec, title, subtitle, open_after, move |tr| {
            archive::extract_archive(&archive_path, &dest_dir, pw.as_deref(), overwrite, tr)
                .map(|_| ())
        });
    }

    fn spawn_job(
        &mut self,
        spec: JobSpec,
        title: String,
        subtitle: String,
        open_dest_after: bool,
        work: impl FnOnce(&Arc<ProgressTracker>) -> Result<(), String> + Send + 'static,
    ) {
        self.toast = None;
        let tracker = ProgressTracker::new();
        let (tr, ctx) = (Arc::clone(&tracker), self.ctx.clone());
        std::thread::spawn(move || {
            if let Err(e) = guarded(|| work(&tr)) {
                tr.fail(e);
            }
            ctx.request_repaint();
        });
        self.active_job = Some(ActiveJob {
            spec,
            title,
            subtitle,
            tracker,
            open_dest_after,
            opened_dest_once: false,
            started_at: std::time::Instant::now(),
        });
    }

    fn retry_job(&mut self, spec: JobSpec) {
        match spec {
            JobSpec::Extract {
                archive,
                dest,
                overwrite,
                open_after,
            } => self.start_extract_job(archive, dest, overwrite, open_after),
            JobSpec::Test(archive) => self.start_test_job(archive),
            JobSpec::Create => {}
        }
    }

    fn start_test_job(&mut self, archive_path: PathBuf) {
        let pw = self.password();
        let title = format!(
            "Test CRC32 & Zip-Slip — {}",
            archive_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        );
        let subtitle = archive_path.display().to_string();

        let spec = JobSpec::Test(archive_path.clone());
        self.spawn_job(spec, title, subtitle, false, move |tr| {
            archive::test_archive(&archive_path, pw.as_deref(), tr).map(|_| ())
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
        let title = format!(
            "Compression ({}) — {}",
            format.ext().to_uppercase(),
            out_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        );
        let subtitle = format!("Sortie : {}", out_path.display());

        self.spawn_job(JobSpec::Create, title, subtitle, false, move |tr| {
            archive::create_archive(&sources, &out_path, format, level, password.as_deref(), tr)
                .map(|_| ())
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
        self.close_preview();
        self.preview_entry_name = Some(entry_path.to_string());
        let (tx, rx) = mpsc::channel();
        let (archive, entry) = (archive_path.to_path_buf(), entry_path.to_string());
        let (pw, ctx) = (self.password(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(guarded(|| {
                archive::preview_entry(&archive, &entry, pw.as_deref(), 256 * 1024)
            }));
            ctx.request_repaint();
        });
        self.pending_preview = Some(rx);
    }

    fn render_compact_window(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let palette = self.skin.palette();
        let time_secs = ctx.input(|i| i.time);

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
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
                        ui.add(
                            egui::Label::new(
                                RichText::new(title)
                                    .strong()
                                    .size(15.5)
                                    .color(palette.text),
                            )
                            .truncate(),
                        );
                        if let Some(job) = &self.active_job {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&job.subtitle)
                                        .size(11.5)
                                        .color(palette.text_muted),
                                )
                                .truncate(),
                            );
                        }
                    });
                });

                ui.add_space(10.0);

                let mut switch_to_manager = false;
                let mut retry: Option<JobSpec> = None;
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

                    let fill = if err.is_some() { 0.0 } else if finished { 1.0 } else { prog };
                    paint_crimson_liquid_bar(ui, fill, time_secs, self.skin, &bar_label);
                    if !finished {
                        ctx.request_repaint();
                    }

                    ui.add_space(8.0);
                    if let Some(e) = &err {
                        ui.label(RichText::new(e).color(palette.danger).strong());
                        if password_retry(ui, &job.spec, &mut self.archive_password) {
                            retry = Some(job.spec.clone());
                        }
                    } else {
                        ui.label(RichText::new(&status).color(if finished { palette.success } else { palette.text }));
                        if !cur.is_empty() && !finished {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("En cours : {cur}"))
                                        .monospace()
                                        .size(11.5)
                                        .color(palette.text_muted),
                                )
                                .truncate(),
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
                if let Some(spec) = retry {
                    self.retry_job(spec);
                }
                if switch_to_manager {
                    self.compact_mode = false;
                    let dir = self.active_job.take().and_then(|j| match j.spec {
                        JobSpec::Extract { dest, .. } => Some(dest),
                        JobSpec::Test(p) => p.parent().map(Path::to_path_buf),
                        JobSpec::Create => {
                            let out = j.tracker.result_path.lock().ok()?.clone()?;
                            out.parent().map(Path::to_path_buf)
                        }
                    });
                    self.refresh_drives();
                    match dir {
                        Some(d) if d.is_dir() => self.navigate_disk(d),
                        _ => self.refresh_current_view(),
                    }
                    grow_to_manager(&ctx);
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
                                self.ctx.clone(),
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
        if !dropped.is_empty() && self.active_job.is_none() {
            if dropped.len() == 1 && dropped[0].is_file() && is_archive_path(&dropped[0]) {
                self.open_archive_path(dropped[0].clone());
            } else {
                self.open_create_dialog(dropped);
            }
        }

        // Une seule tâche à la fois : en lancer une seconde abandonnerait la première sans l'annuler.
        if self.active_job.is_some() {
            ui.disable();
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
                        } else if let Some(files) = self.file_dialog.clone()
                            .set_title("Sélectionner des fichiers à compresser")
                            .pick_files()
                        {
                            self.open_create_dialog(files);
                        }
                    }

                    let active_arc = self.current_archive_path();
                    // Bouton par bouton : un `add_enabled_ui` groupé ne passe pas à la ligne
                    // et écrase le texte quand la fenêtre est étroite.
                    let has_arc = active_arc.is_some();
                    let button = |ui: &mut egui::Ui, label: &str| {
                        ui.add_enabled(has_arc, egui::Button::new(label)).clicked()
                    };
                    if button(ui, "Extraire vers...") {
                        if let Some(arc) = active_arc.clone() {
                            self.open_extract_dialog(arc);
                        }
                    }
                    if button(ui, "Extraire ici") {
                        if let Some(arc) = active_arc.clone() {
                            let dest = arc
                                .parent()
                                .map(Path::to_path_buf)
                                .unwrap_or_else(|| PathBuf::from("."));
                            self.start_extract_job(arc, dest, true, false);
                        }
                    }
                    if button(ui, "Tester") {
                        if let Some(arc) = active_arc.clone() {
                            self.start_test_job(arc);
                        }
                    }

                    if ui.button("Ouvrir archive...").clicked() {
                        if let Some(file) = self.file_dialog.clone()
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
                        let delete = egui::Button::new("Supprimer");
                        if ui.add_enabled(!sel.is_empty(), delete).clicked() {
                            self.delete_modal = Some(sel);
                        }
                    }

                    ui.separator();
                    if ui.button("Menu OS & MAJ").clicked() {
                        self.run_shell_task(None);
                        self.show_settings_modal = true;
                    }
                    egui::ComboBox::from_id_salt("skin")
                        .selected_text(self.skin.label())
                        .width(90.0)
                        .show_ui(ui, |ui| {
                            for skin in [
                                BloodySkin::Dracula,
                                BloodySkin::Obsidian,
                                BloodySkin::Parchment,
                            ] {
                                ui.selectable_value(&mut self.skin, skin, skin.label());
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

                ui.horizontal_wrapped(|ui| {
                    if ui.button("⬆ Parent").clicked() {
                        self.go_up();
                    }
                    if ui.button("↻").on_hover_text("Actualiser").clicked() {
                        self.refresh_drives();
                        self.refresh_current_view();
                    }

                    // Quick OS directories + drives
                    let mut go_to: Option<PathBuf> = None;
                    for (label, dir) in &self.quick_dirs {
                        if ui.button(*label).clicked() {
                            go_to = Some(dir.clone());
                        }
                    }
                    let drives = self.drives.lock().map(|g| g.clone()).unwrap_or_default();
                    for drive in drives {
                        if ui.button(drive.display().to_string()).clicked() {
                            go_to = Some(drive);
                        }
                    }
                    if let Some(dir) = go_to {
                        self.navigate_disk(dir);
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.path_input)
                            .desired_width((ui.available_width() - 230.0).max(120.0))
                            .hint_text("Chemin d'un dossier ou d'une archive (.zip, .rar, .7z...)"),
                    );
                    let entered =
                        resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button("Aller").clicked() || entered {
                        let p = PathBuf::from(self.path_input.trim());
                        if p.is_file() && is_archive_path(&p) {
                            self.open_archive_path(p);
                        } else if p.is_dir() {
                            self.navigate_disk(p);
                        } else {
                            self.toast = Some((format!("Chemin introuvable : {}", p.display()), true));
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
                        let color = if *is_err { palette.danger } else { palette.success };
                        ui.add(egui::Label::new(RichText::new(msg).size(11.5).color(color)).truncate());
                    }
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
                            if ui.button("×").clicked() {
                                self.close_preview();
                            }
                        });
                    });
                    if let Some(name) = &self.preview_entry_name {
                        ui.add(
                            egui::Label::new(
                                RichText::new(name)
                                    .monospace()
                                    .size(11.5)
                                    .color(palette.text_muted),
                            )
                            .truncate(),
                        );
                    }
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut self.preview_tab, PreviewTab::Text, "Texte UTF-8");
                        ui.selectable_value(&mut self.preview_tab, PreviewTab::Hex, "Hexadécimal");
                    });
                    ui.separator();
                    egui::ScrollArea::both().show(ui, |ui| {
                        if self.pending_preview.is_some() {
                            ui.spinner();
                        } else if let Some(err) = &self.preview_error {
                            ui.label(RichText::new(err).color(palette.danger));
                        } else if let Some(bytes) = &self.preview_bytes {
                            match self.preview_tab {
                                PreviewTab::Text => {
                                    let text = printable_text(bytes);
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(text).monospace().size(11.5),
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

                    let disk_entries = Arc::clone(&self.disk_entries);
                    let filtered: Vec<(usize, &DiskEntry)> = disk_entries
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| {
                            filter_lower.is_empty()
                                || e.name.to_ascii_lowercase().contains(&filter_lower)
                        })
                        .collect();

                    TableBuilder::new(ui)
                        .striped(true)
                        .resizable(true)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .column(Column::exact(28.0))
                        .column(Column::remainder().at_least(220.0).clip(true).resizable(false))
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
                                let (orig_idx, entry) = (&filtered[row.index()].0, filtered[row.index()].1);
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
                                        "📦"
                                    } else {
                                        "📄"
                                    };
                                    let color = if entry.is_archive {
                                        palette.primary_hover
                                    } else {
                                        palette.text
                                    };
                                    let text =
                                        RichText::new(format!("{icon} {}", entry.name)).color(color);
                                    let resp =
                                        ui.add(egui::Button::selectable(is_sel, text).truncate());
                                    if resp.clicked() {
                                        if ui.input(|i| i.modifiers.command) {
                                            if !self.selected_indices.remove(orig_idx) {
                                                self.selected_indices.insert(*orig_idx);
                                            }
                                        } else {
                                            self.selected_indices.clear();
                                            self.selected_indices.insert(*orig_idx);
                                        }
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
                        let out = unique_output_path(&parent, &default_archive_base(&t), "zip");
                        self.start_create_job(vec![t], out, CreateFormat::Zip, CompressionLevel::Normal, None);
                    }
                }
                ViewContext::Archive { path, entries, .. } => {
                    let mut preview_req: Option<String> = None;

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Mot de passe archive (si chiffrée) :")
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

                    let filtered: Vec<(usize, &ArchiveEntryInfo)> = entries
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| {
                            filter_lower.is_empty()
                                || e.path.to_ascii_lowercase().contains(&filter_lower)
                        })
                        .collect();

                    TableBuilder::new(ui)
                        .striped(true)
                        .resizable(true)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .column(Column::remainder().at_least(240.0).clip(true).resizable(false))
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
                                let (orig_idx, e) = (&filtered[row.index()].0, filtered[row.index()].1);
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
                                    let text = format!("{icon} {}", e.path);
                                    let resp =
                                        ui.add(egui::Button::selectable(is_sel, text).truncate());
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
                                        format!("{:.0}%", e.ratio_pct().round().max(0.0) + 0.0)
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
        self.render_delete_modal(&ctx);
        self.render_password_prompt(&ctx);
    }

    fn render_password_prompt(&mut self, ctx: &egui::Context) {
        let Some((path, error)) = &self.password_prompt else {
            return;
        };
        let palette = self.skin.palette();
        let (mut open, mut close) = (false, false);
        egui::Window::new("Mot de passe requis")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.add(egui::Label::new(path.file_name().unwrap_or_default().to_string_lossy()).truncate());
                ui.label(RichText::new(error).size(11.5).color(palette.danger));
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.archive_password)
                        .password(true)
                        .desired_width(260.0),
                );
                let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if !field.lost_focus() && ui.memory(|m| m.focused().is_none()) {
                    field.request_focus();
                }
                ui.horizontal(|ui| {
                    open = ui.button("Ouvrir").clicked() || entered;
                    close = ui.button("Annuler").clicked();
                });
            });
        if open {
            if let Some((path, _)) = self.password_prompt.take() {
                self.open_archive_path(path);
            }
        } else if close {
            self.password_prompt = None;
            self.archive_password.clear();
        }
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
                            if let Some(folder) = self.file_dialog.clone()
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
                            if let Some(files) = self.file_dialog.clone().pick_files() {
                                dlg.sources.extend(files);
                            }
                        }
                        if ui.small_button("+ Dossier").clicked() {
                            if let Some(folder) = self.file_dialog.clone().pick_folder() {
                                dlg.sources.push(folder);
                            }
                        }
                    });
                    egui::ScrollArea::vertical().max_height(80.0).show(ui, |ui| {
                        for s in dlg.sources.iter().take(200) {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(s.display().to_string())
                                        .size(11.0)
                                        .color(palette.text_muted),
                                )
                                .truncate(),
                            );
                        }
                        if dlg.sources.len() > 200 {
                            ui.label(format!("… et {} autres", dlg.sources.len() - 200));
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
                            if let Some(folder) = self.file_dialog.clone().pick_folder() {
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

                    let ext = dlg.format.ext();
                    let base = dlg.archive_base_name.trim();
                    let base = base.strip_suffix(&format!(".{ext}")).unwrap_or(base);
                    let out = PathBuf::from(dlg.output_dir.trim()).join(format!(
                        "{}.{ext}",
                        if base.is_empty() { "BloodyRAR_Archive" } else { base }
                    ));
                    let replaces = out.exists();
                    if replaces {
                        ui.label(
                            RichText::new("⚠ Une archive de ce nom existe déjà : elle sera remplacée.")
                                .color(palette.warning),
                        );
                    }

                    ui.add_space(12.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        let ok = egui::Button::new(
                            RichText::new(if replaces { "Remplacer l'archive" } else { "Créer l'archive" })
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(palette.primary);
                        if ui.add_enabled(!dlg.sources.is_empty(), ok).clicked() {
                            let pw = if dlg.password.is_empty() || dlg.format != CreateFormat::Zip {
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
        let mut retry: Option<JobSpec> = None;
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
                            if err.is_some() { 0.0 } else if finished { 1.0 } else { prog },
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
                            if password_retry(ui, &job.spec, &mut self.archive_password) {
                                retry = Some(job.spec.clone());
                            }
                        } else {
                            ui.label(RichText::new(&status).color(if finished { palette.success } else { palette.text }));
                            if !cur.is_empty() && !finished {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(cur).monospace().size(11.0).color(palette.text_muted),
                                    )
                                    .truncate(),
                                );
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
        if let Some(spec) = retry {
            self.retry_job(spec);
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
                        format!("✔ Archive saine : {}", rep.archive_name)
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
        let (shell_status, shell_feedback, shell_busy) = self
            .shell_panel
            .lock()
            .map(|g| (g.status.clone(), g.feedback.clone(), g.busy))
            .unwrap_or_default();
        let shell_status = shell_status.unwrap_or_default();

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
                        RichText::new(if shell_status.classic_menu_installed {
                            "● Menu classique actif"
                        } else {
                            "○ Menu classique inactif"
                        })
                        .size(12.0)
                        .color(if shell_status.classic_menu_installed {
                            palette.success
                        } else {
                            palette.text_muted
                        }),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(if shell_status.modern_menu_installed {
                            "● Menu principal Win11 / Natif actif"
                        } else {
                            "○ Menu principal Win11 / Natif inactif"
                        })
                        .size(12.0)
                        .color(if shell_status.modern_menu_installed {
                            palette.success
                        } else {
                            palette.text_muted
                        }),
                    );
                });
                ui.label(
                    RichText::new(&shell_status.details)
                        .size(11.5)
                        .color(palette.text_muted),
                );
                ui.add_space(6.0);
                if shell_busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Opération système en cours...");
                    });
                }
                ui.horizontal(|ui| {
                    let reg_btn = egui::Button::new(
                        RichText::new("Enregistrer / Réparer le menu contextuel")
                            .color(Color32::WHITE)
                            .strong(),
                    )
                    .fill(palette.primary);
                    if ui.add_enabled(!shell_busy, reg_btn).clicked() {
                        self.run_shell_task(Some(shell_integration::register_shell_integration));
                    }
                    if ui.button("Désinstaller le menu").clicked() {
                        self.run_shell_task(Some(shell_integration::unregister_shell_integration));
                    }
                    #[cfg(target_os = "windows")]
                    if ui.button("Redémarrer Explorer").clicked() {
                        shell_integration::restart_windows_explorer();
                    }
                });
                if let Some(fb) = &shell_feedback {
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
                            RichText::new(format!("✔ BloodyRAR v{v} est à jour."))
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
                                self.ctx.clone(),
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
                        updater::spawn_update_check(
                            Arc::clone(&self.update_state),
                            self.ctx.clone(),
                        );
                    }
                    if ui.button("Page GitHub Releases").clicked() {
                        let _ = open::that("https://github.com/t12lve/BloodyRAR/releases");
                    }
                });
            });

        self.show_settings_modal = open;
    }

    fn render_delete_modal(&mut self, ctx: &egui::Context) {
        let Some(paths) = &self.delete_modal else {
            return;
        };
        let palette = self.skin.palette();
        let (mut confirm, mut close) = (false, false);
        egui::Window::new("Supprimer ?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!("Placer {} élément(s) dans la corbeille ?", paths.len()));
                for p in paths.iter().take(8) {
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    ui.label(RichText::new(name).size(11.5).color(palette.text_muted));
                }
                if paths.len() > 8 {
                    ui.label(format!("… et {} autres", paths.len() - 8));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let ok = egui::Button::new(RichText::new("Supprimer").color(Color32::WHITE))
                        .fill(palette.primary);
                    confirm = ui.add(ok).clicked();
                    close = ui.button("Annuler").clicked();
                });
            });
        if confirm || close {
            let paths = self.delete_modal.take().unwrap_or_default();
            if confirm {
                let (tx, rx) = mpsc::channel();
                let ctx = self.ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(guarded(|| trash::delete_all(&paths).map_err(|e| e.to_string())));
                    ctx.request_repaint();
                });
                self.pending_delete = Some(rx);
            }
        }
    }
}

impl Drop for BloodyRarApp {
    /// Fenêtre fermée pendant une tâche : on l'annule et on lui laisse le temps d'effacer
    /// son fichier partiel.
    fn drop(&mut self) {
        if let Some(job) = &self.active_job {
            job.tracker.cancelled.store(true, Ordering::SeqCst);
            for _ in 0..60 {
                if job.tracker.finished.load(Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    }
}

/// Une archive corrompue peut faire paniquer un décodeur tiers : on affiche une erreur
/// au lieu de laisser la fenêtre attendre indéfiniment.
fn guarded<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| {
        Err("Erreur interne : le fichier est peut-être corrompu (détails dans BloodyRAR-crash.log).".into())
    })
}

/// Agrandit la petite fenêtre autour de son centre : en gardant son coin haut-gauche,
/// le gestionnaire déborderait de l'écran.
fn grow_to_manager(ctx: &egui::Context) {
    let (outer, monitor) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
    let mut size = Vec2::new(1240.0, 780.0);
    if let Some(m) = monitor {
        size = size.min(m - Vec2::new(0.0, 60.0)); // barre des tâches
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(Vec2::new(820.0, 520.0)));
    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    if let (Some(outer), Some(m)) = (outer, monitor) {
        let mut pos = outer.center() - size / 2.0;
        // Écran principal seulement : les autres ont des coordonnées hors de ces bornes.
        if outer.center().x >= 0.0 && outer.center().x <= m.x && outer.center().y <= m.y {
            pos = pos.min((m - size - Vec2::new(0.0, 60.0)).to_pos2()).max(egui::Pos2::ZERO);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
    }
}

/// Messages de `archive` qui signalent un sommaire chiffré ou un mauvais mot de passe.
fn needs_password(error: &str) -> bool {
    let e = error.to_lowercase();
    ["mot de passe", "chiffr", "password", "encrypt"].iter().any(|k| e.contains(k))
}

/// `None` tant que le thread travaille.
fn poll<T>(rx: &Receiver<Result<T, String>>) -> Option<Result<T, String>> {
    match rx.try_recv() {
        Ok(res) => Some(res),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("Opération interrompue.".into())),
    }
}

/// Champ de mot de passe affiché après un échec ; renvoie vrai si l'utilisateur veut réessayer.
fn password_retry(ui: &mut egui::Ui, spec: &JobSpec, password: &mut String) -> bool {
    if matches!(spec, JobSpec::Create) {
        return false;
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("Mot de passe (si archive chiffrée) :");
        let field = ui.add(
            egui::TextEdit::singleline(password)
                .password(true)
                .desired_width(150.0),
        );
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.button("Réessayer").clicked() || entered
    })
    .inner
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

        self.poll_background();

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

/// Les octets de contrôle d'un fichier binaire s'afficheraient en carrés vides.
fn printable_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|&c| c != '\r')
        .map(|c| match c {
            '\n' | '\t' => c,
            c if c.is_control() || c == char::REPLACEMENT_CHARACTER => '·',
            c => c,
        })
        .collect()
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
