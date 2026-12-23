import { useEffect, useMemo, useState } from 'react';
import { Download } from 'lucide-react';
import { INITIAL_ARCHIVES, INITIAL_EXPLORER_ITEMS, ExplorerFileItem } from './data/sampleArchives';
import { BLOOD_WORKSPACE_FILES } from './data/bloodWorkspaceSources';
import {
  AppSkin,
  ArchiveDocument,
  ContextMenuItem,
  CreateArchiveOptions,
  ExtractOptions,
  GpuBackend,
  IntegrityTestResult,
  TargetOs,
  buildRealZipBytes,
  computeCrc32Hex,
  formatBytesFr,
  parseRealZipBytes,
  stripArchiveExtension,
  verifyArchiveIntegrity,
} from './utils/archiveEngine';
import { BloodyRarIcon } from './components/BloodyRarIcon';
import { GitHubHeroPageView } from './components/GitHubHeroPageView';
import { ArchiveManagerView } from './components/ArchiveManagerView';
import { Win11ContextMenuView } from './components/Win11ContextMenuView';
import { BloodSourceStudioView } from './components/BloodSourceStudioView';
import { ExtractionBoxModal, ExtractionJob } from './components/ExtractionBoxModal';
import {
  DesktopInfo,
  decodeBase64ToBytes,
  getDesktopInfo,
  getLaunchFiles,
  isTauriDesktop,
  readLocalArchive,
} from './utils/desktopBridge';
import {
  BenchmarkDialog,
  CommentDialog,
  CreateArchiveDialog,
  ExtractDialog,
  IntegrityDialog,
} from './components/WinRarDialogs';

type ActiveTab = 'hero' | 'manager' | 'win11' | 'blood';

const GPU_LABELS: Record<GpuBackend, string> = {
  dx12: 'DirectX 12 (pkg/ui)',
  vulkan: 'Vulkan x64/ARM64 (pkg/ui)',
  metal: 'Metal ARM64 (pkg/ui)',
};

