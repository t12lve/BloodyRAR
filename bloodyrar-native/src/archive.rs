use crc32fast::Hasher as Crc32Hasher;
use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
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

const CANCELLED_MSG: &str = "Opération annulée.";

/// Compte les octets lus et interrompt la lecture dès que l'utilisateur annule.
struct ProgressReader<'a, R> {
    inner: R,
    tracker: &'a ProgressTracker,
}

impl<R: Read> Read for ProgressReader<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.tracker.cancelled.load(Ordering::Relaxed) {
            return Err(io::Error::other(CANCELLED_MSG));
        }
        let n = self.inner.read(buf)?;
        self.tracker.bytes_done.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

/// Équivalent en écriture, pour les décodeurs qui poussent eux-mêmes les données (RAR).
struct ProgressWriter<'a, W> {
    inner: W,
    tracker: &'a ProgressTracker,
}

impl<W: Write> Write for ProgressWriter<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.tracker.cancelled.load(Ordering::Relaxed) {
            return Err(io::Error::other(CANCELLED_MSG));
        }
        let n = self.inner.write(buf)?;
        self.tracker.bytes_done.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Vrai si les deux chemins désignent le même fichier existant.
fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Nom d'archive proposé : nom complet d'un dossier, nom sans extension d'un fichier.
pub fn default_archive_base(source: &Path) -> String {
    let name = if source.is_dir() {
        source.file_name()
    } else {
        source.file_stem().or_else(|| source.file_name())
    };
    name.map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Archive_BloodyRAR".into())
}

