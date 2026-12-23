import { useEffect, useMemo, useRef, useState } from 'react';
import {
  Folder,
  FileCode2,
  FileImage,
  FileText,
  FileArchive,
  File,
  Plus,
  FolderOutput,
  ShieldCheck,
  Trash2,
  MessageSquare,
  Lock,
  Unlock,
  Search,
  ChevronRight,
  ArrowUp,
  Upload,
  Download,
  Gauge,
  Sun,
  Moon,
  Droplets,
} from 'lucide-react';
import {
  AppSkin,
  ArchiveDocument,
  ArchiveEntry,
  GpuBackend,
  computeCompressionRatio,
  formatBytesFr,
  formatHexDump,
  getEntriesAtFolder,
} from '../utils/archiveEngine';
import { BloodLiquidCanvas } from './BloodLiquidCanvas';

interface ArchiveManagerViewProps {
  archives: ArchiveDocument[];
  activeArchiveId: string;
  onSelectArchive: (id: string) => void;
  onUploadZipFile: (file: File) => void;
  onOpenCreateDialog: () => void;
  onOpenExtractDialog: () => void;
  onQuickExtractHere: () => void;
  onTestArchive: () => void;
  onOpenCommentDialog: () => void;
  onToggleLock: () => void;
  onDeleteEntries: (entryIds: string[]) => void;
  onDownloadActiveZip: () => void;
  onOpenBenchmark: () => void;
  darkMode: boolean;
  onToggleDarkMode: () => void;
  skin: AppSkin;
  onChangeSkin: (skin: AppSkin) => void;
  liquidEnabled: boolean;
  onToggleLiquid: () => void;
  gpuBackend: GpuBackend;
  onChangeGpuBackend: (backend: GpuBackend) => void;
}

function EntryIcon({ kind }: { kind: ArchiveEntry['kind'] }) {
  switch (kind) {
    case 'folder':
      return <Folder className="h-4 w-4 text-amber-500 shrink-0" aria-hidden="true" />;
    case 'image':
    case 'psd':
      return <FileImage className="h-4 w-4 text-sky-400 shrink-0" aria-hidden="true" />;
    case 'code':
      return <FileCode2 className="h-4 w-4 text-rose-400 shrink-0" aria-hidden="true" />;
    case 'text':
      return <FileText className="h-4 w-4 text-stone-400 shrink-0" aria-hidden="true" />;
    default:
      return <File className="h-4 w-4 text-[var(--m3-on-surface-variant)] shrink-0" aria-hidden="true" />;
  }
}