function triggerBrowserDownload(bytes: Uint8Array, filename: string) {
  const safeCopy = new Uint8Array(bytes.byteLength);
  safeCopy.set(bytes);
  const blob = new Blob([safeCopy], { type: 'application/zip' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export default function App() {
  const [activeTab, setActiveTab] = useState<ActiveTab>(() =>
    isTauriDesktop() ? 'manager' : 'hero'
  );
  const [desktopInfo, setDesktopInfo] = useState<DesktopInfo | null>(null);
  const [studioInitialPath, setStudioInitialPath] = useState<string | null>(null);
  const [darkMode, setDarkMode] = useState(true);
  const [skin, setSkin] = useState<AppSkin>('dracula');
  const [liquidEnabled, setLiquidEnabled] = useState(true);
  const [gpuBackend, setGpuBackend] = useState<GpuBackend>('dx12');

  const [archives, setArchives] = useState<ArchiveDocument[]>(INITIAL_ARCHIVES);
  const [activeArchiveId, setActiveArchiveId] = useState<string>(INITIAL_ARCHIVES[0].id);
  const [explorerItems, setExplorerItems] = useState<ExplorerFileItem[]>(INITIAL_EXPLORER_ITEMS);

  const [extractDialogArchive, setExtractDialogArchive] = useState<ArchiveDocument | null>(null);
  const [createDialogOpen, setCreateDialogOpen] = useState(false);
  const [createDefaultBaseName, setCreateDefaultBaseName] = useState('Pack_BloodyRAR');
  const [commentDialogOpen, setCommentDialogOpen] = useState(false);
  const [benchmarkOpen, setBenchmarkOpen] = useState(false);
  const [integrityResult, setIntegrityResult] = useState<IntegrityTestResult | null>(null);
  const [extractionJob, setExtractionJob] = useState<ExtractionJob | null>(null);
  const [lastShellNotice, setLastShellNotice] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauriDesktop()) return;
    let cancelled = false;

    void (async () => {
      const info = await getDesktopInfo();
      if (!cancelled && info) {
        setDesktopInfo(info);
        if (info.os === 'macos') {
          setGpuBackend('metal');
        } else if (info.os === 'linux') {
          setGpuBackend('vulkan');
        } else {
          setGpuBackend('dx12');
        }
      }

      const launchFiles = await getLaunchFiles();
      if (cancelled || launchFiles.length === 0) return;

      for (const filePath of launchFiles) {
        try {
          const payload = await readLocalArchive(filePath);
          if (!payload || cancelled) continue;
          const bytes = decodeBase64ToBytes(payload.base64);
          const parsed = parseRealZipBytes(payload.name, bytes);
          parsed.locationPath = payload.path;
          setArchives((prev) => [parsed, ...prev]);
          setActiveArchiveId(parsed.id);
          setActiveTab('manager');
        } catch {
          if (!cancelled) {
            setLastShellNotice(`Impossible d'ouvrir l'archive locale : ${filePath}`);
          }
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    const root = document.documentElement;
    if (darkMode) {
      root.classList.add('dark');
    } else {
      root.classList.remove('dark');
    }
    root.setAttribute('data-skin', skin);
  }, [darkMode, skin]);

  useEffect(() => {
    const titles: Record<ActiveTab, string> = {
      hero: 'BloodyRAR — Archiveur natif WinRAR en Blood 0.0.19 et GPU',
      manager: 'Gestionnaire d’archives — BloodyRAR',
      win11: 'Menu contextuel Windows 11, macOS & Linux — BloodyRAR',
      blood: 'Code source Blood 0.0.19 — BloodyRAR',
    };
    document.title = titles[activeTab];
  }, [activeTab]);

  const handleSelectSkin = (nextSkin: AppSkin) => {
    setSkin(nextSkin);
    if (nextSkin === 'parchment') {
      setDarkMode(false);
    } else {
      setDarkMode(true);
    }
  };

  const activeArchive = useMemo(
    () => archives.find((a) => a.id === activeArchiveId) ?? archives[0],
    [archives, activeArchiveId]
  );

  const launchExtraction = (
    doc: ArchiveDocument,
    destination: string,
    modeLabel: string,
    createExplorerFolderName?: string,
    openExplorerAfter = false
  ) => {
    const totalBytes = Math.max(
      128_000,
      doc.entries.reduce((acc, e) => acc + e.size, 0)
    );
    const files = doc.entries.filter((e) => !e.isDir).map((e) => e.path);

    setExtractionJob({
      id: `job-${Date.now()}`,
      archiveName: doc.name,
      destination,
      modeLabel,
      files: files.length > 0 ? files : [doc.name],
      totalBytes,
      gpuBackend: GPU_LABELS[gpuBackend],
      onFinished: () => {
        if (createExplorerFolderName) {
          setExplorerItems((prev) => {
            if (prev.some((i) => i.name === createExplorerFolderName && i.isDir)) {
              return prev;
            }
            const nowStr =
              new Date().toLocaleDateString('fr-FR') +
              ' ' +
              new Date().toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
            return [
              {
                id: `extracted-${Date.now()}`,
                name: createExplorerFolderName,
                modified: nowStr,
                typeLabel: 'Dossier de fichiers',
                sizeLabel: '',
                isDir: true,
                iconKind: 'folder',
              },
              ...prev,
            ];
          });
          setLastShellNotice(
            `Extraction terminée : le dossier "${createExplorerFolderName}\\" a été créé dans D:\\Projets Studio.`
          );
        }
        if (openExplorerAfter) {
          setActiveTab('win11');
        }
      },
    });
  };

  const handleUploadZipFile = async (file: File) => {
    try {
      const buffer = await file.arrayBuffer();
      const parsed = parseRealZipBytes(file.name, new Uint8Array(buffer));
      setArchives((prev) => [parsed, ...prev]);
      setActiveArchiveId(parsed.id);
    } catch {
      setIntegrityResult({
        archiveName: file.name,
        totalFiles: 0,
        passedFiles: 0,
        warnings: ['Impossible de lire ce fichier ZIP : en-tête corrompu ou chiffré non pris en charge dans le navigateur.'],
        elapsedMs: 4,
        crcVerified: false,
      });
    }
  };

  const handleConfirmExtractDialog = (opts: ExtractOptions) => {
    if (!extractDialogArchive) return;
    const doc = extractDialogArchive;
    const folderName = opts.createSubfolder ? stripArchiveExtension(doc.name) : undefined;
    setExtractDialogArchive(null);
    launchExtraction(doc, opts.destination, 'Extraction BloodyRAR', folderName, opts.openExplorerAfter);
  };

  const handleCreateArchive = (opts: CreateArchiveOptions) => {
    const nowStr =
      new Date().toLocaleDateString('fr-FR') +
      ' ' +
      new Date().toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });

    const manifestText = [
      `Archive: ${opts.archiveName}`,
      `Format: ${opts.format.toUpperCase()}`,
      `Niveau: ${opts.level}`,
      `Solide: ${opts.solid ? 'Oui' : 'Non'}`,
      `SFX: ${opts.sfx ? 'Oui' : 'Non'}`,
      `Chiffrement: ${opts.password ? 'AES-256' : 'Aucun'}`,
      `Volumes: ${opts.splitVolumeMb ? `${opts.splitVolumeMb} Mo` : 'Unique'}`,
      `Récupération: ${opts.recoveryPercent}%`,
    ].join('\n');

    const manifestBytes = new TextEncoder().encode(manifestText);
    const levelMap: Record<CreateArchiveOptions['level'], 0 | 1 | 3 | 6 | 7 | 9> = {
      store: 0,
      fastest: 1,
      fast: 3,
      normal: 6,
      good: 7,
      best: 9,
    };
    const manifestZip = buildRealZipBytes({ 'manifest_bloodyrar.txt': manifestBytes }, levelMap[opts.level]);
    const manifestPacked = Math.min(manifestBytes.byteLength, Math.max(48, manifestZip.byteLength - 110));

    const methodLabel =
      opts.format === '7z'
        ? 'LZMA2'
        : opts.format === 'tar.zst'
          ? 'Zstd (Blood)'
          : opts.format === 'tar.gz'
            ? 'Gzip (Blood)'
            : opts.format === 'tar'
              ? 'Tar'
              : 'Deflate (Blood)';

    const newArchive: ArchiveDocument = {
      id: `created-${Date.now()}`,
      name: opts.archiveName,
      format: opts.format,
      locationPath: `D:\\Projets\\Studio\\${opts.archiveName}`,
      comment: opts.comment || 'Archive créée avec BloodyRAR.',
      locked: opts.lockArchive,
      solid: opts.solid,
      recoveryPercent: opts.recoveryPercent,
      encrypted: Boolean(opts.password),
      sfx: opts.sfx,
      splitVolumeMb: opts.splitVolumeMb,
      entries: [
        {
          id: `new-entry-1-${Date.now()}`,
          path: 'manifest_bloodyrar.txt',
          name: 'manifest_bloodyrar.txt',
          isDir: false,
          size: manifestBytes.byteLength,
          packedSize: manifestPacked,
          modified: nowStr,
          method: methodLabel,
          crc32: computeCrc32Hex(manifestText),
          encrypted: Boolean(opts.password),
          contentText: manifestText,
          kind: 'text',
        },
        {
          id: `new-entry-2-${Date.now()}`,
          path: 'assets/capture_scene_2x.png',
          name: 'capture_scene_2x.png',
          isDir: false,
          size: 1_840_220,
          packedSize: 1_190_400,
          modified: nowStr,
          method: methodLabel,
          crc32: 'C48E92A1',
          encrypted: Boolean(opts.password),
          kind: 'image',
        },
      ],
    };

    setArchives((prev) => [newArchive, ...prev]);
    setActiveArchiveId(newArchive.id);
    setExplorerItems((prev) => [
      {
        id: `exp-new-${Date.now()}`,
        name: newArchive.name,
        modified: nowStr,
        typeLabel: `Archive BloodyRAR ${newArchive.format.toUpperCase()}`,
        sizeLabel: formatBytesFr(newArchive.entries.reduce((s, e) => s + e.packedSize, 0)),
        isDir: false,
        iconKind: 'archive',
        linkedArchiveId: newArchive.id,
      },
      ...prev,
    ]);
    setCreateDialogOpen(false);
    setLastShellNotice(`Archive "${newArchive.name}" créée avec succès.`);

    if (opts.testAfterCreate) {
      setIntegrityResult(verifyArchiveIntegrity(newArchive));
    }
  };

  const handleDownloadActiveZip = () => {
    if (!activeArchive) return;
    const files: Record<string, string | Uint8Array> = {};
    for (const entry of activeArchive.entries) {
      if (entry.isDir) continue;
      if (entry.contentBytes) {
        files[entry.path] = entry.contentBytes;
      } else if (entry.contentText) {
        files[entry.path] = entry.contentText;
      } else {
        files[entry.path] = `BloodyRAR Archive Entry\nPath: ${entry.path}\nCRC32: ${entry.crc32}\nOriginal Size: ${entry.size} bytes\n`;
      }
    }
    const zipBytes = buildRealZipBytes(files, 6);
    const outName = activeArchive.name.toLowerCase().endsWith('.zip')
      ? activeArchive.name
      : `${stripArchiveExtension(activeArchive.name)}.zip`;
    triggerBrowserDownload(zipBytes, outName);
  };

  const handleDownloadBloodWorkspaceZip = () => {
    const fileMap: Record<string, string> = {};
    for (const f of BLOOD_WORKSPACE_FILES) {
      fileMap[`BloodyRAR/${f.path}`] = f.content;
    }
    const zipBytes = buildRealZipBytes(fileMap, 6);
    triggerBrowserDownload(zipBytes, 'BloodyRAR-blood-0.0.19.zip');
  };

  const handleWin11ShellAction = (
    item: ExplorerFileItem,
    action: ContextMenuItem['action'],
    os: TargetOs = 'windows'
  ) => {
    const linkedDoc =
      archives.find((a) => a.id === item.linkedArchiveId) ??
      archives.find((a) => a.name === item.name) ??
      archives[0];

    const sep = os === 'windows' ? '\\' : '/';
    const baseDir =
      os === 'windows'
        ? 'D:\\Projets Studio\\'
        : os === 'macos'
          ? '/Users/studio/Projets Studio/'
          : '/home/studio/Projets Studio/';

    switch (action) {
      case 'open':
        if (linkedDoc) {
          setActiveArchiveId(linkedDoc.id);
          setActiveTab('manager');
        }
        break;
      case 'extract_dialog':
        if (linkedDoc) {
          setExtractDialogArchive(linkedDoc);
        }
        break;
      case 'extract_to_folder': {
        const folderName = stripArchiveExtension(item.name);
        if (linkedDoc) {
          launchExtraction(
            linkedDoc,
            `${baseDir}${folderName}${sep}`,
            `Extraire vers "${folderName}${sep}"`,
            folderName
          );
        }
        break;
      }
      case 'extract_here':
        if (linkedDoc) {
          launchExtraction(linkedDoc, baseDir, 'Extraire ici (BloodyRAR)');
          setLastShellNotice(`Extraction directe de "${item.name}" dans ${baseDir}.`);
        }
        break;
      case 'test_archive':
        if (linkedDoc) {
          setIntegrityResult(verifyArchiveIntegrity(linkedDoc));
        }
        break;
      case 'add_dialog': {
        const base = item.isDir ? item.name : item.name.replace(/\.[^.]+$/, '');
        setCreateDefaultBaseName(base);
        setCreateDialogOpen(true);
        break;
      }
      case 'add_quick_zip':
      case 'add_quick_7z': {
        const fmt = action === 'add_quick_7z' ? '7z' : 'zip';
        const base = item.isDir ? item.name : item.name.replace(/\.[^.]+$/, '');
        const osLabel = os === 'windows' ? 'Windows 11' : os === 'macos' ? 'macOS Finder' : 'Linux Dolphin';
        handleCreateArchive({
          archiveName: `${base}.${fmt}`,
          format: fmt,
          level: 'normal',
          password: '',
          encryptFilenames: false,
          solid: fmt === '7z',
          sfx: false,
          recoveryPercent: 3,
          splitVolumeMb: null,
          lockArchive: false,
          comment: `Compressé depuis le menu contextuel ${osLabel} BloodyRAR (${item.name}).`,
          testAfterCreate: false,
        });
        break;
      }
    }
  };

  return (
    <div className="min-h-screen flex flex-col bg-[var(--m3-surface)] text-[var(--m3-on-surface)]">
      <a href="#main-content" className="skip-link">
        Aller au contenu principal
      </a>

      {/* Clean 3-Zone Top Bar */}
      <header className="sticky top-0 z-40 flex h-14 items-center justify-between gap-1.5 sm:gap-6 lg:gap-8 border-b border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)]/95 backdrop-blur-md px-2.5 sm:px-6">
        {/* Zone 1: Brand Wordmark */}
        <button
          type="button"
          onClick={() => setActiveTab('hero')}
          className="inline-flex items-center gap-2 font-display text-sm sm:text-base font-semibold tracking-tight text-[var(--m3-on-surface)] whitespace-nowrap shrink-0"
        >
          <BloodyRarIcon size={24} />
          <span>BloodyRAR</span>
        </button>

        {/* Zone 2: Single-Line Navigation Links */}
        <nav aria-label="Navigation principale" className="flex h-full items-center gap-0.5 sm:gap-6">
          {(
            [
              ['hero', 'Accueil', 'Accueil'],
              ['manager', 'Archives', 'Archives'],
              ['win11', 'Menu Windows 11', 'Win11'],
              ['blood', 'Code Blood', 'Blood'],
            ] as const
          ).map(([id, fullLabel, shortLabel]) => {
            const active = activeTab === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => setActiveTab(id)}
                aria-current={active ? 'page' : undefined}
                className={`relative inline-flex h-full items-center px-1.5 sm:px-1 text-xs sm:text-sm font-medium whitespace-nowrap shrink-0 m3-transition ${
                  active
                    ? 'text-[var(--m3-on-surface)]'
                    : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                }`}
              >
                <span className="hidden sm:inline">{fullLabel}</span>
                <span className="sm:hidden">{shortLabel}</span>
                {active && (
                  <span
                    aria-hidden="true"
                    className="absolute inset-x-0 bottom-0 h-0.5 bg-[var(--m3-primary)]"
                  />
                )}
              </button>
            );
          })}
        </nav>

        {/* Zone 3: Single Primary Action / Native Desktop Engine Pill */}
        <div className="flex items-center gap-2 shrink-0">
          {desktopInfo ? (
            <span
              title={desktopInfo.bloodCliVersion ?? `BloodyRAR Desktop v${desktopInfo.version}`}
              className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container)] px-3 py-1.5 text-xs font-medium text-[var(--m3-on-surface)] whitespace-nowrap"
            >
              <span
                aria-hidden="true"
                className={`h-2 w-2 rounded-full ${
                  desktopInfo.hasBloodCli ? 'bg-emerald-500' : 'bg-amber-400'
                }`}
              />
              <span className="hidden sm:inline">
                {desktopInfo.hasBloodCli ? 'Blood 0.0.19 natif' : `Desktop ${desktopInfo.os}`}
              </span>
              <span className="sm:hidden">Natif</span>
            </span>
          ) : (
            <a
              href="https://github.com/t12lve/BloodyRAR/releases/latest"
              target="_blank"
              rel="noreferrer"
              aria-label="Télécharger les installeurs BloodyRAR (.exe, .msi, .deb, .rpm, .AppImage, .dmg)"
              className="inline-flex h-8 w-8 sm:h-auto sm:w-auto items-center justify-center sm:gap-1.5 rounded-lg bg-[var(--m3-primary)] sm:px-3.5 sm:py-2 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition whitespace-nowrap shrink-0"
            >
              <Download className="h-3.5 w-3.5" aria-hidden="true" />
              <span className="hidden sm:inline">Télécharger (.exe / OS)</span>
            </a>
          )}
        </div>
      </header>

      {/* Main Content View */}
      <main id="main-content" tabIndex={-1} className="flex flex-1 min-h-0 flex-col focus:outline-none">
        {activeTab === 'hero' && (
          <GitHubHeroPageView
            skin={skin}
            onSelectSkin={handleSelectSkin}
            liquidEnabled={liquidEnabled}
            onToggleLiquid={() => setLiquidEnabled((v) => !v)}
            onOpenManager={() => setActiveTab('manager')}
            onOpenWin11Menu={() => setActiveTab('win11')}
            onOpenBloodStudio={(initialPath) => {
              if (initialPath) setStudioInitialPath(initialPath);
              setActiveTab('blood');
            }}
            onDownloadWorkspaceZip={handleDownloadBloodWorkspaceZip}
          />
        )}

        {activeTab === 'manager' && (
          <ArchiveManagerView
            archives={archives}
            activeArchiveId={activeArchive.id}
            onSelectArchive={setActiveArchiveId}
            onUploadZipFile={handleUploadZipFile}
            onOpenCreateDialog={() => {
              setCreateDefaultBaseName('Pack_BloodyRAR');
              setCreateDialogOpen(true);
            }}
            onOpenExtractDialog={() => setExtractDialogArchive(activeArchive)}
            onQuickExtractHere={() =>
              launchExtraction(
                activeArchive,
                'D:\\Projets\\Studio\\',
                'Extraire ici (BloodyRAR)'
              )
            }
            onTestArchive={() => setIntegrityResult(verifyArchiveIntegrity(activeArchive))}
            onOpenCommentDialog={() => setCommentDialogOpen(true)}
            onToggleLock={() =>
              setArchives((prev) =>
                prev.map((a) => (a.id === activeArchive.id ? { ...a, locked: !a.locked } : a))
              )
            }
            onDeleteEntries={(entryIds) =>
              setArchives((prev) =>
                prev.map((a) =>
                  a.id === activeArchive.id
                    ? { ...a, entries: a.entries.filter((e) => !entryIds.includes(e.id)) }
                    : a
                )
              )
            }
            onDownloadActiveZip={handleDownloadActiveZip}
            onOpenBenchmark={() => setBenchmarkOpen(true)}
            darkMode={darkMode}
            onToggleDarkMode={() => setDarkMode((d) => !d)}
            skin={skin}
            onChangeSkin={handleSelectSkin}
            liquidEnabled={liquidEnabled}
            onToggleLiquid={() => setLiquidEnabled((v) => !v)}
            gpuBackend={gpuBackend}
            onChangeGpuBackend={setGpuBackend}
          />
        )}

        {activeTab === 'win11' && (
          <Win11ContextMenuView
            items={explorerItems}
            onTriggerShellAction={handleWin11ShellAction}
            lastShellNotice={lastShellNotice}
          />
        )}

        {activeTab === 'blood' && (
          <BloodSourceStudioView
            gpuBackend={gpuBackend}
            onChangeGpuBackend={setGpuBackend}
            onDownloadBloodWorkspaceZip={handleDownloadBloodWorkspaceZip}
            initialPath={studioInitialPath}
          />
        )}
      </main>

      {/* Dialogs & Standalone Extraction Box */}
      <ExtractDialog
        archive={extractDialogArchive}
        onClose={() => setExtractDialogArchive(null)}
        onConfirm={handleConfirmExtractDialog}
      />

      <CreateArchiveDialog
        open={createDialogOpen}
        defaultBaseName={createDefaultBaseName}
        onClose={() => setCreateDialogOpen(false)}
        onCreate={handleCreateArchive}
      />

      <IntegrityDialog
        result={integrityResult}
        onClose={() => setIntegrityResult(null)}
      />

      <CommentDialog
        archive={commentDialogOpen ? activeArchive : null}
        onClose={() => setCommentDialogOpen(false)}
        onSave={(comment, locked) => {
          setArchives((prev) =>
            prev.map((a) => (a.id === activeArchive.id ? { ...a, comment, locked } : a))
          );
          setCommentDialogOpen(false);
        }}
      />

      <BenchmarkDialog
        open={benchmarkOpen}
        gpuBackend={GPU_LABELS[gpuBackend]}
        onClose={() => setBenchmarkOpen(false)}
      />

      <ExtractionBoxModal
        job={extractionJob}
        liquidEnabled={liquidEnabled}
        onClose={() => setExtractionJob(null)}
        onOpenDestination={() => setActiveTab('win11')}
      />
    </div>
  );
}
