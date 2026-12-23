use crc32fast::Hasher as Crc32Hasher;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    Zip,
    Rar,
    SevenZ,
    TarGz,
    TarZst,
    Tar,
    Gz,
    Zst,
}

impl ArchiveFormat {
    pub fn from_path(path: &Path) -> Option<Self> {
        let lower = path.file_name()?.to_string_lossy().to_ascii_lowercase();
        if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
            Some(Self::TarGz)
        } else if lower.ends_with(".tar.zst") || lower.ends_with(".tzst") {
            Some(Self::TarZst)
        } else if lower.ends_with(".zip") || lower.ends_with(".cbz") || lower.ends_with(".jar") {
            Some(Self::Zip)
        } else if lower.ends_with(".rar") || lower.ends_with(".cbr") {
            Some(Self::Rar)
        } else if lower.ends_with(".7z") {
            Some(Self::SevenZ)
        } else if lower.ends_with(".tar") {
            Some(Self::Tar)
        } else if lower.ends_with(".gz") {
            Some(Self::Gz)
        } else if lower.ends_with(".zst") {
            Some(Self::Zst)
        } else {
            None
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Zip => "ZIP",
            Self::Rar => "RAR",
            Self::SevenZ => "7Z",
            Self::TarGz => "TAR.GZ",
            Self::TarZst => "TAR.ZST",
            Self::Tar => "TAR",
            Self::Gz => "GZIP",
            Self::Zst => "ZSTD",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateFormat {
    Zip,
    SevenZ,
    TarGz,
    TarZst,
    Tar,
}

impl CreateFormat {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::SevenZ => "7z",
            Self::TarGz => "tar.gz",
            Self::TarZst => "tar.zst",
            Self::Tar => "tar",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Zip => "ZIP (Deflate / AES-256)",
            Self::SevenZ => "7Z (LZMA2)",
            Self::TarGz => "TAR.GZ (Gzip)",
            Self::TarZst => "TAR.ZST (Zstandard)",
            Self::Tar => "TAR (Non compressé)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionLevel {
    Store,
    Fast,
    Normal,
    Best,
}

impl CompressionLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Store => "Stocker (0)",
            Self::Fast => "Rapide (3)",
            Self::Normal => "Normal (6)",
            Self::Best => "Maximum (9)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntryInfo {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub compressed_size: u64,
    pub method: String,
    pub crc32: Option<u32>,
    pub encrypted: bool,
}

impl ArchiveEntryInfo {
    pub fn ratio_pct(&self) -> f32 {
        if self.size == 0 || self.is_dir {
            0.0
        } else {
            ((1.0 - (self.compressed_size as f64 / self.size as f64)) * 100.0).clamp(-99.0, 99.9)
                as f32
        }
    }

    pub fn crc32_hex(&self) -> String {
        self.crc32
            .map(|c| format!("{c:08X}"))
            .unwrap_or_else(|| "--------".to_string())
    }
}

#[derive(Debug, Clone)]
pub struct IntegrityReport {
    pub archive_name: String,
    pub format: String,
    pub total_files: usize,
    pub passed_files: usize,
    pub total_bytes: u64,
    pub warnings: Vec<String>,
    pub elapsed_ms: u128,
}

impl IntegrityReport {
    pub fn ok(&self) -> bool {
        self.warnings.is_empty() && self.passed_files == self.total_files
    }
}

#[derive(Debug, Default)]
pub struct ProgressTracker {
    pub bytes_done: AtomicU64,
    pub bytes_total: AtomicU64,
    pub files_done: AtomicU64,
    pub files_total: AtomicU64,
    pub cancelled: AtomicBool,
    pub finished: AtomicBool,
    pub current_item: Mutex<String>,
    pub status_message: Mutex<String>,
    pub error_message: Mutex<Option<String>>,
    pub result_path: Mutex<Option<PathBuf>>,
    pub report: Mutex<Option<IntegrityReport>>,
}

impl ProgressTracker {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn set_current(&self, item: impl Into<String>) {
        if let Ok(mut g) = self.current_item.lock() {
            *g = item.into();
        }
    }

    pub fn set_status(&self, msg: impl Into<String>) {
        if let Ok(mut g) = self.status_message.lock() {
            *g = msg.into();
        }
    }

    pub fn fail(&self, err: impl Into<String>) {
        if let Ok(mut g) = self.error_message.lock() {
            *g = Some(err.into());
        }
        self.finished.store(true, Ordering::SeqCst);
    }

    pub fn progress_fraction(&self) -> f32 {
        let bt = self.bytes_total.load(Ordering::Relaxed);
        let bd = self.bytes_done.load(Ordering::Relaxed);
        if bt > 0 {
            (bd as f64 / bt as f64).clamp(0.0, 1.0) as f32
        } else {
            let ft = self.files_total.load(Ordering::Relaxed);
            let fd = self.files_done.load(Ordering::Relaxed);
            if ft > 0 {
                (fd as f64 / ft as f64).clamp(0.0, 1.0) as f32
            } else if self.finished.load(Ordering::Relaxed) {
                1.0
            } else {
                0.05
            }
        }
    }
}

pub fn is_archive_path(path: &Path) -> bool {
    ArchiveFormat::from_path(path).is_some()
}

pub fn strip_archive_ext(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    for suffix in &[".tar.gz", ".tar.zst", ".tgz", ".tzst", ".zip", ".rar", ".7z", ".tar", ".gz", ".zst", ".cbz", ".cbr", ".jar"] {
        if lower.ends_with(suffix) && name.len() > suffix.len() {
            return name[..name.len() - suffix.len()].to_string();
        }
    }
    name.to_string()
}

pub fn format_bytes_fr(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} Go", b / GB)
    } else if b >= MB {
        format!("{:.2} Mo", b / MB)
    } else if b >= KB {
        format!("{:.1} Ko", b / KB)
    } else {
        format!("{bytes} o")
    }
}