export function ArchiveManagerView({
  archives,
  activeArchiveId,
  onSelectArchive,
  onUploadZipFile,
  onOpenCreateDialog,
  onOpenExtractDialog,
  onQuickExtractHere,
  onTestArchive,
  onOpenCommentDialog,
  onToggleLock,
  onDeleteEntries,
  onDownloadActiveZip,
  onOpenBenchmark,
  darkMode,
  onToggleDarkMode,
  skin,
  onChangeSkin,
  liquidEnabled,
  onToggleLiquid,
  gpuBackend,
  onChangeGpuBackend,
}: ArchiveManagerViewProps) {
  const [currentFolder, setCurrentFolder] = useState('');
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [previewEntryId, setPreviewEntryId] = useState<string | null>(null);
  const [previewMode, setPreviewMode] = useState<'content' | 'hex'>('content');
  const [formatFilter, setFormatFilter] = useState<'all' | 'zip' | '7z' | 'rar' | 'tar'>('all');
  const fileInputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    setCurrentFolder('');
    setSelectedIds([]);
    setPreviewEntryId(null);
    setSearchQuery('');
  }, [activeArchiveId]);

  const activeArchive = useMemo(
    () => archives.find((a) => a.id === activeArchiveId) ?? archives[0],
    [archives, activeArchiveId]
  );

  const filteredArchives = useMemo(() => {
    if (formatFilter === 'all') return archives;
    if (formatFilter === 'tar') {
      return archives.filter((a) => a.format === 'tar' || a.format === 'tar.gz' || a.format === 'tar.zst');
    }
    return archives.filter((a) => a.format === formatFilter);
  }, [archives, formatFilter]);

  const visibleEntries = useMemo(() => {
    if (!activeArchive) return [];
    return searchQuery.trim()
      ? activeArchive.entries.filter((e) =>
          e.path.toLowerCase().includes(searchQuery.trim().toLowerCase())
        )
      : getEntriesAtFolder(activeArchive.entries, currentFolder);
  }, [activeArchive, currentFolder, searchQuery]);

  const totalUnpacked = useMemo(
    () => activeArchive?.entries.reduce((acc, e) => acc + (e.isDir ? 0 : e.size), 0) ?? 0,
    [activeArchive]
  );
  const totalPacked = useMemo(
    () => activeArchive?.entries.reduce((acc, e) => acc + (e.isDir ? 0 : e.packedSize), 0) ?? 0,
    [activeArchive]
  );
  const totalFileCount = useMemo(
    () => activeArchive?.entries.filter((e) => !e.isDir).length ?? 0,
    [activeArchive]
  );

  const previewEntry = useMemo(() => {
    if (!activeArchive) return null;
    if (previewEntryId) {
      const found = activeArchive.entries.find((e) => e.id === previewEntryId);
      if (found && !found.isDir) return found;
    }
    return (
      activeArchive.entries.find((e) => !e.isDir && e.contentText) ??
      activeArchive.entries.find((e) => !e.isDir) ??
      null
    );
  }, [activeArchive, previewEntryId]);

  const handleSelectArchiveSafe = (id: string) => {
    onSelectArchive(id);
    setCurrentFolder('');
    setSelectedIds([]);
    setPreviewEntryId(null);
    setSearchQuery('');
  };

  const toggleSelectRow = (id: string) => {
    setSelectedIds((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));
  };

  const handleRowActivate = (entry: ArchiveEntry) => {
    if (entry.isDir) {
      setCurrentFolder(entry.path);
      setSelectedIds([]);
    } else {
      setPreviewEntryId(entry.id);
    }
  };

  const folderSegments = currentFolder ? currentFolder.split('/').filter(Boolean) : [];

  const handleGoUp = () => {
    if (!currentFolder) return;
    const parts = currentFolder.split('/').filter(Boolean);
    parts.pop();
    setCurrentFolder(parts.join('/'));
    setSelectedIds([]);
  };

  const savedRatio = computeCompressionRatio(totalUnpacked, totalPacked);

  return (
    <div className="flex flex-1 min-h-0 flex-col lg:flex-row">
      {/* Sidebar (256px) */}
      <aside className="w-full lg:w-64 shrink-0 border-b lg:border-b-0 lg:border-r border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] flex flex-col">
        <div className="p-4 flex flex-col gap-5 flex-1">
          <div>
            <input
              ref={fileInputRef}
              type="file"
              accept=".zip"
              className="hidden"
              onChange={(e) => {
                const file = e.target.files?.[0];
                if (file) onUploadZipFile(file);
                e.target.value = '';
              }}
            />
            <button
              type="button"
              onClick={() => fileInputRef.current?.click()}
              className="w-full inline-flex h-10 items-center justify-center gap-2 rounded-lg bg-[var(--m3-primary-container)] px-4 text-xs font-semibold text-[var(--m3-on-primary-container)] hover:opacity-90 m3-transition whitespace-nowrap"
            >
              <Upload className="h-3.5 w-3.5" aria-hidden="true" />
              Ouvrir un .zip local
            </button>
          </div>

          {/* Archive List + Format Filter */}
          <div>
            <div className="mb-2 text-xs font-medium text-[var(--m3-on-surface-variant)]">
              Archives
            </div>
            <div
              role="tablist"
              aria-label="Filtrer par format"
              className="grid grid-cols-5 gap-1 rounded-lg bg-[var(--m3-surface-container)] p-1"
            >
              {(['all', 'zip', '7z', 'rar', 'tar'] as const).map((fmt) => (
                <button
                  key={fmt}
                  type="button"
                  role="tab"
                  aria-selected={formatFilter === fmt}
                  onClick={() => setFormatFilter(fmt)}
                  className={`rounded-md py-1 text-[11px] font-medium m3-transition ${
                    formatFilter === fmt
                      ? 'bg-[var(--m3-surface-container-highest)] text-[var(--m3-on-surface)]'
                      : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                  }`}
                >
                  {fmt === 'all' ? 'Tous' : fmt.toUpperCase()}
                </button>
              ))}
            </div>

            <ul className="mt-3 space-y-1">
              {filteredArchives.map((doc) => {
                const isSelected = doc.id === activeArchive?.id;
                const docSize = doc.entries.reduce((s, e) => s + e.packedSize, 0);
                return (
                  <li key={doc.id}>
                    <button
                      type="button"
                      onClick={() => handleSelectArchiveSafe(doc.id)}
                      className={`w-full flex items-center gap-2.5 rounded-lg px-2.5 py-2 text-left m3-transition ${
                        isSelected
                          ? 'bg-[var(--m3-secondary-container)] text-[var(--m3-on-secondary-container)]'
                          : 'text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)]/60'
                      }`}
                    >
                      <FileArchive
                        className="h-4 w-4 shrink-0 text-[var(--m3-accent-text)]"
                        aria-hidden="true"
                      />
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-xs font-medium">{doc.name}</div>
                        <div className="text-[11px] text-[var(--m3-on-surface-variant)] tabular-nums">
                          {formatBytesFr(docSize)}
                          {doc.locked ? ' (verrouillée)' : ''}
                        </div>
                      </div>
                    </button>
                  </li>
                );
              })}
            </ul>
          </div>

          {/* Dracula Skin, Liquid Simulation & GPU Preferences */}
          <div className="mt-auto border-t border-[var(--m3-outline-variant)]/60 pt-4 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs text-[var(--m3-on-surface-variant)]">Mode</span>
              <div className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={onToggleLiquid}
                  aria-pressed={liquidEnabled}
                  aria-label="Activer ou figer la simulation liquide"
                  className="inline-flex h-7 items-center gap-1 rounded-lg bg-[var(--m3-surface-container-high)] px-2 text-xs font-medium text-[var(--m3-on-surface)] hover:opacity-90 m3-transition whitespace-nowrap"
                >
                  <Droplets className="h-3 w-3 text-[var(--m3-accent-text)]" aria-hidden="true" />
                  {liquidEnabled ? 'Fluide' : 'Calme'}
                </button>
                <button
                  type="button"
                  onClick={onToggleDarkMode}
                  aria-label={darkMode ? 'Passer en thème clair' : 'Passer en thème sombre'}
                  className="inline-flex h-7 items-center gap-1 rounded-lg bg-[var(--m3-surface-container-high)] px-2 text-xs font-medium text-[var(--m3-on-surface)] hover:opacity-90 m3-transition whitespace-nowrap"
                >
                  {darkMode ? (
                    <Sun className="h-3 w-3" aria-hidden="true" />
                  ) : (
                    <Moon className="h-3 w-3" aria-hidden="true" />
                  )}
                  {darkMode ? 'Clair' : 'Sombre'}
                </button>
              </div>
            </div>

            <div>
              <div className="mb-1.5 text-xs text-[var(--m3-on-surface-variant)]">Skin BloodyRAR</div>
              <div className="grid grid-cols-3 gap-1 rounded-lg bg-[var(--m3-surface-container)] p-1">
                {(
                  [
                    ['dracula', 'Dracula'],
                    ['obsidian', 'Obsidienne'],
                    ['parchment', 'Parchemin'],
                  ] as const
                ).map(([s, label]) => (
                  <button
                    key={s}
                    type="button"
                    onClick={() => onChangeSkin(s)}
                    className={`rounded-md py-1 text-[11px] font-medium m3-transition ${
                      skin === s
                        ? 'bg-[var(--m3-primary-container)] text-[var(--m3-on-primary-container)]'
                        : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <div className="mb-1.5 text-xs text-[var(--m3-on-surface-variant)]">Backend GPU</div>
              <div className="grid grid-cols-3 gap-1 rounded-lg bg-[var(--m3-surface-container)] p-1">
                {(
                  [
                    ['dx12', 'DX12'],
                    ['vulkan', 'Vulkan'],
                    ['metal', 'Metal'],
                  ] as const
                ).map(([backend, label]) => (
                  <button
                    key={backend}
                    type="button"
                    onClick={() => onChangeGpuBackend(backend)}
                    className={`rounded-md py-1 font-mono text-[11px] font-medium m3-transition ${
                      gpuBackend === backend
                        ? 'bg-[var(--m3-surface-container-highest)] text-[var(--m3-on-surface)]'
                        : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
          </div>
        </div>

        {/* Subtle interactive crimson lacquer meniscus at bottom of sidebar */}
        <div className="border-t border-[var(--m3-outline-variant)]/40">
          <BloodLiquidCanvas skin={skin} enabled={liquidEnabled} height={42} />
        </div>
      </aside>

      {/* Main Archive Workbench */}
      <div className="flex flex-1 min-w-0 flex-col bg-[var(--m3-surface)]">
        {/* Command Toolbar (Uniform h-8 rounded-lg controls) */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)]/60 px-4 sm:px-5 py-2.5">
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={onOpenExtractDialog}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[var(--m3-primary)] px-3.5 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition whitespace-nowrap"
            >
              <FolderOutput className="h-3.5 w-3.5" aria-hidden="true" />
              Extraire vers...
            </button>
            <button
              type="button"
              onClick={onOpenCreateDialog}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[var(--m3-secondary-container)] px-3 text-xs font-medium text-[var(--m3-on-secondary-container)] hover:opacity-90 m3-transition whitespace-nowrap"
            >
              <Plus className="h-3.5 w-3.5" aria-hidden="true" />
              Ajouter
            </button>
            <button
              type="button"
              onClick={onQuickExtractHere}
              className="inline-flex h-8 items-center rounded-lg border border-[var(--m3-outline-variant)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
            >
              Extraire ici
            </button>
            <button
              type="button"
              onClick={onTestArchive}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--m3-outline-variant)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
            >
              <ShieldCheck className="h-3.5 w-3.5" aria-hidden="true" />
              Tester
            </button>
            <button
              type="button"
              onClick={onOpenCommentDialog}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--m3-outline-variant)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
            >
              <MessageSquare className="h-3.5 w-3.5" aria-hidden="true" />
              Commentaire
            </button>
            <button
              type="button"
              onClick={onToggleLock}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--m3-outline-variant)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
            >
              {activeArchive?.locked ? (
                <Unlock className="h-3.5 w-3.5" aria-hidden="true" />
              ) : (
                <Lock className="h-3.5 w-3.5" aria-hidden="true" />
              )}
              {activeArchive?.locked ? 'Déverrouiller' : 'Verrouiller'}
            </button>
            <button
              type="button"
              onClick={onOpenBenchmark}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--m3-outline-variant)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
            >
              <Gauge className="h-3.5 w-3.5" aria-hidden="true" />
              Benchmark
            </button>
            {selectedIds.length > 0 && !activeArchive?.locked && (
              <button
                type="button"
                onClick={() => {
                  onDeleteEntries(selectedIds);
                  setSelectedIds([]);
                }}
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-rose-500/40 px-3 text-xs font-medium text-rose-500 hover:bg-rose-500/10 m3-transition whitespace-nowrap"
              >
                <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                Supprimer ({selectedIds.length})
              </button>
            )}
          </div>

          <button
            type="button"
            onClick={onDownloadActiveZip}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[var(--m3-surface-container-high)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:opacity-90 m3-transition whitespace-nowrap"
          >
            <Download className="h-3.5 w-3.5" aria-hidden="true" />
            Exporter .zip
          </button>
        </div>

        {/* Breadcrumb + Search Row */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--m3-outline-variant)]/50 px-4 sm:px-5 py-2">
          <div className="flex items-center gap-1.5 text-xs min-w-0">
            <button
              type="button"
              onClick={handleGoUp}
              disabled={!currentFolder}
              aria-label="Remonter d'un dossier"
              className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)] disabled:opacity-35 m3-transition"
            >
              <ArrowUp className="h-3.5 w-3.5" aria-hidden="true" />
            </button>
            <button
              type="button"
              onClick={() => setCurrentFolder('')}
              className="font-medium text-[var(--m3-on-surface)] hover:text-[var(--m3-accent-text)] truncate"
            >
              {activeArchive?.name}
            </button>
            {folderSegments.map((seg, i) => {
              const target = folderSegments.slice(0, i + 1).join('/');
              return (
                <span key={target} className="inline-flex items-center gap-1.5">
                  <ChevronRight className="h-3.5 w-3.5 text-[var(--m3-on-surface-variant)]" aria-hidden="true" />
                  <button
                    type="button"
                    onClick={() => setCurrentFolder(target)}
                    className="font-medium text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]"
                  >
                    {seg}
                  </button>
                </span>
              );
            })}
          </div>

          <div className="relative w-full sm:w-64">
            <Search
              className="pointer-events-none absolute left-3 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--m3-on-surface-variant)]"
              aria-hidden="true"
            />
            <input
              type="search"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Filtrer les fichiers"
              aria-label="Filtrer les fichiers dans l'archive"
              className="h-8 w-full rounded-lg border border-[var(--m3-outline-variant)]/80 bg-[var(--m3-surface-container)] pl-8 pr-3 text-xs text-[var(--m3-on-surface)] placeholder:text-[var(--m3-on-surface-variant)] focus:border-[var(--m3-accent-text)]"
            />
          </div>
        </div>

        {/* Clean Archive Metrics Row */}
        {activeArchive && (
          <div className="flex flex-wrap items-center justify-between gap-4 border-b border-[var(--m3-outline-variant)]/40 bg-[var(--m3-surface-container-low)]/40 px-4 sm:px-5 py-2 text-xs text-[var(--m3-on-surface-variant)] tabular-nums">
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
              <span>{totalFileCount} fichier{totalFileCount > 1 ? 's' : ''}</span>
              <span className="font-medium text-[var(--m3-on-surface)]">
                {formatBytesFr(totalPacked)} sur {formatBytesFr(totalUnpacked)} (-{savedRatio} %)
              </span>
              {activeArchive.encrypted && <span>AES-256</span>}
              {activeArchive.recoveryPercent > 0 && (
                <span>Récupération {activeArchive.recoveryPercent} %</span>
              )}
              {activeArchive.locked && <span>Verrouillée</span>}
            </div>
            <div className="font-mono text-[11px] truncate max-w-xs">
              {activeArchive.locationPath}
            </div>
          </div>
        )}

        {/* Split Content Area: File Table + Preview Inspector */}
        <div className="flex flex-1 min-h-0 flex-col xl:flex-row">
          {/* File Table */}
          <div className="flex-1 min-w-0 overflow-x-auto">
            <table className="w-full border-collapse text-left text-xs">
              <thead>
                <tr className="border-b border-[var(--m3-outline-variant)]/60 text-[var(--m3-on-surface-variant)]">
                  <th scope="col" className="w-10 py-2.5 pl-4 sm:pl-5 pr-2 font-medium">
                    <span className="sr-only">Sélection</span>
                  </th>
                  <th scope="col" className="py-2.5 px-3 font-medium">Nom</th>
                  <th scope="col" className="py-2.5 px-3 font-medium text-right">Taille</th>
                  <th scope="col" className="py-2.5 px-3 font-medium text-right">Compressé</th>
                  <th scope="col" className="py-2.5 px-3 font-medium text-right">Gain</th>
                  <th scope="col" className="py-2.5 px-3 font-medium hidden md:table-cell">Méthode</th>
                  <th scope="col" className="py-2.5 px-3 font-medium hidden sm:table-cell">CRC32</th>
                  <th scope="col" className="py-2.5 pl-3 pr-4 sm:pr-5 font-medium text-right hidden lg:table-cell">
                    Modifié
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--m3-outline-variant)]/30">
                {visibleEntries.length === 0 ? (
                  <tr>
                    <td colSpan={8} className="px-5 py-12 text-center">
                      <p className="text-sm text-[var(--m3-on-surface-variant)]">
                        {searchQuery.trim()
                          ? `Aucun fichier ne correspond à « ${searchQuery.trim()} ».`
                          : 'Cette archive ne contient aucun fichier dans ce dossier.'}
                      </p>
                      {searchQuery.trim() && (
                        <button
                          type="button"
                          onClick={() => setSearchQuery('')}
                          className="mt-3 inline-flex h-8 items-center rounded-lg border border-[var(--m3-outline-variant)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition"
                        >
                          Effacer le filtre
                        </button>
                      )}
                    </td>
                  </tr>
                ) : (
                  visibleEntries.map((entry) => {
                    const isChecked = selectedIds.includes(entry.id);
                    const isPreviewed = previewEntry?.id === entry.id;
                    const ratio = computeCompressionRatio(entry.size, entry.packedSize);
                    return (
                      <tr
                        key={entry.id}
                        className={`m3-transition ${
                          isPreviewed
                            ? 'bg-[var(--m3-primary-container)]/35'
                            : 'hover:bg-[var(--m3-surface-container-high)]/45'
                        }`}
                      >
                        <td className="py-2.5 pl-4 sm:pl-5 pr-2">
                          <input
                            type="checkbox"
                            checked={isChecked}
                            disabled={entry.isDir}
                            onChange={() => toggleSelectRow(entry.id)}
                            aria-label={`Sélectionner ${entry.name}`}
                            className="accent-[var(--m3-primary)]"
                          />
                        </td>
                        <td className="py-2.5 px-3">
                          <button
                            type="button"
                            onClick={() => handleRowActivate(entry)}
                            className="flex items-center gap-2.5 text-left font-medium text-[var(--m3-on-surface)] hover:text-[var(--m3-accent-text)] m3-transition max-w-[300px]"
                          >
                            <EntryIcon kind={entry.kind} />
                            <span className="truncate">{entry.name}</span>
                          </button>
                        </td>
                        <td className="py-2.5 px-3 text-right font-mono tabular-nums text-[var(--m3-on-surface)]">
                          {formatBytesFr(entry.size)}
                        </td>
                        <td className="py-2.5 px-3 text-right font-mono tabular-nums text-[var(--m3-on-surface-variant)]">
                          {formatBytesFr(entry.packedSize)}
                        </td>
                        <td className="py-2.5 px-3 text-right font-mono tabular-nums text-[var(--m3-on-surface-variant)]">
                          {entry.isDir ? '—' : `${ratio} %`}
                        </td>
                        <td className="py-2.5 px-3 text-[var(--m3-on-surface-variant)] hidden md:table-cell">
                          {entry.method}
                        </td>
                        <td className="py-2.5 px-3 font-mono tabular-nums text-[var(--m3-on-surface-variant)] hidden sm:table-cell">
                          {entry.crc32}
                        </td>
                        <td className="py-2.5 pl-3 pr-4 sm:pr-5 text-right font-mono tabular-nums text-[var(--m3-on-surface-variant)] hidden lg:table-cell">
                          {entry.modified}
                        </td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>

            {activeArchive?.comment && (
              <div className="mx-4 sm:mx-5 my-4 rounded-xl border border-[var(--m3-outline-variant)]/60 bg-[var(--m3-surface-container-low)] p-4">
                <div className="text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1">
                  Commentaire
                </div>
                <p className="text-xs leading-relaxed text-[var(--m3-on-surface)]">
                  {activeArchive.comment}
                </p>
              </div>
            )}
          </div>

          {/* Preview Inspector (352px) */}
          <aside className="w-full xl:w-[352px] shrink-0 border-t xl:border-t-0 xl:border-l border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] p-4 flex flex-col">
            <div className="flex items-center justify-between gap-2 pb-3 border-b border-[var(--m3-outline-variant)]/50">
              <span className="text-xs font-semibold text-[var(--m3-on-surface)] truncate">
                Aperçu
              </span>
              <div
                role="tablist"
                aria-label="Mode d'aperçu"
                className="flex items-center gap-1 rounded-lg bg-[var(--m3-surface-container)] p-0.5"
              >
                <button
                  type="button"
                  role="tab"
                  aria-selected={previewMode === 'content'}
                  onClick={() => setPreviewMode('content')}
                  className={`rounded-md px-2.5 py-1 text-xs font-medium m3-transition ${
                    previewMode === 'content'
                      ? 'bg-[var(--m3-surface-container-highest)] text-[var(--m3-on-surface)]'
                      : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                  }`}
                >
                  Contenu
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={previewMode === 'hex'}
                  onClick={() => setPreviewMode('hex')}
                  className={`rounded-md px-2.5 py-1 text-xs font-medium m3-transition ${
                    previewMode === 'hex'
                      ? 'bg-[var(--m3-surface-container-highest)] text-[var(--m3-on-surface)]'
                      : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                  }`}
                >
                  Hex
                </button>
              </div>
            </div>

            {previewEntry ? (
              <div className="mt-3 flex flex-1 flex-col gap-3 min-h-0">
                <div>
                  <div className="text-sm font-medium text-[var(--m3-on-surface)] break-all">
                    {previewEntry.name}
                  </div>
                  <div className="mt-1 text-[11px] text-[var(--m3-on-surface-variant)] font-mono tabular-nums">
                    {formatBytesFr(previewEntry.size)} · CRC32 {previewEntry.crc32}
                  </div>
                </div>

                {previewMode === 'hex' ? (
                  <pre className="flex-1 overflow-auto rounded-xl border border-[var(--m3-outline-variant)]/60 bg-[var(--m3-surface)] p-3 font-mono text-[11px] leading-relaxed text-[var(--m3-on-surface)]">
                    {formatHexDump(
                      previewEntry.contentBytes ??
                        previewEntry.contentText ??
                        `BLOODYRAR_BINARY_STREAM::${previewEntry.path}::CRC32=${previewEntry.crc32}`
                    )}
                  </pre>
                ) : previewEntry.contentText ? (
                  <pre className="flex-1 overflow-auto rounded-xl border border-[var(--m3-outline-variant)]/60 bg-[var(--m3-surface)] p-3.5 font-mono text-[11px] leading-relaxed text-[var(--m3-on-surface)] whitespace-pre-wrap">
                    {previewEntry.contentText}
                  </pre>
                ) : (
                  <div className="flex-1 rounded-xl border border-[var(--m3-outline-variant)]/60 bg-[var(--m3-surface)] p-4 flex flex-col justify-between gap-4">
                    <div className="space-y-3">
                      <div className="rounded-lg border border-[var(--m3-outline-variant)]/50 bg-[var(--m3-surface-container)] p-5 text-center">
                        <FileImage
                          className="mx-auto h-7 w-7 text-[var(--m3-accent-text)] mb-2"
                          aria-hidden="true"
                        />
                        <div className="text-xs font-medium text-[var(--m3-on-surface)] truncate">
                          {previewEntry.name}
                        </div>
                        <div className="mt-1 text-[11px] text-[var(--m3-on-surface-variant)] tabular-nums">
                          Binaire compressé ({formatBytesFr(previewEntry.packedSize)})
                        </div>
                      </div>
                      <p className="text-xs leading-relaxed text-[var(--m3-on-surface-variant)]">
                        Fichier binaire non affichable en texte. Basculez sur l&apos;onglet Hex pour
                        inspecter les octets.
                      </p>
                    </div>
                  </div>
                )}
              </div>
            ) : (
              <div className="flex flex-1 items-center justify-center text-xs text-[var(--m3-on-surface-variant)]">
                Sélectionnez un fichier dans la table.
              </div>
            )}
          </aside>
        </div>
      </div>
    </div>
  );
}