/// Premier chemin libre parmi `base.ext`, `base (2).ext`, `base (3).ext`...
pub fn unique_output_path(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let mut candidate = dir.join(format!("{base}.{ext}"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{base} ({n}).{ext}"));
        n += 1;
    }
    candidate
}

fn zip_datetime(t: SystemTime) -> Option<zip::DateTime> {
    let local: chrono::DateTime<chrono::Local> = t.into();
    zip::DateTime::try_from(local.naive_local()).ok()
}

fn system_time_from_zip(dt: zip::DateTime) -> Option<SystemTime> {
    let naive = chrono::NaiveDateTime::try_from(dt).ok()?;
    naive
        .and_local_timezone(chrono::Local)
        .earliest()
        .map(SystemTime::from)
}

/// Écrit via `fill` dans un fichier temporaire puis le renomme en `out_path` : un échec
/// (mot de passe faux, archive corrompue, annulation) n'abîme jamais un fichier existant.
fn write_output_file(
    archive_path: &Path,
    out_path: &Path,
    modified: Option<SystemTime>,
    fill: impl FnOnce(&mut File) -> Result<(), String>,
) -> Result<(), String> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    if same_file(archive_path, out_path) {
        return Err(format!(
            "L'archive contient un fichier qui l'écraserait : {}",
            out_path.display()
        ));
    }
    let fail = |e: io::Error| format!("Écriture de {} impossible : {e}", out_path.display());
    let parent = out_path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|e| format!("Création de {} impossible : {e}", parent.display()))?;
    let tmp = parent.join(format!(
        ".brar-{}-{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = File::create(&tmp).map_err(fail)?;
    let written = fill(&mut file).and_then(|_| {
        if let Some(t) = modified {
            let _ = file.set_modified(t);
        }
        drop(file);
        fs::rename(&tmp, out_path).map_err(fail)
    });
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// `name.part3.rar` → volumes `part1`, `part2`... ; `name.rar` → `name.r00`, `name.r01`...
fn rar_volume_paths(path: &Path) -> Vec<PathBuf> {
    let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let lower = name.to_ascii_lowercase();
    let part = lower.strip_suffix(".rar").and_then(|stem| {
        let at = stem.rfind(".part")?;
        let digits = &stem[at + 5..];
        (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
            .then_some((at + 5, digits.len()))
    });
    let numbered = |n: usize| match part {
        Some((at, width)) => {
            path.with_file_name(format!("{}{n:0width$}{}", &name[..at], &name[at + width..]))
        }
        None => path.with_extension(format!("r{:02}", n - 1)),
    };
    let mut volumes = vec![path.to_path_buf()];
    let mut n = 1;
    if part.is_some() {
        if !numbered(1).is_file() {
            return volumes;
        }
        volumes = vec![numbered(1)];
        n = 2;
    }
    while numbered(n).is_file() {
        volumes.push(numbered(n));
        n += 1;
    }
    volumes
}

fn rar_error(e: unrar_rs::RarError) -> String {
    use unrar_rs::RarError as E;
    match e {
        E::EncryptedArchive | E::EncryptedMember { .. } => {
            "Archive RAR chiffrée : saisissez le mot de passe.".into()
        }
        E::InvalidPassword | E::WrongPassword { .. } => "Mot de passe RAR incorrect.".into(),
        E::MissingVolume { .. } => format!("Un volume de l'archive RAR est manquant : {e}"),
        _ => format!("Archive RAR invalide : {e}"),
    }
}

fn open_rar(path: &Path, password: Option<&str>) -> Result<unrar_rs::RarArchive, String> {
    let open = |p: &Path| File::open(p).map_err(|e| format!("Ouverture impossible : {e}"));
    let volumes = rar_volume_paths(path);
    let first = open(&volumes[0])?;
    let mut rar = match password.filter(|s| !s.is_empty()) {
        Some(pw) => unrar_rs::RarArchive::open_with_password(first, pw),
        None => unrar_rs::RarArchive::open(first),
    }
    .map_err(rar_error)?;
    for (i, volume) in volumes.iter().enumerate().skip(1) {
        rar.add_volume(i, Box::new(open(volume)?)).map_err(rar_error)?;
    }
    Ok(rar)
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
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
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
        // Windows ignore les points et espaces finaux : « .. » déguisé ou nom réservé.
        #[cfg(windows)]
        let seg = seg.trim_end_matches(['.', ' ']);
        #[cfg(windows)]
        if seg.is_empty() {
            return Err(format!("Nom Windows invalide bloqué : {raw}"));
        }
        if is_windows_reserved_device(seg) {
            return Err(format!("Nom de périphérique Windows réservé bloqué : {seg}"));
        }
        // Caractères interdits par Windows (« : » créerait sinon un flux NTFS caché).
        #[cfg(windows)]
        let seg = &seg.replace(['<', '>', ':', '"', '|', '?', '*'], "_");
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
            let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|e| format!("Archive ZIP invalide : {e}"))?;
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
            let rar = open_rar(path, password)?;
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
                .map_err(sevenz_error)?;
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
            list_tar_reader(MultiGzDecoder::new(f), "Gzip / Tar")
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
        if entry.header().entry_type().is_pax_global_extensions() || (is_dir && is_root_entry(&p)) {
            continue;
        }
        let size = entry.size();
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
            let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|e| e.to_string())?;
            if let Some(pw) = password.filter(|s| !s.is_empty()) {
                let entry = zip
                    .by_name_decrypt(entry_path, pw.as_bytes())
                    .map_err(zip_error)?;
                entry
                    .take(max_bytes as u64)
                    .read_to_end(&mut buf)
                    .map_err(|e| e.to_string())?;
            } else {
                let entry = zip
                    .by_name(entry_path)
                    .map_err(zip_error)?;
                entry
                    .take(max_bytes as u64)
                    .read_to_end(&mut buf)
                    .map_err(|e| e.to_string())?;
            }
            Ok(buf)
        }
        ArchiveFormat::Rar => {
            let mut rar = open_rar(archive_path, password)?;
            let entry = rar.by_name(entry_path).map_err(rar_error)?;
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
                        r.take(max_bytes as u64).read_to_end(&mut buf)?;
                        return Ok(false);
                    }
                    Ok(true)
                })
                .map_err(|e| e.to_string())?;
            Ok(buf)
        }
        ArchiveFormat::Tar => preview_tar(File::open(archive_path).map_err(|e| e.to_string())?, entry_path, max_bytes),
        ArchiveFormat::TarGz => preview_tar(MultiGzDecoder::new(File::open(archive_path).map_err(|e| e.to_string())?), entry_path, max_bytes),
        ArchiveFormat::TarZst => {
            let dec = zstd::stream::read::Decoder::new(File::open(archive_path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            preview_tar(dec, entry_path, max_bytes)
        }
        ArchiveFormat::Gz => {
            let dec = MultiGzDecoder::new(File::open(archive_path).map_err(|e| e.to_string())?);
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
            return Err(CANCELLED_MSG.into());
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
            BufReader::new(File::open(archive_path).map_err(|e| e.to_string())?),
            archive_path,
            dest_dir,
            overwrite,
            tracker,
        )?,
        ArchiveFormat::TarGz => extract_tar(
            MultiGzDecoder::new(File::open(archive_path).map_err(|e| e.to_string())?),
            archive_path,
            dest_dir,
            overwrite,
            tracker,
        )?,
        ArchiveFormat::TarZst => {
            let dec = zstd::stream::read::Decoder::new(
                File::open(archive_path).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            extract_tar(dec, archive_path, dest_dir, overwrite, tracker)?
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
            let mut extracted = 0;
            if overwrite || !out_path.exists() {
                let mut dec = MultiGzDecoder::new(File::open(archive_path).map_err(|e| e.to_string())?);
                write_output_file(archive_path, &out_path, None, |out| {
                    copy_with_progress(&mut dec, out, tracker).map(|_| ())
                })?;
                extracted = 1;
            }
            tracker.files_done.store(1, Ordering::Relaxed);
            extracted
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
            let mut extracted = 0;
            if overwrite || !out_path.exists() {
                let mut dec = zstd::stream::read::Decoder::new(
                    File::open(archive_path).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                write_output_file(archive_path, &out_path, None, |out| {
                    copy_with_progress(&mut dec, out, tracker).map(|_| ())
                })?;
                extracted = 1;
            }
            tracker.files_done.store(1, Ordering::Relaxed);
            extracted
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
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|e| format!("Archive ZIP invalide : {e}"))?;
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
            return Err(CANCELLED_MSG.into());
        }
        let mut entry = if let Some(pw) = password.filter(|s| !s.is_empty()) {
            zip.by_index_decrypt(i, pw.as_bytes())
                .map_err(zip_error)?
        } else {
            zip.by_index(i)
                .map_err(zip_error)?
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
            if out_path.exists() && !overwrite {
                tracker.bytes_done.fetch_add(entry.size(), Ordering::Relaxed);
            } else {
                let modified = entry.last_modified().and_then(system_time_from_zip);
                write_output_file(archive_path, &out_path, modified, |f| {
                    copy_with_progress(&mut entry, f, tracker)
                        .map(|_| ())
                        .map_err(|e| format!("{raw_name} : {e}"))
                })?;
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
    let mut rar = open_rar(archive_path, password)?;
    let meta: Vec<_> = rar
        .entries()
        .map(|m| (m.name.clone(), m.is_directory, m.unpacked_size.unwrap_or(0), m.mtime))
        .collect();
    let total_bytes: u64 = meta.iter().map(|m| m.2).sum();
    tracker.files_total.store(meta.len() as u64, Ordering::Relaxed);
    tracker.bytes_total.store(total_bytes, Ordering::Relaxed);

    let mut extracted = 0usize;
    for (idx, (raw_name, is_dir, size, mtime)) in meta.into_iter().enumerate() {
        if tracker.cancelled.load(Ordering::Relaxed) {
            return Err(CANCELLED_MSG.into());
        }
        let safe_rel = sanitize_archive_path(&raw_name)?;
        let out_path = dest_dir.join(&safe_rel);
        tracker.set_current(&raw_name);
        if is_dir {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if out_path.exists() && !overwrite {
                tracker.bytes_done.fetch_add(size, Ordering::Relaxed);
            } else {
                write_output_file(archive_path, &out_path, mtime, |f| {
                    let mut out = ProgressWriter { inner: f, tracker };
                    rar.by_index(idx)
                        .map_err(|e| format!("{raw_name} : {}", rar_error(e)))?
                        .copy_to(&mut out)
                        .map(|_| ())
                        .map_err(|e| format!("{raw_name} : {}", rar_error(e)))
                })?;
                extracted += 1;
            }
        }
        tracker.files_done.fetch_add(1, Ordering::Relaxed);
    }
    Ok(extracted)
}

fn zip_error(e: zip::result::ZipError) -> String {
    use zip::result::ZipError as E;
    match e {
        E::UnsupportedArchive(E::PASSWORD_REQUIRED) => {
            "Archive ZIP chiffrée : saisissez le mot de passe.".into()
        }
        E::InvalidPassword => "Mot de passe ZIP incorrect.".into(),
        _ => format!("Archive ZIP illisible : {e}"),
    }
}

fn sevenz_error(e: sevenz_rust2::Error) -> String {
    use sevenz_rust2::Error as E;
    match e {
        E::PasswordRequired => "Archive 7Z chiffrée : saisissez le mot de passe.".into(),
        E::MaybeBadPassword(_) => "Mot de passe 7Z incorrect (ou archive corrompue).".into(),
        _ => format!("Archive 7Z invalide ou corrompue : {e}"),
    }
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
        .map_err(sevenz_error)?;
    let total_files = reader.archive().files.len() as u64;
    let total_bytes: u64 = reader.archive().files.iter().map(|f| f.size).sum();
    tracker.files_total.store(total_files, Ordering::Relaxed);
    tracker.bytes_total.store(total_bytes, Ordering::Relaxed);

    let pw_given = password.is_some_and(|s| !s.is_empty());
    let mut extracted = 0usize;
    let mut extract_err: Option<String> = None;
    let res = reader.for_each_entries(|entry, r| {
        let mut extract_one = || -> Result<(), String> {
            if tracker.cancelled.load(Ordering::Relaxed) {
                return Err(CANCELLED_MSG.into());
            }
            tracker.set_current(&entry.name);
            let out_path = dest_dir.join(sanitize_archive_path(&entry.name)?);
            if entry.is_directory {
                fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
            } else if out_path.exists() && !overwrite {
                tracker.bytes_done.fetch_add(entry.size, Ordering::Relaxed);
            } else {
                let modified = entry
                    .has_last_modified_date
                    .then(|| SystemTime::from(entry.last_modified_date));
                write_output_file(archive_path, &out_path, modified, |f| {
                    copy_with_progress(&mut &mut *r, f, tracker)
                        .map(|_| ())
                        .map_err(|e| format!("{} : {e}", entry.name))
                })?;
                extracted += 1;
            }
            tracker.files_done.fetch_add(1, Ordering::Relaxed);
            Ok(())
        };
        // `Ok(false)` ne sauterait que le bloc courant : seule une erreur arrête vraiment l'extraction.
        extract_one().map(|_| true).map_err(|e| {
            extract_err = Some(e.clone());
            io::Error::other(e).into()
        })
    });
    if let Some(err) = extract_err {
        if pw_given && !tracker.cancelled.load(Ordering::Relaxed) {
            return Err(format!("Mot de passe 7Z incorrect ou archive corrompue ({err})"));
        }
        return Err(err);
    }
    res.map_err(sevenz_error)?;
    Ok(extracted)
}

/// `tar -C dossier -cf x.tar .` crée une entrée « ./ » pour la racine elle-même.
fn is_root_entry(path: &str) -> bool {
    path.split(['/', '\\']).all(|s| s.is_empty() || s == ".")
}

/// Lit la fin du flux : c'est là que gzip vérifie sa somme de contrôle.
fn drain_tar<R: Read>(tar: tar::Archive<R>) -> Result<(), String> {
    io::copy(&mut tar.into_inner(), &mut io::sink())
        .map(|_| ())
        .map_err(|e| format!("Archive TAR tronquée ou corrompue : {e}"))
}

/// Copie le contenu d'une entrée TAR et refuse un contenu plus court qu'annoncé.
fn copy_tar_entry<R: Read, W: Write>(
    entry: &mut tar::Entry<'_, R>,
    writer: &mut W,
    name: &str,
    tracker: &ProgressTracker,
) -> Result<u64, String> {
    let expected = entry.size();
    let (n, _) = copy_with_progress(entry, writer, tracker).map_err(|e| format!("{name} : {e}"))?;
    if n != expected {
        return Err(format!("{name} : archive tronquée ({n} octets sur {expected})"));
    }
    Ok(n)
}

fn extract_tar<R: Read>(
    reader: R,
    archive_path: &Path,
    dest_dir: &Path,
    overwrite: bool,
    tracker: &Arc<ProgressTracker>,
) -> Result<usize, String> {
    let mut tar = tar::Archive::new(reader);
    let mut extracted = 0usize;
    for entry_res in tar.entries().map_err(|e| format!("Archive TAR invalide : {e}"))? {
        if tracker.cancelled.load(Ordering::Relaxed) {
            return Err(CANCELLED_MSG.into());
        }
        let mut entry = entry_res.map_err(|e| format!("Entrée TAR corrompue : {e}"))?;
        let raw_name = entry
            .path()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        let kind = entry.header().entry_type();
        // Liens symboliques et fichiers spéciaux : non recréés (ils sortiraient du dossier).
        if kind.is_symlink()
            || kind.is_fifo()
            || kind.is_character_special()
            || kind.is_block_special()
            || kind.is_pax_global_extensions()
            || (kind.is_dir() && is_root_entry(&raw_name))
        {
            continue;
        }
        let out_path = dest_dir.join(sanitize_archive_path(&raw_name)?);
        tracker.set_current(&raw_name);
        if kind.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else if !out_path.exists() || overwrite {
            let modified = entry
                .header()
                .mtime()
                .ok()
                .map(|secs| UNIX_EPOCH + Duration::from_secs(secs));
            if kind.is_hard_link() {
                // Un lien physique n'a pas de contenu : on recopie le fichier déjà extrait.
                let target = entry
                    .link_name()
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("{raw_name} : lien sans cible"))?;
                let target = dest_dir.join(sanitize_archive_path(&target.to_string_lossy())?);
                let mut source = File::open(&target)
                    .map_err(|e| format!("{raw_name} : cible du lien introuvable ({e})"))?;
                write_output_file(archive_path, &out_path, modified, |f| {
                    io::copy(&mut source, f).map(|_| ()).map_err(|e| format!("{raw_name} : {e}"))
                })?;
            } else {
                write_output_file(archive_path, &out_path, modified, |f| {
                    copy_tar_entry(&mut entry, f, &raw_name, tracker).map(|_| ())
                })?;
            }
            extracted += 1;
        }
        tracker.files_done.fetch_add(1, Ordering::Relaxed);
    }
    drain_tar(tar)?;
    Ok(extracted)
}

/// Relit réellement le contenu de chaque entrée, contrairement à un simple listage.
fn test_tar<R: Read>(
    reader: R,
    tracker: &ProgressTracker,
    warnings: &mut Vec<String>,
) -> Result<(usize, u64), String> {
    let mut tar = tar::Archive::new(reader);
    let mut files = 0usize;
    let mut bytes = 0u64;
    for entry_res in tar.entries().map_err(|e| format!("Archive TAR invalide : {e}"))? {
        if tracker.cancelled.load(Ordering::Relaxed) {
            return Err(CANCELLED_MSG.into());
        }
        let mut entry = entry_res.map_err(|e| format!("Entrée TAR corrompue : {e}"))?;
        let name = entry.path().map_err(|e| e.to_string())?.to_string_lossy().to_string();
        let kind = entry.header().entry_type();
        if kind.is_pax_global_extensions() || (kind.is_dir() && is_root_entry(&name)) {
            continue;
        }
        tracker.set_current(&name);
        if let Err(e) = sanitize_archive_path(&name) {
            warnings.push(format!("Zip-Slip : {e}"));
        }
        if !kind.is_dir() {
            files += 1;
            bytes += copy_tar_entry(&mut entry, &mut io::sink(), &name, tracker)?;
        }
        tracker.files_done.fetch_add(1, Ordering::Relaxed);
    }
    drain_tar(tar)?;
    Ok((files, bytes))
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
            let mut zip = ZipArchive::new(BufReader::new(file)).map_err(|e| e.to_string())?;
            tracker.files_total.store(zip.len() as u64, Ordering::Relaxed);
            for i in 0..zip.len() {
                if tracker.cancelled.load(Ordering::Relaxed) {
                    return Err(CANCELLED_MSG.into());
                }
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
            let mut rar = open_rar(archive_path, password)?;
            let meta: Vec<(String, bool, u64)> = rar
                .entries()
                .map(|m| (m.name.clone(), m.is_directory, m.unpacked_size.unwrap_or(0)))
                .collect();
            tracker.files_total.store(meta.len() as u64, Ordering::Relaxed);
            for (idx, (name, is_dir, size)) in meta.into_iter().enumerate() {
                if tracker.cancelled.load(Ordering::Relaxed) {
                    return Err(CANCELLED_MSG.into());
                }
                tracker.set_current(&name);
                if let Err(e) = sanitize_archive_path(&name) {
                    warnings.push(format!("Zip-Slip : {e}"));
                }
                if !is_dir {
                    total_files += 1;
                    let mut sink = ProgressWriter { inner: io::sink(), tracker };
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
                sevenz_rust2::ArchiveReader::open(archive_path, pw).map_err(sevenz_error)?;
            tracker
                .files_total
                .store(reader.archive().files.len() as u64, Ordering::Relaxed);
            reader
                .for_each_entries(|entry, r| {
                    if tracker.cancelled.load(Ordering::Relaxed) {
                        return Err(io::Error::other(CANCELLED_MSG).into());
                    }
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
                .map_err(sevenz_error)?;
        }
        ArchiveFormat::Tar | ArchiveFormat::TarGz | ArchiveFormat::TarZst => {
            let file = File::open(archive_path).map_err(|e| e.to_string())?;
            let reader: Box<dyn Read> = match fmt {
                ArchiveFormat::TarGz => Box::new(MultiGzDecoder::new(file)),
                ArchiveFormat::TarZst => {
                    Box::new(zstd::stream::read::Decoder::new(file).map_err(|e| e.to_string())?)
                }
                _ => Box::new(BufReader::new(file)),
            };
            (total_files, total_bytes) = test_tar(reader, tracker, &mut warnings)?;
            passed_files = total_files;
        }
        ArchiveFormat::Gz | ArchiveFormat::Zst => {
            total_files = 1;
            tracker.files_total.store(1, Ordering::Relaxed);
            let mut sink = io::sink();
            let res = if fmt == ArchiveFormat::Gz {
                let mut dec = MultiGzDecoder::new(File::open(archive_path).map_err(|e| e.to_string())?);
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

    if tracker.cancelled.load(Ordering::Relaxed) {
        return Err(CANCELLED_MSG.into());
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

struct SourceItem {
    disk_path: PathBuf,
    archive_path: String,
    size: u64,
    is_dir: bool,
}

/// Deux sources de même nom (dossiers différents) deviennent « nom.ext » et « nom (2).ext ».
fn unique_root_name(name: String, used: &mut HashSet<String>) -> String {
    let mut candidate = name.clone();
    let mut n = 2;
    while !used.insert(candidate.to_lowercase()) {
        candidate = match name.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() => format!("{stem} ({n}).{ext}"),
            _ => format!("{name} ({n})"),
        };
        n += 1;
    }
    candidate
}

fn collect_disk_sources(sources: &[PathBuf], out_path: &Path) -> Result<Vec<SourceItem>, String> {
    let mut items = Vec::new();
    let mut used_names = HashSet::new();
    // L'archive de sortie peut se trouver dans un dossier compressé : elle ne doit pas s'inclure elle-même.
    let existing_output = fs::canonicalize(out_path).ok();
    let out_name = out_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    for src in sources {
        let meta = fs::metadata(src)
            .map_err(|e| format!("Source introuvable ({}) : {e}", src.display()))?;
        let root_name = unique_root_name(
            src.file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Lecteur".into()),
            &mut used_names,
        );
        if meta.is_file() {
            items.push(SourceItem {
                disk_path: src.clone(),
                archive_path: root_name,
                size: meta.len(),
                is_dir: false,
            });
            continue;
        }
        for entry in WalkDir::new(src) {
            // Ignorer une erreur ici produirait une archive incomplète sans prévenir.
            let entry = entry.map_err(|e| format!("Lecture impossible : {e}"))?;
            let is_dir = entry.file_type().is_dir();
            if !is_dir && !entry.file_type().is_file() {
                continue;
            }
            if existing_output.is_some()
                && entry.file_name().to_string_lossy().to_lowercase() == out_name
                && fs::canonicalize(entry.path()).ok() == existing_output
            {
                continue;
            }
            let rel = entry
                .path()
                .strip_prefix(src)
                .unwrap_or(entry.path())
                .to_string_lossy()
                .replace('\\', "/");
            items.push(SourceItem {
                disk_path: entry.path().to_path_buf(),
                archive_path: if rel.is_empty() {
                    root_name.clone()
                } else {
                    format!("{root_name}/{rel}")
                },
                size: if is_dir {
                    0
                } else {
                    entry.metadata().map(|m| m.len()).unwrap_or(0)
                },
                is_dir,
            });
        }
    }
    Ok(items)
}

fn open_source(item: &SourceItem) -> Result<File, String> {
    File::open(&item.disk_path)
        .map_err(|e| format!("Lecture de {} impossible : {e}", item.disk_path.display()))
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
    if sources.iter().any(|s| same_file(s, out_path)) {
        return Err(format!(
            "« {} » est à la fois la source et la destination : choisissez un autre nom.",
            out_path.display()
        ));
    }
    let file_name = out_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .ok_or_else(|| "Nom d'archive invalide.".to_string())?;
    tracker.set_status("Analyse des fichiers...");
    let items = collect_disk_sources(sources, out_path)?;
    let file_count = items.iter().filter(|i| !i.is_dir).count();
    let total_bytes: u64 = items.iter().map(|i| i.size).sum();
    tracker.files_total.store(file_count as u64, Ordering::Relaxed);
    tracker.bytes_total.store(total_bytes, Ordering::Relaxed);
    tracker.set_status(format!(
        "Création de {} ({})...",
        out_path.display(),
        format.label()
    ));

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Création de {} impossible : {e}", parent.display()))?;
        }
    }

    // On écrit à côté puis on renomme : une erreur ou une annulation ne laisse jamais
    // d'archive tronquée et n'abîme pas une archive existante du même nom.
    let tmp_path = out_path.with_file_name(format!("{file_name}.{}.tmp", std::process::id()));
    let written = write_archive_file(&items, &tmp_path, format, level, password, tracker)
        .and_then(|_| {
            fs::rename(&tmp_path, out_path)
                .map_err(|e| format!("Enregistrement de {} impossible : {e}", out_path.display()))
        });
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp_path);
        return Err(if tracker.cancelled.load(Ordering::Relaxed) {
            CANCELLED_MSG.into()
        } else {
            e
        });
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
        file_count,
        format_bytes_fr(final_size)
    ));
    tracker.finished.store(true, Ordering::SeqCst);
    Ok(final_size)
}

fn write_archive_file(
    items: &[SourceItem],
    out_path: &Path,
    format: CreateFormat,
    level: CompressionLevel,
    password: Option<&str>,
    tracker: &Arc<ProgressTracker>,
) -> Result<(), String> {
    let out_file = File::create(out_path)
        .map_err(|e| format!("Écriture dans ce dossier impossible ({}) : {e}", out_path.display()))?;
    match format {
        CreateFormat::Zip => write_zip_items(out_file, items, level, password, tracker),
        CreateFormat::SevenZ => write_7z_items(out_file, items, level, tracker),
        CreateFormat::Tar => {
            let out = write_tar_items(BufWriter::new(out_file), items, tracker)?;
            out.into_inner().map_err(|e| e.to_string())?;
            Ok(())
        }
        CreateFormat::TarGz => {
            let gz_level = match level {
                CompressionLevel::Store => Compression::none(),
                CompressionLevel::Fast => Compression::fast(),
                CompressionLevel::Normal => Compression::default(),
                CompressionLevel::Best => Compression::best(),
            };
            let enc = write_tar_items(GzEncoder::new(out_file, gz_level), items, tracker)?;
            enc.finish().map_err(|e| e.to_string())?;
            Ok(())
        }
        CreateFormat::TarZst => {
            let zst_level = match level {
                CompressionLevel::Store => 1,
                CompressionLevel::Fast => 3,
                CompressionLevel::Normal => 6,
                CompressionLevel::Best => 15,
            };
            let enc = zstd::stream::write::Encoder::new(out_file, zst_level)
                .map_err(|e| e.to_string())?;
            write_tar_items(enc, items, tracker)?
                .finish()
                .map_err(|e| e.to_string())?;
            Ok(())
        }
    }
}

fn write_zip_items(
    out_file: File,
    items: &[SourceItem],
    level: CompressionLevel,
    password: Option<&str>,
    tracker: &ProgressTracker,
) -> Result<(), String> {
    let mut writer = ZipWriter::new(BufWriter::new(out_file));
    let deflate = |lvl| {
        SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(lvl))
    };
    let mut base_opts = match level {
        CompressionLevel::Store => {
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored)
        }
        CompressionLevel::Fast => deflate(3),
        CompressionLevel::Normal => deflate(6),
        CompressionLevel::Best => deflate(9),
    };
    if let Some(pw) = password.filter(|s| !s.is_empty()) {
        base_opts = base_opts.with_aes_encryption(zip::AesMode::Aes256, pw);
    }
    for item in items {
        tracker.set_current(&item.archive_path);
        // Zip64 obligatoire dès 4 Go ; marge pour les données que Deflate fait légèrement grossir.
        let mut opts = base_opts.large_file(item.size >= 0xF000_0000);
        let modified = fs::metadata(&item.disk_path).and_then(|m| m.modified()).ok();
        if let Some(dt) = modified.and_then(zip_datetime) {
            opts = opts.last_modified_time(dt);
        }
        if item.is_dir {
            writer
                .add_directory(&item.archive_path, opts)
                .map_err(|e| format!("Écriture ZIP échouée : {e}"))?;
            continue;
        }
        let mut f = open_source(item)?;
        writer
            .start_file(&item.archive_path, opts)
            .map_err(|e| format!("Écriture ZIP échouée : {e}"))?;
        copy_with_progress(&mut f, &mut writer, tracker)
            .map_err(|e| format!("{} : {e}", item.archive_path))?;
        tracker.files_done.fetch_add(1, Ordering::Relaxed);
    }
    let mut out = writer.finish().map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())
}

fn write_7z_items(
    out_file: File,
    items: &[SourceItem],
    level: CompressionLevel,
    tracker: &ProgressTracker,
) -> Result<(), String> {
    use sevenz_rust2::encoder_options::Lzma2Options;
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().min(4) as u32)
        .unwrap_or(1);
    const CHUNK: u64 = 32 * 1024 * 1024;
    let method: sevenz_rust2::EncoderConfiguration = match level {
        CompressionLevel::Store => sevenz_rust2::EncoderMethod::COPY.into(),
        CompressionLevel::Fast => Lzma2Options::from_level_mt(3, threads, CHUNK).into(),
        CompressionLevel::Normal => Lzma2Options::from_level_mt(6, threads, CHUNK).into(),
        // Un seul thread : meilleur taux, et la mémoire du niveau 9 reste raisonnable.
        CompressionLevel::Best => Lzma2Options::from_level(9).into(),
    };
    let mut writer = sevenz_rust2::ArchiveWriter::new(out_file).map_err(|e| e.to_string())?;
    writer.set_content_methods(vec![method]);
    for item in items {
        if tracker.cancelled.load(Ordering::Relaxed) {
            return Err(CANCELLED_MSG.into());
        }
        tracker.set_current(&item.archive_path);
        let entry =
            sevenz_rust2::ArchiveEntry::from_path(&item.disk_path, item.archive_path.clone());
        let source = if item.is_dir {
            None
        } else {
            Some(ProgressReader {
                inner: open_source(item)?,
                tracker,
            })
        };
        writer
            .push_archive_entry(entry, source)
            .map_err(|e| format!("Compression 7Z échouée sur {} : {e}", item.archive_path))?;
        if !item.is_dir {
            tracker.files_done.fetch_add(1, Ordering::Relaxed);
        }
    }
    writer.finish().map_err(|e| e.to_string())?;
    Ok(())
}

fn write_tar_items<W: Write>(
    writer: W,
    items: &[SourceItem],
    tracker: &ProgressTracker,
) -> Result<W, String> {
    let mut builder = tar::Builder::new(writer);
    for item in items {
        if tracker.cancelled.load(Ordering::Relaxed) {
            return Err(CANCELLED_MSG.into());
        }
        tracker.set_current(&item.archive_path);
        let fail = |e: io::Error| format!("Écriture TAR échouée sur {} : {e}", item.archive_path);
        if item.is_dir {
            builder
                .append_dir(&item.archive_path, &item.disk_path)
                .map_err(fail)?;
            continue;
        }
        let file = open_source(item)?;
        let meta = file.metadata().map_err(fail)?;
        let mut header = tar::Header::new_gnu();
        header.set_metadata(&meta);
        // `take` : un fichier qui grossit pendant la lecture ne doit pas décaler l'archive.
        let source = ProgressReader { inner: file, tracker }.take(meta.len());
        builder
            .append_data(&mut header, &item.archive_path, source)
            .map_err(fail)?;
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

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bloodyrar-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    const ALL_FORMATS: [CreateFormat; 5] = [
        CreateFormat::Zip,
        CreateFormat::SevenZ,
        CreateFormat::TarGz,
        CreateFormat::TarZst,
        CreateFormat::Tar,
    ];

    #[test]
    fn output_inside_source_folder_does_not_swallow_itself() {
        for fmt in ALL_FORMATS {
            let base = temp_dir(&format!("self-{}", fmt.ext()));
            fs::create_dir_all(base.join("vide")).unwrap();
            fs::write(base.join("a.txt"), b"contenu").unwrap();
            let out = base.join(format!("sortie.{}", fmt.ext()));
            for _ in 0..2 {
                let tr = ProgressTracker::new();
                create_archive(&[base.clone()], &out, fmt, CompressionLevel::Fast, None, &tr).unwrap();
                let entries = list_archive(&out, None).unwrap();
                assert_eq!(entries.iter().filter(|e| !e.is_dir).count(), 1, "{fmt:?}");
                assert!(
                    entries.iter().any(|e| e.is_dir && e.name == "vide"),
                    "dossier vide perdu ({fmt:?})"
                );
            }
            fs::remove_dir_all(&base).unwrap();
        }
    }

    #[test]
    fn never_overwrites_its_own_source() {
        let base = temp_dir("src");
        let zip = base.join("Calques.zip");
        fs::write(&zip, b"donnees precieuses").unwrap();
        let tr = ProgressTracker::new();
        assert!(create_archive(&[zip.clone()], &zip, CreateFormat::Zip, CompressionLevel::Normal, None, &tr).is_err());
        assert_eq!(fs::read(&zip).unwrap(), b"donnees precieuses");
        assert_eq!(unique_output_path(&base, "Calques", "zip"), base.join("Calques (2).zip"));
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn cancelled_creation_keeps_previous_archive_and_leaves_no_temp() {
        for fmt in ALL_FORMATS {
            let base = temp_dir(&format!("cancel-{}", fmt.ext()));
            let src = base.join("a.bin");
            fs::write(&src, vec![7u8; 300_000]).unwrap();
            let out = base.join("x.arc");
            fs::write(&out, b"ancienne").unwrap();
            let tr = ProgressTracker::new();
            tr.cancelled.store(true, Ordering::SeqCst);
            assert!(create_archive(&[src], &out, fmt, CompressionLevel::Normal, None, &tr).is_err());
            assert_eq!(fs::read(&out).unwrap(), b"ancienne");
            assert_eq!(fs::read_dir(&base).unwrap().count(), 2, "{fmt:?}");
            fs::remove_dir_all(&base).unwrap();
        }
    }

    #[test]
    fn cancelled_7z_extraction_stops_with_error() {
        let base = temp_dir("cancel7z");
        for i in 0..3 {
            fs::write(base.join(format!("{i}.txt")), b"x").unwrap();
        }
        let srcs: Vec<_> = (0..3).map(|i| base.join(format!("{i}.txt"))).collect();
        let out = base.join("p.7z");
        create_archive(&srcs, &out, CreateFormat::SevenZ, CompressionLevel::Store, None, &ProgressTracker::new()).unwrap();
        let tr = ProgressTracker::new();
        tr.cancelled.store(true, Ordering::SeqCst);
        assert!(extract_archive(&out, &base.join("d"), None, true, &tr).is_err());
        assert_eq!(fs::read_dir(base.join("d")).unwrap().count(), 0);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn same_named_sources_and_dates_survive() {
        let base = temp_dir("dup");
        for d in ["un", "deux"] {
            fs::create_dir_all(base.join(d)).unwrap();
            fs::write(base.join(d).join("photo.jpg"), d).unwrap();
        }
        let old = UNIX_EPOCH + Duration::from_secs(1_500_000_000);
        File::options()
            .write(true)
            .open(base.join("un/photo.jpg"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        for fmt in ALL_FORMATS {
            let out = base.join(format!("p.{}", fmt.ext()));
            let srcs = [base.join("un/photo.jpg"), base.join("deux/photo.jpg")];
            create_archive(&srcs, &out, fmt, CompressionLevel::Normal, None, &ProgressTracker::new()).unwrap();
            let dest = base.join(format!("out-{}", fmt.ext()));
            extract_archive(&out, &dest, None, true, &ProgressTracker::new()).unwrap();
            assert_eq!(fs::read(dest.join("photo.jpg")).unwrap(), b"un");
            assert_eq!(fs::read(dest.join("photo (2).jpg")).unwrap(), b"deux");
            let got = fs::metadata(dest.join("photo.jpg")).unwrap().modified().unwrap();
            assert_eq!(got, old, "{fmt:?}");
        }
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn encrypted_zip_roundtrip_and_wrong_password() {
        let base = temp_dir("aes");
        fs::write(base.join("s.txt"), b"secret").unwrap();
        let out = base.join("s.zip");
        create_archive(&[base.join("s.txt")], &out, CreateFormat::Zip, CompressionLevel::Normal, Some("clé"), &ProgressTracker::new()).unwrap();
        let dest = base.join("d");
        assert!(extract_archive(&out, &dest, None, true, &ProgressTracker::new()).is_err());
        assert!(extract_archive(&out, &dest, Some("non"), true, &ProgressTracker::new()).is_err());
        extract_archive(&out, &dest, Some("clé"), true, &ProgressTracker::new()).unwrap();
        assert_eq!(fs::read(dest.join("s.txt")).unwrap(), b"secret");
        fs::remove_dir_all(&base).unwrap();
    }

    fn tar_with(entries: &[(tar::EntryType, &str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (kind, path, data) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(*kind);
            header.set_mode(0o644);
            if *kind == tar::EntryType::Link {
                header.set_size(0);
                builder.append_link(&mut header, path, std::str::from_utf8(data).unwrap()).unwrap();
            } else {
                header.set_size(data.len() as u64);
                // Écrit le nom tel quel : `append_data` retirerait le « ./ » testé ici.
                header.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
                header.set_cksum();
                builder.append(&header, *data).unwrap();
            }
        }
        builder.into_inner().unwrap()
    }

    #[test]
    fn tar_root_entry_hard_link_and_truncation() {
        use tar::EntryType as T;
        let base = temp_dir("tar");
        let tar = tar_with(&[
            (T::Directory, "./", b""),
            (T::Regular, "./1: intro.txt", b"bonjour"),
            (T::Link, "copie.txt", b"1: intro.txt"),
        ]);
        let arc = base.join("a.tar");
        fs::write(&arc, &tar).unwrap();
        let dest = base.join("d");
        let n = extract_archive(&arc, &dest, None, true, &ProgressTracker::new()).unwrap();
        assert_eq!(n, 2);
        assert_eq!(fs::read(dest.join("copie.txt")).unwrap(), b"bonjour");
        assert!(test_archive(&arc, None, &ProgressTracker::new()).unwrap().ok());

        let cut = base.join("cut.tar");
        fs::write(&cut, &tar[..512 * 2 + 3]).unwrap();
        assert!(test_archive(&cut, None, &ProgressTracker::new()).is_err());
        assert!(extract_archive(&cut, &base.join("d2"), None, true, &ProgressTracker::new()).is_err());
        assert_eq!(fs::read_dir(base.join("d2")).unwrap().count(), 0);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn concatenated_gzip_members_are_all_read() {
        let base = temp_dir("gz");
        let mut data = Vec::new();
        for part in [b"un ", b"2e "] {
            let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
            enc.write_all(part).unwrap();
            data.extend(enc.finish().unwrap());
        }
        let arc = base.join("t.txt.gz");
        fs::write(&arc, data).unwrap();
        extract_archive(&arc, &base.join("d"), None, true, &ProgressTracker::new()).unwrap();
        assert_eq!(fs::read(base.join("d/t.txt")).unwrap(), b"un 2e ");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn failed_extraction_keeps_the_existing_file() {
        let base = temp_dir("keep");
        fs::write(base.join("s.txt"), b"secret").unwrap();
        for fmt in [CreateFormat::Zip, CreateFormat::SevenZ] {
            let out = base.join(format!("p.{}", fmt.ext()));
            create_archive(&[base.join("s.txt")], &out, fmt, CompressionLevel::Store, None, &ProgressTracker::new()).unwrap();
            let mut data = fs::read(&out).unwrap();
            let at = data.windows(6).position(|w| w == b"secret").unwrap();
            data[at] ^= 0xFF;
            fs::write(&out, data).unwrap();
            let dest = base.join(format!("d-{}", fmt.ext()));
            fs::create_dir_all(&dest).unwrap();
            fs::write(dest.join("s.txt"), b"ancien").unwrap();
            assert!(extract_archive(&out, &dest, None, true, &ProgressTracker::new()).is_err(), "{fmt:?}");
            assert_eq!(fs::read(dest.join("s.txt")).unwrap(), b"ancien");
            assert_eq!(fs::read_dir(&dest).unwrap().count(), 1);
        }
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn rar_volume_names() {
        let base = temp_dir("vol");
        for f in ["a.part01.rar", "a.part02.rar", "b.rar", "b.r00"] {
            fs::write(base.join(f), b"").unwrap();
        }
        let two = vec![base.join("a.part01.rar"), base.join("a.part02.rar")];
        assert_eq!(rar_volume_paths(&base.join("a.part02.rar")), two);
        assert_eq!(rar_volume_paths(&base.join("b.rar")), vec![base.join("b.rar"), base.join("b.r00")]);
        fs::remove_dir_all(&base).unwrap();
    }
}