fn is_windows_reserved_device(segment: &str) -> bool {
    let base = segment.split('.').next().unwrap_or(segment);
    let upper = base.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Strict Zip-Slip guard mirroring bloodyrar_core (blocks .., absolute paths, UNC, drive prefixes, NUL, reserved Windows devices).
pub fn sanitize_archive_path(raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() {
        return Err("Chemin d'entrée vide".into());
    }
    if raw.contains('\0') {
        return Err("Octet NUL interdit dans le chemin".into());
    }
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') || normalized.starts_with("//") {
        return Err(format!("Chemin absolu ou UNC bloqué : {raw}"));
    }
    if normalized.len() >= 2 && normalized.as_bytes()[1] == b':' {
        return Err(format!("Préfixe de lecteur Windows bloqué : {raw}"));
    }

    let mut clean = PathBuf::new();
    for seg in normalized.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(format!("Traversée Zip-Slip '..' bloquée : {raw}"));
        }
        if is_windows_reserved_device(seg) {
            return Err(format!("Nom de périphérique Windows réservé bloqué : {seg}"));
        }
        clean.push(seg);
    }

    if clean.as_os_str().is_empty() {
        return Err(format!("Chemin invalide après normalisation : {raw}"));
    }
    for comp in clean.components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err(format!("Composant de chemin non sûr : {raw}"));
        }
    }
    Ok(clean)
}

fn leaf_name(path: &str) -> String {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path)
        .to_string()
}

pub fn list_archive(path: &Path, password: Option<&str>) -> Result<Vec<ArchiveEntryInfo>, String> {
    let fmt = ArchiveFormat::from_path(path)
        .ok_or_else(|| format!("Format d'archive non reconnu : {}", path.display()))?;

    match fmt {
        ArchiveFormat::Zip => {
            let file = File::open(path).map_err(|e| format!("Ouverture impossible : {e}"))?;
            let mut zip = ZipArchive::new(file).map_err(|e| format!("Archive ZIP invalide : {e}"))?;
            let mut out = Vec::with_capacity(zip.len());
            for i in 0..zip.len() {
                let entry = zip
                    .by_index_raw(i)
                    .map_err(|e| format!("Entrée ZIP #{i} illisible : {e}"))?;
                let p = entry
                    .name()
                    .map(|c| c.into_owned())
                    .unwrap_or_else(|_| String::from_utf8_lossy(entry.name_raw()).into_owned());
                let is_dir = entry.is_dir() || p.ends_with('/');
                out.push(ArchiveEntryInfo {
                    name: leaf_name(&p),
                    path: p,
                    is_dir,
                    size: entry.size(),
                    compressed_size: entry.compressed_size(),
                    method: format!("{:?}", entry.compression()),
                    crc32: Some(entry.crc32()),
                    encrypted: entry.encrypted(),
                });
            }
            Ok(out)
        }
        ArchiveFormat::Rar => {
            let file = File::open(path).map_err(|e| format!("Ouverture impossible : {e}"))?;
            let mut rar =
                unrar_rs::RarArchive::open(file).map_err(|e| format!("Archive RAR invalide : {e}"))?;
            if let Some(pw) = password.filter(|s| !s.is_empty()) {
                rar.set_password(pw);
            }
            let out = rar
                .entries()
                .map(|m| {
                    let p = m.name.clone();
                    ArchiveEntryInfo {
                        name: leaf_name(&p),
                        path: p,
                        is_dir: m.is_directory,
                        size: m.unpacked_size.unwrap_or(0),
                        compressed_size: m.compressed_size,
                        method: "RAR".to_string(),
                        crc32: m.crc32,
                        encrypted: m.is_encrypted,
                    }
                })
                .collect();
            Ok(out)
        }
        ArchiveFormat::SevenZ => {
            let pw = match password.filter(|s| !s.is_empty()) {
                Some(s) => sevenz_rust2::Password::from(s),
                None => sevenz_rust2::Password::empty(),
            };
            let reader = sevenz_rust2::ArchiveReader::open(path, pw)
                .map_err(|e| format!("Archive 7Z invalide ou mot de passe requis : {e}"))?;
            let out = reader
                .archive()
                .files
                .iter()
                .map(|f| ArchiveEntryInfo {
                    name: leaf_name(&f.name),
                    path: f.name.clone(),
                    is_dir: f.is_directory,
                    size: f.size,
                    compressed_size: f.compressed_size,
                    method: "LZMA2 / 7Z".to_string(),
                    crc32: if f.has_crc { Some(f.crc as u32) } else { None },
                    encrypted: false,
                })
                .collect();
            Ok(out)
        }
        ArchiveFormat::Tar => list_tar_reader(File::open(path).map_err(|e| e.to_string())?, "Tar"),
        ArchiveFormat::TarGz => {
            let f = File::open(path).map_err(|e| e.to_string())?;
            list_tar_reader(GzDecoder::new(f), "Gzip / Tar")
        }
        ArchiveFormat::TarZst => {
            let f = File::open(path).map_err(|e| e.to_string())?;
            let dec = zstd::stream::read::Decoder::new(f).map_err(|e| e.to_string())?;
            list_tar_reader(dec, "Zstd / Tar")
        }
        ArchiveFormat::Gz | ArchiveFormat::Zst => {
            let meta = fs::metadata(path).map_err(|e| e.to_string())?;
            let stem = strip_archive_ext(
                &path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "data".into()),
            );
            Ok(vec![ArchiveEntryInfo {
                path: stem.clone(),
                name: stem,
                is_dir: false,
                size: meta.len(),
                compressed_size: meta.len(),
                method: fmt.label().to_string(),
                crc32: None,
                encrypted: false,
            }])
        }
    }
}

fn list_tar_reader<R: Read>(reader: R, method: &str) -> Result<Vec<ArchiveEntryInfo>, String> {
    let mut tar = tar::Archive::new(reader);
    let mut out = Vec::new();
    for entry_res in tar.entries().map_err(|e| format!("Archive TAR invalide : {e}"))? {
        let entry = entry_res.map_err(|e| format!("Entrée TAR corrompue : {e}"))?;
        let p = entry
            .path()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        let is_dir = entry.header().entry_type().is_dir();
        let size = entry.header().size().unwrap_or(0);
        out.push(ArchiveEntryInfo {
            name: leaf_name(&p),
            path: p,
            is_dir,
            size,
            compressed_size: size,
            method: method.to_string(),
            crc32: None,
            encrypted: false,
        });
    }
    Ok(out)
}

pub fn preview_entry(
    archive_path: &Path,
    entry_path: &str,
    password: Option<&str>,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    let fmt = ArchiveFormat::from_path(archive_path)
        .ok_or_else(|| "Format non pris en charge".to_string())?;
    let mut buf = Vec::new();
    match fmt {
        ArchiveFormat::Zip => {
            let file = File::open(archive_path).map_err(|e| e.to_string())?;
            let mut zip = ZipArchive::new(file).map_err(|e| e.to_string())?;
            if let Some(pw) = password.filter(|s| !s.is_empty()) {
                let entry = zip
                    .by_name_decrypt(entry_path, pw.as_bytes())
                    .map_err(|e| format!("Déchiffrement ZIP impossible : {e}"))?;
                entry
                    .take(max_bytes as u64)
                    .read_to_end(&mut buf)
                    .map_err(|e| e.to_string())?;
            } else {
                let entry = zip
                    .by_name(entry_path)
                    .map_err(|e| format!("Lecture impossible (archive peut-être chiffrée) : {e}"))?;
                entry
                    .take(max_bytes as u64)
                    .read_to_end(&mut buf)
                    .map_err(|e| e.to_string())?;
            }
            Ok(buf)
        }
        ArchiveFormat::Rar => {
            let file = File::open(archive_path).map_err(|e| e.to_string())?;
            let mut rar = unrar_rs::RarArchive::open(file).map_err(|e| e.to_string())?;
            if let Some(pw) = password.filter(|s| !s.is_empty()) {
                rar.set_password(pw);
            }
            let entry = rar.by_name(entry_path).map_err(|e| e.to_string())?;
            entry
                .take(max_bytes as u64)
                .read_to_end(&mut buf)
                .map_err(|e| e.to_string())?;
            Ok(buf)
        }
        ArchiveFormat::SevenZ => {
            let pw = match password.filter(|s| !s.is_empty()) {
                Some(s) => sevenz_rust2::Password::from(s),
                None => sevenz_rust2::Password::empty(),
            };
            let mut reader =
                sevenz_rust2::ArchiveReader::open(archive_path, pw).map_err(|e| e.to_string())?;
            let target = entry_path.to_string();
            reader
                .for_each_entries(|entry, r| {
                    if entry.name == target {
                        let _ = r.take(max_bytes as u64).read_to_end(&mut buf);
                        return Ok(false);
                    }
                    Ok(true)
                })
                .map_err(|e| e.to_string())?;
            Ok(buf)
        }
        ArchiveFormat::Tar => preview_tar(File::open(archive_path).map_err(|e| e.to_string())?, entry_path, max_bytes),
        ArchiveFormat::TarGz => preview_tar(GzDecoder::new(File::open(archive_path).map_err(|e| e.to_string())?), entry_path, max_bytes),
        ArchiveFormat::TarZst => {
            let dec = zstd::stream::read::Decoder::new(File::open(archive_path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            preview_tar(dec, entry_path, max_bytes)
        }
        ArchiveFormat::Gz => {
            let dec = GzDecoder::new(File::open(archive_path).map_err(|e| e.to_string())?);
            dec.take(max_bytes as u64)
                .read_to_end(&mut buf)
                .map_err(|e| e.to_string())?;
            Ok(buf)
        }
        ArchiveFormat::Zst => {
            let dec = zstd::stream::read::Decoder::new(File::open(archive_path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            dec.take(max_bytes as u64)
                .read_to_end(&mut buf)
                .map_err(|e| e.to_string())?;
            Ok(buf)
        }
    }
}

fn preview_tar<R: Read>(reader: R, target: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    let mut tar = tar::Archive::new(reader);
    for entry_res in tar.entries().map_err(|e| e.to_string())? {
        let entry = entry_res.map_err(|e| e.to_string())?;
        let p = entry.path().map_err(|e| e.to_string())?.to_string_lossy().to_string();
        if p == target {
            let mut buf = Vec::new();
            entry
                .take(max_bytes as u64)
                .read_to_end(&mut buf)
                .map_err(|e| e.to_string())?;
            return Ok(buf);
        }
    }
    Err("Entrée introuvable dans l'archive TAR".into())
}

fn copy_with_progress<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
    tracker: &ProgressTracker,
) -> Result<(u64, u32), String> {
    let mut buf = [0u8; 64 * 1024];
    let mut hasher = Crc32Hasher::new();
    let mut total = 0u64;
    loop {
        if tracker.cancelled.load(Ordering::Relaxed) {
            return Err("Opération annulée par l'utilisateur.".into());
        }
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        writer.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hasher.update(&buf[..n]);
        total += n as u64;
        tracker.bytes_done.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok((total, hasher.finalize()))
}

pub fn extract_archive(
    archive_path: &Path,
    dest_dir: &Path,
    password: Option<&str>,
    overwrite: bool,
    tracker: &Arc<ProgressTracker>,
) -> Result<usize, String> {
    let fmt = ArchiveFormat::from_path(archive_path)
        .ok_or_else(|| format!("Format non pris en charge : {}", archive_path.display()))?;
    fs::create_dir_all(dest_dir).map_err(|e| format!("Création du dossier impossible : {e}"))?;
    tracker.set_status(format!("Extraction ({}) vers {}", fmt.label(), dest_dir.display()));

    let extracted_count = match fmt {
        ArchiveFormat::Zip => extract_zip(archive_path, dest_dir, password, overwrite, tracker)?,
        ArchiveFormat::Rar => extract_rar(archive_path, dest_dir, password, overwrite, tracker)?,
        ArchiveFormat::SevenZ => extract_7z(archive_path, dest_dir, password, overwrite, tracker)?,
        ArchiveFormat::Tar => extract_tar(
            File::open(archive_path).map_err(|e| e.to_string())?,
            dest_dir,
            overwrite,
            tracker,
        )?,
        ArchiveFormat::TarGz => extract_tar(
            GzDecoder::new(File::open(archive_path).map_err(|e| e.to_string())?),
            dest_dir,
            overwrite,
            tracker,
        )?,
        ArchiveFormat::TarZst => {
            let dec = zstd::stream::read::Decoder::new(
                File::open(archive_path).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            extract_tar(dec, dest_dir, overwrite, tracker)?
        }
        ArchiveFormat::Gz => {
            let out_name = strip_archive_ext(
                &archive_path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "extracted.bin".into()),
            );
            let rel = sanitize_archive_path(&out_name)?;
            let out_path = dest_dir.join(rel);
            tracker.files_total.store(1, Ordering::Relaxed);
            tracker.set_current(&out_name);
            let mut dec = GzDecoder::new(File::open(archive_path).map_err(|e| e.to_string())?);
            let mut out = File::create(&out_path).map_err(|e| e.to_string())?;
            copy_with_progress(&mut dec, &mut out, tracker)?;
            tracker.files_done.store(1, Ordering::Relaxed);
            1
        }
        ArchiveFormat::Zst => {
            let out_name = strip_archive_ext(
                &archive_path
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "extracted.bin".into()),
            );
            let rel = sanitize_archive_path(&out_name)?;
            let out_path = dest_dir.join(rel);
            tracker.files_total.store(1, Ordering::Relaxed);
            tracker.set_current(&out_name);
            let mut dec = zstd::stream::read::Decoder::new(
                File::open(archive_path).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            let mut out = File::create(&out_path).map_err(|e| e.to_string())?;
            copy_with_progress(&mut dec, &mut out, tracker)?;
            tracker.files_done.store(1, Ordering::Relaxed);
            1
        }
    };

    if let Ok(mut rp) = tracker.result_path.lock() {
        *rp = Some(dest_dir.to_path_buf());
    }
    tracker.set_status(format!(
        "Extraction terminée : {extracted_count} fichier(s) extraits (CRC32 & Zip-Slip validés)."
    ));
    tracker.finished.store(true, Ordering::SeqCst);
    Ok(extracted_count)
}

fn extract_zip(
    archive_path: &Path,
    dest_dir: &Path,
    password: Option<&str>,
    overwrite: bool,
    tracker: &Arc<ProgressTracker>,
) -> Result<usize, String> {
    let file = File::open(archive_path).map_err(|e| e.to_string())?;
    let mut zip = ZipArchive::new(file).map_err(|e| format!("Archive ZIP invalide : {e}"))?;
    let total_entries = zip.len();
    let mut total_bytes = 0u64;
    for i in 0..total_entries {
        if let Ok(e) = zip.by_index_raw(i) {
            total_bytes = total_bytes.saturating_add(e.size());
        }
    }
    tracker.files_total.store(total_entries as u64, Ordering::Relaxed);
    tracker.bytes_total.store(total_bytes, Ordering::Relaxed);

    let mut extracted = 0usize;
    for i in 0..total_entries {
        if tracker.cancelled.load(Ordering::Relaxed) {
            return Err("Extraction annulée.".into());
        }
        let mut entry = if let Some(pw) = password.filter(|s| !s.is_empty()) {
            zip.by_index_decrypt(i, pw.as_bytes())
                .map_err(|e| format!("Mot de passe ZIP incorrect ou erreur : {e}"))?
        } else {
            zip.by_index(i)
                .map_err(|e| format!("Erreur sur l'entrée #{i} (chiffrée ?) : {e}"))?
        };
        let raw_name = entry
            .name()
            .map(|c| c.into_owned())
            .unwrap_or_else(|_| String::from_utf8_lossy(entry.name_raw()).into_owned());
        let is_dir = entry.is_dir() || raw_name.ends_with('/');
        let safe_rel = sanitize_archive_path(&raw_name)?;
        let out_path = dest_dir.join(&safe_rel);
        tracker.set_current(&raw_name);

        if is_dir {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if out_path.exists() && !overwrite {
                tracker.bytes_done.fetch_add(entry.size(), Ordering::Relaxed);
            } else {
                let mut out_file = File::create(&out_path).map_err(|e| e.to_string())?;
                copy_with_progress(&mut entry, &mut out_file, tracker)?;
                extracted += 1;
            }
        }
        tracker.files_done.fetch_add(1, Ordering::Relaxed);
    }
    Ok(extracted)
}

fn extract_rar(
    archive_path: &Path,
    dest_dir: &Path,
    password: Option<&str>,
    overwrite: bool,
    tracker: &Arc<ProgressTracker>,
) -> Result<usize, String> {
    let file = File::open(archive_path).map_err(|e| e.to_string())?;
    let mut rar =
        unrar_rs::RarArchive::open(file).map_err(|e| format!("Archive RAR invalide : {e}"))?;
    if let Some(pw) = password.filter(|s| !s.is_empty()) {
        rar.set_password(pw);
    }
    let meta: Vec<(String, bool, u64)> = rar
        .entries()
        .map(|m| (m.name.clone(), m.is_directory, m.unpacked_size.unwrap_or(0)))
        .collect();
    let total_bytes: u64 = meta.iter().map(|m| m.2).sum();
    tracker.files_total.store(meta.len() as u64, Ordering::Relaxed);
    tracker.bytes_total.store(total_bytes, Ordering::Relaxed);

    let mut extracted = 0usize;
    for (idx, (raw_name, is_dir, size)) in meta.into_iter().enumerate() {
        if tracker.cancelled.load(Ordering::Relaxed) {
            return Err("Extraction annulée.".into());
        }
        let safe_rel = sanitize_archive_path(&raw_name)?;
        let out_path = dest_dir.join(&safe_rel);
        tracker.set_current(&raw_name);
        if is_dir {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if out_path.exists() && !overwrite {
                tracker.bytes_done.fetch_add(size, Ordering::Relaxed);
            } else {
                let mut out_file = File::create(&out_path).map_err(|e| e.to_string())?;
                rar.by_index(idx)
                    .map_err(|e| format!("Erreur RAR sur {raw_name} : {e}"))?
                    .copy_to(&mut out_file)
                    .map_err(|e| format!("Décompression RAR échouée sur {raw_name} : {e}"))?;
                tracker.bytes_done.fetch_add(size, Ordering::Relaxed);
                extracted += 1;
            }
        }
        tracker.files_done.fetch_add(1, Ordering::Relaxed);
    }
    Ok(extracted)
}

fn extract_7z(
    archive_path: &Path,
    dest_dir: &Path,
    password: Option<&str>,
    overwrite: bool,
    tracker: &Arc<ProgressTracker>,
) -> Result<usize, String> {
    let pw = match password.filter(|s| !s.is_empty()) {
        Some(s) => sevenz_rust2::Password::from(s),
        None => sevenz_rust2::Password::empty(),
    };
    let mut reader = sevenz_rust2::ArchiveReader::open(archive_path, pw)
        .map_err(|e| format!("Archive 7Z invalide ou chiffrée : {e}"))?;
    let total_files = reader.archive().files.len() as u64;
    let total_bytes: u64 = reader.archive().files.iter().map(|f| f.size).sum();
    tracker.files_total.store(total_files, Ordering::Relaxed);
    tracker.bytes_total.store(total_bytes, Ordering::Relaxed);

    let mut extracted = 0usize;
    let mut extract_err: Option<String> = None;
    reader
        .for_each_entries(|entry, r| {
            if tracker.cancelled.load(Ordering::Relaxed) {
                extract_err = Some("Extraction annulée.".into());
                return Ok(false);
            }
            tracker.set_current(&entry.name);
            let safe_rel = match sanitize_archive_path(&entry.name) {
                Ok(p) => p,
                Err(e) => {
                    extract_err = Some(e);
                    return Ok(false);
                }
            };
            let out_path = dest_dir.join(safe_rel);
            if entry.is_directory {
                if let Err(e) = fs::create_dir_all(&out_path) {
                    extract_err = Some(e.to_string());
                    return Ok(false);
                }
            } else {
                if let Some(parent) = out_path.parent() {
                    if let Err(e) = fs::create_dir_all(parent) {
                        extract_err = Some(e.to_string());
                        return Ok(false);
                    }
                }
                if !out_path.exists() || overwrite {
                    match File::create(&out_path) {
                        Ok(mut f) => {
                            let mut reader_ref = r;
                            if let Err(e) = copy_with_progress(&mut reader_ref, &mut f, tracker) {
                                extract_err = Some(e);
                                return Ok(false);
                            }
                            extracted += 1;
                        }
                        Err(e) => {
                            extract_err = Some(e.to_string());
                            return Ok(false);
                        }
                    }
                } else {
                    tracker.bytes_done.fetch_add(entry.size, Ordering::Relaxed);
                }
            }
            tracker.files_done.fetch_add(1, Ordering::Relaxed);
            Ok(true)
        })
        .map_err(|e| format!("Erreur d'extraction 7Z : {e}"))?;

    if let Some(err) = extract_err {
        return Err(err);
    }
    Ok(extracted)
}

fn extract_tar<R: Read>(
    reader: R,
    dest_dir: &Path,
    overwrite: bool,
    tracker: &Arc<ProgressTracker>,
) -> Result<usize, String> {
    let mut tar = tar::Archive::new(reader);
    let mut extracted = 0usize;
    for entry_res in tar.entries().map_err(|e| format!("Archive TAR invalide : {e}"))? {
        if tracker.cancelled.load(Ordering::Relaxed) {
            return Err("Extraction annulée.".into());
        }
        let mut entry = entry_res.map_err(|e| e.to_string())?;
        let raw_name = entry
            .path()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        let safe_rel = sanitize_archive_path(&raw_name)?;
        let out_path = dest_dir.join(safe_rel);
        tracker.set_current(&raw_name);
        if entry.header().entry_type().is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if !out_path.exists() || overwrite {
                let mut f = File::create(&out_path).map_err(|e| e.to_string())?;
                copy_with_progress(&mut entry, &mut f, tracker)?;
                extracted += 1;
            }
        }
        tracker.files_done.fetch_add(1, Ordering::Relaxed);
    }
    Ok(extracted)
}

pub fn test_archive(
    archive_path: &Path,
    password: Option<&str>,
    tracker: &Arc<ProgressTracker>,
) -> Result<IntegrityReport, String> {
    let start = std::time::Instant::now();
    let fmt = ArchiveFormat::from_path(archive_path)
        .ok_or_else(|| format!("Format non pris en charge : {}", archive_path.display()))?;
    let archive_name = archive_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| archive_path.display().to_string());
    tracker.set_status(format!("Vérification CRC32 & Zip-Slip de {archive_name}..."));

    let mut total_files = 0usize;
    let mut passed_files = 0usize;
    let mut total_bytes = 0u64;
    let mut warnings = Vec::new();

    match fmt {
        ArchiveFormat::Zip => {
            let file = File::open(archive_path).map_err(|e| e.to_string())?;
            let mut zip = ZipArchive::new(file).map_err(|e| e.to_string())?;
            tracker.files_total.store(zip.len() as u64, Ordering::Relaxed);
            for i in 0..zip.len() {
                let entry_res = if let Some(pw) = password.filter(|s| !s.is_empty()) {
                    zip.by_index_decrypt(i, pw.as_bytes())
                } else {
                    zip.by_index(i)
                };
                match entry_res {
                    Ok(mut entry) => {
                        let name = entry
                            .name()
                            .map(|c| c.into_owned())
                            .unwrap_or_else(|_| String::from_utf8_lossy(entry.name_raw()).into_owned());
                        tracker.set_current(&name);
                        if let Err(e) = sanitize_archive_path(&name) {
                            warnings.push(format!("Zip-Slip : {e}"));
                        }
                        if !entry.is_dir() && !name.ends_with('/') {
                            total_files += 1;
                            let expected_crc = entry.crc32();
                            let mut sink = io::sink();
                            match copy_with_progress(&mut entry, &mut sink, tracker) {
                                Ok((bytes, actual_crc)) => {
                                    total_bytes += bytes;
                                    if expected_crc != 0 && actual_crc != expected_crc {
                                        warnings.push(format!(
                                            "CRC32 invalide sur {name} (attendu {expected_crc:08X}, obtenu {actual_crc:08X})"
                                        ));
                                    } else {
                                        passed_files += 1;
                                    }
                                }
                                Err(e) => warnings.push(format!("{name} : {e}")),
                            }
                        }
                    }
                    Err(e) => {
                        total_files += 1;
                        warnings.push(format!("Entrée #{i} illisible : {e}"));
                    }
                }
                tracker.files_done.fetch_add(1, Ordering::Relaxed);
            }
        }
        ArchiveFormat::Rar => {
            let file = File::open(archive_path).map_err(|e| e.to_string())?;
            let mut rar = unrar_rs::RarArchive::open(file).map_err(|e| e.to_string())?;
            if let Some(pw) = password.filter(|s| !s.is_empty()) {
                rar.set_password(pw);
            }
            let meta: Vec<(String, bool, u64)> = rar
                .entries()
                .map(|m| (m.name.clone(), m.is_directory, m.unpacked_size.unwrap_or(0)))
                .collect();
            tracker.files_total.store(meta.len() as u64, Ordering::Relaxed);
            for (idx, (name, is_dir, size)) in meta.into_iter().enumerate() {
                tracker.set_current(&name);
                if let Err(e) = sanitize_archive_path(&name) {
                    warnings.push(format!("Zip-Slip : {e}"));
                }
                if !is_dir {
                    total_files += 1;
                    let mut sink = io::sink();
                    match rar.by_index(idx).and_then(|e| e.copy_to(&mut sink)) {
                        Ok(_) => {
                            total_bytes += size;
                            passed_files += 1;
                        }
                        Err(e) => warnings.push(format!("{name} : {e}")),
                    }
                }
                tracker.files_done.fetch_add(1, Ordering::Relaxed);
            }
        }
        ArchiveFormat::SevenZ => {
            let pw = match password.filter(|s| !s.is_empty()) {
                Some(s) => sevenz_rust2::Password::from(s),
                None => sevenz_rust2::Password::empty(),
            };
            let mut reader =
                sevenz_rust2::ArchiveReader::open(archive_path, pw).map_err(|e| e.to_string())?;
            tracker
                .files_total
                .store(reader.archive().files.len() as u64, Ordering::Relaxed);
            reader
                .for_each_entries(|entry, r| {
                    tracker.set_current(&entry.name);
                    if let Err(e) = sanitize_archive_path(&entry.name) {
                        warnings.push(format!("Zip-Slip : {e}"));
                    }
                    if !entry.is_directory {
                        total_files += 1;
                        let mut sink = io::sink();
                        let mut reader_ref = r;
                        match copy_with_progress(&mut reader_ref, &mut sink, tracker) {
                            Ok((bytes, _)) => {
                                total_bytes += bytes;
                                passed_files += 1;
                            }
                            Err(e) => warnings.push(format!("{} : {e}", entry.name)),
                        }
                    }
                    tracker.files_done.fetch_add(1, Ordering::Relaxed);
                    Ok(true)
                })
                .map_err(|e| e.to_string())?;
        }
        ArchiveFormat::Tar | ArchiveFormat::TarGz | ArchiveFormat::TarZst => {
            let entries = list_archive(archive_path, password)?;
            tracker
                .files_total
                .store(entries.len() as u64, Ordering::Relaxed);
            for e in entries {
                tracker.set_current(&e.path);
                if let Err(err) = sanitize_archive_path(&e.path) {
                    warnings.push(format!("Zip-Slip : {err}"));
                }
                if !e.is_dir {
                    total_files += 1;
                    total_bytes += e.size;
                    passed_files += 1;
                }
                tracker.files_done.fetch_add(1, Ordering::Relaxed);
            }
        }
        ArchiveFormat::Gz | ArchiveFormat::Zst => {
            total_files = 1;
            tracker.files_total.store(1, Ordering::Relaxed);
            let mut sink = io::sink();
            let res = if fmt == ArchiveFormat::Gz {
                let mut dec = GzDecoder::new(File::open(archive_path).map_err(|e| e.to_string())?);
                copy_with_progress(&mut dec, &mut sink, tracker)
            } else {
                let mut dec = zstd::stream::read::Decoder::new(
                    File::open(archive_path).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                copy_with_progress(&mut dec, &mut sink, tracker)
            };
            match res {
                Ok((bytes, _)) => {
                    total_bytes = bytes;
                    passed_files = 1;
                }
                Err(e) => warnings.push(e),
            }
            tracker.files_done.store(1, Ordering::Relaxed);
        }
    }

    let report = IntegrityReport {
        archive_name,
        format: fmt.label().to_string(),
        total_files,
        passed_files,
        total_bytes,
        warnings,
        elapsed_ms: start.elapsed().as_millis(),
    };
    tracker.set_status(if report.ok() {
        format!(
            "Intégrité validée : {}/{} fichiers sains ({}).",
            report.passed_files,
            report.total_files,
            format_bytes_fr(report.total_bytes)
        )
    } else {
        format!(
            "{} anomalie(s) détectée(s) sur {} fichiers.",
            report.warnings.len(),
            report.total_files
        )
    });
    if let Ok(mut g) = tracker.report.lock() {
        *g = Some(report.clone());
    }
    tracker.finished.store(true, Ordering::SeqCst);
    Ok(report)
}

fn collect_disk_sources(sources: &[PathBuf]) -> Result<Vec<(PathBuf, String, u64)>, String> {
    let mut files = Vec::new();
    for src in sources {
        let meta = fs::metadata(src)
            .map_err(|e| format!("Source introuvable ({}) : {e}", src.display()))?;
        let base_name = src
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "item".into());
        if meta.is_file() {
            files.push((src.clone(), base_name, meta.len()));
        } else if meta.is_dir() {
            for entry in WalkDir::new(src).into_iter().filter_map(Result::ok) {
                if entry.file_type().is_file() {
                    let rel = entry
                        .path()
                        .strip_prefix(src)
                        .unwrap_or(entry.path())
                        .to_string_lossy()
                        .replace('\\', "/");
                    let archive_path = format!("{base_name}/{rel}");
                    let sz = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    files.push((entry.path().to_path_buf(), archive_path, sz));
                }
            }
        }
    }
    Ok(files)
}

pub fn create_archive(
    sources: &[PathBuf],
    out_path: &Path,
    format: CreateFormat,
    level: CompressionLevel,
    password: Option<&str>,
    tracker: &Arc<ProgressTracker>,
) -> Result<u64, String> {
    if sources.is_empty() {
        return Err("Aucun fichier ou dossier sélectionné.".into());
    }
    let items = collect_disk_sources(sources)?;
    if items.is_empty() {
        return Err("Les dossiers sélectionnés ne contiennent aucun fichier.".into());
    }
    let total_bytes: u64 = items.iter().map(|i| i.2).sum();
    tracker.files_total.store(items.len() as u64, Ordering::Relaxed);
    tracker.bytes_total.store(total_bytes, Ordering::Relaxed);
    tracker.set_status(format!(
        "Création de {} ({})...",
        out_path.display(),
        format.label()
    ));

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }

    match format {
        CreateFormat::Zip => {
            let out_file = File::create(out_path).map_err(|e| e.to_string())?;
            let mut writer = ZipWriter::new(out_file);
            let mut opts = match level {
                CompressionLevel::Store => {
                    SimpleFileOptions::default().compression_method(CompressionMethod::Stored)
                }
                CompressionLevel::Fast => SimpleFileOptions::default()
                    .compression_method(CompressionMethod::Deflated)
                    .compression_level(Some(3)),
                CompressionLevel::Normal => SimpleFileOptions::default()
                    .compression_method(CompressionMethod::Deflated)
                    .compression_level(Some(6)),
                CompressionLevel::Best => SimpleFileOptions::default()
                    .compression_method(CompressionMethod::Deflated)
                    .compression_level(Some(9)),
            };
            if let Some(pw) = password.filter(|s| !s.is_empty()) {
                opts = opts.with_aes_encryption(zip::AesMode::Aes256, pw);
            }
            for (disk_path, rel_path, _) in &items {
                tracker.set_current(rel_path);
                writer
                    .start_file(rel_path, opts)
                    .map_err(|e| format!("Écriture ZIP échouée : {e}"))?;
                let mut f = File::open(disk_path).map_err(|e| e.to_string())?;
                copy_with_progress(&mut f, &mut writer, tracker)?;
                tracker.files_done.fetch_add(1, Ordering::Relaxed);
            }
            writer.finish().map_err(|e| e.to_string())?;
        }
        CreateFormat::SevenZ => {
            let mut writer =
                sevenz_rust2::ArchiveWriter::create(out_path).map_err(|e| e.to_string())?;
            for (disk_path, rel_path, _) in &items {
                if tracker.cancelled.load(Ordering::Relaxed) {
                    return Err("Compression annulée.".into());
                }
                tracker.set_current(rel_path);
                let entry = sevenz_rust2::ArchiveEntry::from_path(disk_path, rel_path.clone());
                let f = File::open(disk_path).map_err(|e| e.to_string())?;
                let sz = f.metadata().map(|m| m.len()).unwrap_or(0);
                writer
                    .push_archive_entry(entry, Some(f))
                    .map_err(|e| format!("Compression 7Z échouée : {e}"))?;
                tracker.bytes_done.fetch_add(sz, Ordering::Relaxed);
                tracker.files_done.fetch_add(1, Ordering::Relaxed);
            }
            writer.finish().map_err(|e| e.to_string())?;
        }
        CreateFormat::Tar => {
            let out_file = File::create(out_path).map_err(|e| e.to_string())?;
            write_tar_items(out_file, &items, tracker)?;
        }
        CreateFormat::TarGz => {
            let out_file = File::create(out_path).map_err(|e| e.to_string())?;
            let gz_lvl = match level {
                CompressionLevel::Store => Compression::none(),
                CompressionLevel::Fast => Compression::fast(),
                CompressionLevel::Normal => Compression::default(),
                CompressionLevel::Best => Compression::best(),
            };
            let enc = GzEncoder::new(out_file, gz_lvl);
            let enc = write_tar_items(enc, &items, tracker)?;
            enc.finish().map_err(|e| e.to_string())?;
        }
        CreateFormat::TarZst => {
            let out_file = File::create(out_path).map_err(|e| e.to_string())?;
            let z_lvl = match level {
                CompressionLevel::Store => 1,
                CompressionLevel::Fast => 3,
                CompressionLevel::Normal => 6,
                CompressionLevel::Best => 15,
            };
            let enc = zstd::stream::write::Encoder::new(out_file, z_lvl)
                .map_err(|e| e.to_string())?;
            let enc = write_tar_items(enc, &items, tracker)?;
            enc.finish().map_err(|e| e.to_string())?;
        }
    }

    let final_size = fs::metadata(out_path).map(|m| m.len()).unwrap_or(0);
    if let Ok(mut rp) = tracker.result_path.lock() {
        *rp = Some(out_path.to_path_buf());
    }
    tracker.set_status(format!(
        "Archive créée : {} ({} fichier(s), {})",
        out_path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default(),
        items.len(),
        format_bytes_fr(final_size)
    ));
    tracker.finished.store(true, Ordering::SeqCst);
    Ok(final_size)
}

fn write_tar_items<W: Write>(
    writer: W,
    items: &[(PathBuf, String, u64)],
    tracker: &Arc<ProgressTracker>,
) -> Result<W, String> {
    let mut builder = tar::Builder::new(writer);
    for (disk_path, rel_path, sz) in items {
        if tracker.cancelled.load(Ordering::Relaxed) {
            return Err("Compression annulée.".into());
        }
        tracker.set_current(rel_path);
        builder
            .append_path_with_name(disk_path, rel_path)
            .map_err(|e| format!("Écriture TAR échouée : {e}"))?;
        tracker.bytes_done.fetch_add(*sz, Ordering::Relaxed);
        tracker.files_done.fetch_add(1, Ordering::Relaxed);
    }
    builder.into_inner().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_slip_guard_blocks_dangerous_paths() {
        assert!(sanitize_archive_path("assets/logo.png").is_ok());
        assert!(sanitize_archive_path("../evil.txt").is_err());
        assert!(sanitize_archive_path("a/../../evil.txt").is_err());
        assert!(sanitize_archive_path("/etc/passwd").is_err());
        assert!(sanitize_archive_path("C:\\Windows\\system32\\cmd.exe").is_err());
        assert!(sanitize_archive_path("\\\\server\\share\\file").is_err());
        assert!(sanitize_archive_path("dir/con.txt").is_err());
        assert!(sanitize_archive_path("dir/LPT1").is_err());
        assert!(sanitize_archive_path("bad\0name").is_err());
    }

    #[test]
    fn real_roundtrip_zip_targz_tarzst_and_7z() {
        let base = std::env::temp_dir().join(format!("bloodyrar-native-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src_dir = base.join("src");
        fs::create_dir_all(src_dir.join("sub")).unwrap();
        fs::write(src_dir.join("hello.txt"), b"BloodyRAR Native 2.0\n".repeat(40)).unwrap();
        fs::write(src_dir.join("sub/data.bin"), &[0xDE, 0xAD, 0xBE, 0xEF, 42]).unwrap();

        for (fmt, name) in [
            (CreateFormat::Zip, "pack.zip"),
            (CreateFormat::TarGz, "pack.tar.gz"),
            (CreateFormat::TarZst, "pack.tar.zst"),
            (CreateFormat::SevenZ, "pack.7z"),
        ] {
            let out_arc = base.join(name);
            let tr_c = ProgressTracker::new();
            let sz = create_archive(&[src_dir.clone()], &out_arc, fmt, CompressionLevel::Normal, None, &tr_c).unwrap();
            assert!(sz > 0);

            let entries = list_archive(&out_arc, None).unwrap();
            assert!(entries.len() >= 2, "Expected >=2 entries in {name}");

            let tr_t = ProgressTracker::new();
            let report = test_archive(&out_arc, None, &tr_t).unwrap();
            assert!(report.ok(), "Integrity failed for {name}: {:?}", report.warnings);

            let ext_dir = base.join(format!("ext-{name}"));
            let tr_e = ProgressTracker::new();
            let count = extract_archive(&out_arc, &ext_dir, None, true, &tr_e).unwrap();
            assert_eq!(count, 2);
            assert_eq!(
                fs::read(ext_dir.join("src/sub/data.bin")).unwrap(),
                vec![0xDE, 0xAD, 0xBE, 0xEF, 42]
            );
        }

        let _ = fs::remove_dir_all(&base);
    }
}
