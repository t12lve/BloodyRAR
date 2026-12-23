import { useEffect, useState } from 'react';
import { X, ShieldCheck, AlertTriangle, Lock } from 'lucide-react';
import {
  ArchiveDocument,
  ArchiveFormat,
  CompressionLevel,
  CreateArchiveOptions,
  ExtractOptions,
  IntegrityTestResult,
  OverwriteMode,
  stripArchiveExtension,
} from '../utils/archiveEngine';

function useEscapeClose(active: boolean, onClose: () => void) {
  useEffect(() => {
    if (!active) return;
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKey);
    return () => {
      document.body.style.overflow = prevOverflow;
      window.removeEventListener('keydown', handleKey);
    };
  }, [active, onClose]);
}

interface ExtractDialogProps {
  archive: ArchiveDocument | null;
  onClose: () => void;
  onConfirm: (options: ExtractOptions) => void;
}

export function ExtractDialog({ archive, onClose, onConfirm }: ExtractDialogProps) {
  const [destination, setDestination] = useState('D:\\Extractions\\');
  const [overwrite, setOverwrite] = useState<OverwriteMode>('ask');
  const [keepBrokenFiles, setKeepBrokenFiles] = useState(false);
  const [openExplorerAfter, setOpenExplorerAfter] = useState(true);
  const [createSubfolder, setCreateSubfolder] = useState(true);
  const [password, setPassword] = useState('');
  const [gpuAccelerated, setGpuAccelerated] = useState(true);
  const [error, setError] = useState('');

  useEscapeClose(Boolean(archive), onClose);

  useEffect(() => {
    if (archive) {
      setDestination(`D:\\Projets\\Studio\\${stripArchiveExtension(archive.name)}\\`);
      setCreateSubfolder(true);
      setPassword('');
      setError('');
    }
  }, [archive]);

  if (!archive) return null;

  const handleToggleSubfolder = (checked: boolean) => {
    setCreateSubfolder(checked);
    setDestination(
      checked
        ? `D:\\Projets\\Studio\\${stripArchiveExtension(archive.name)}\\`
        : 'D:\\Projets\\Studio\\'
    );
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!destination.trim()) {
      setError('Veuillez indiquer un dossier de destination.');
      return;
    }
    onConfirm({
      destination: destination.trim(),
      overwrite,
      keepBrokenFiles,
      openExplorerAfter,
      createSubfolder,
      password,
      gpuAccelerated,
    });
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="extract-dialog-title"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-[540px] rounded-2xl border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container-low)] p-6 shadow-2xl"
      >
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0">
            <h2 id="extract-dialog-title" className="font-display text-lg font-semibold text-[var(--m3-on-surface)]">
              Extraire les fichiers
            </h2>
            <p className="mt-0.5 text-xs text-[var(--m3-on-surface-variant)] truncate">
              {archive.name} ({archive.entries.length} élément{archive.entries.length > 1 ? 's' : ''})
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Fermer la boîte d'extraction"
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)] m3-transition"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        <div className="mt-5 space-y-5">
          <div>
            <label htmlFor="extract-dest" className="block text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1.5">
              Chemin de destination
            </label>
            <input
              id="extract-dest"
              type="text"
              value={destination}
              onChange={(e) => {
                setDestination(e.target.value);
                setError('');
              }}
              className="w-full rounded-lg border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container)] px-3.5 py-2.5 font-mono text-xs text-[var(--m3-on-surface)] focus:border-[var(--m3-primary)]"
            />
            {error && <p className="mt-1.5 text-xs text-rose-400">{error}</p>}
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <fieldset className="space-y-2">
              <legend className="text-xs font-medium text-[var(--m3-on-surface-variant)] mb-2">
                Mode de remplacement
              </legend>
              {(
                [
                  ['ask', 'Demander avant de remplacer'],
                  ['overwrite', 'Remplacer sans demander'],
                  ['skip', 'Ignorer les fichiers existants'],
                  ['rename', 'Renommer automatiquement'],
                ] as const
              ).map(([value, label]) => (
                <label key={value} className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
                  <input
                    type="radio"
                    name="overwrite-mode"
                    checked={overwrite === value}
                    onChange={() => setOverwrite(value)}
                    className="accent-[var(--m3-primary)]"
                  />
                  <span>{label}</span>
                </label>
              ))}
            </fieldset>

            <fieldset className="space-y-2.5">
              <legend className="text-xs font-medium text-[var(--m3-on-surface-variant)] mb-2">
                Options diverses
              </legend>
              <label className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
                <input
                  type="checkbox"
                  checked={createSubfolder}
                  onChange={(e) => handleToggleSubfolder(e.target.checked)}
                  className="accent-[var(--m3-primary)]"
                />
                <span>Créer le sous-dossier de l&apos;archive</span>
              </label>
              <label className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
                <input
                  type="checkbox"
                  checked={openExplorerAfter}
                  onChange={(e) => setOpenExplorerAfter(e.target.checked)}
                  className="accent-[var(--m3-primary)]"
                />
                <span>Afficher les fichiers dans l&apos;Explorateur</span>
              </label>
              <label className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
                <input
                  type="checkbox"
                  checked={keepBrokenFiles}
                  onChange={(e) => setKeepBrokenFiles(e.target.checked)}
                  className="accent-[var(--m3-primary)]"
                />
                <span>Conserver les fichiers altérés</span>
              </label>
              <label className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
                <input
                  type="checkbox"
                  checked={gpuAccelerated}
                  onChange={(e) => setGpuAccelerated(e.target.checked)}
                  className="accent-[var(--m3-primary)]"
                />
                <span>Progression GPU fluide (Blood pkg/ui)</span>
              </label>
            </fieldset>
          </div>

          {archive.encrypted && (
            <div>
              <label htmlFor="extract-pwd" className="block text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1.5">
                Mot de passe AES-256
              </label>
              <input
                id="extract-pwd"
                type="password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="Saisir la clé de déchiffrement..."
                className="w-full rounded-lg border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container)] px-3.5 py-2.5 text-xs text-[var(--m3-on-surface)] focus:border-[var(--m3-primary)]"
              />
            </div>
          )}
        </div>

        <div className="mt-6 flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg px-4 py-2 text-xs font-medium text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)] m3-transition"
          >
            Annuler
          </button>
          <button
            type="submit"
            className="rounded-lg bg-[var(--m3-primary)] px-4 py-2 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition whitespace-nowrap"
          >
            Lancer l&apos;extraction
          </button>
        </div>
      </form>
    </div>
  );
}

interface CreateArchiveDialogProps {
  open: boolean;
  defaultBaseName?: string;
  onClose: () => void;
  onCreate: (options: CreateArchiveOptions) => void;
}

export function CreateArchiveDialog({
  open,
  defaultBaseName = 'Pack_BloodyRAR',
  onClose,
  onCreate,
}: CreateArchiveDialogProps) {
  const [name, setName] = useState(`${defaultBaseName}.zip`);
  const [format, setFormat] = useState<ArchiveFormat>('zip');
  const [level, setLevel] = useState<CompressionLevel>('normal');
  const [password, setPassword] = useState('');
  const [encryptFilenames, setEncryptFilenames] = useState(false);
  const [solid, setSolid] = useState(false);
  const [sfx, setSfx] = useState(false);
  const [lockArchive, setLockArchive] = useState(false);
  const [testAfterCreate, setTestAfterCreate] = useState(true);
  const [recoveryPercent, setRecoveryPercent] = useState(3);
  const [splitVolumeMb, setSplitVolumeMb] = useState<string>('');
  const [comment, setComment] = useState('');
  const [error, setError] = useState('');

  useEscapeClose(open, onClose);

  useEffect(() => {
    if (open) {
      setFormat('zip');
      setName(`${defaultBaseName}.zip`);
      setLevel('normal');
      setPassword('');
      setEncryptFilenames(false);
      setSolid(false);
      setSfx(false);
      setLockArchive(false);
      setTestAfterCreate(true);
      setRecoveryPercent(3);
      setSplitVolumeMb('');
      setComment('');
      setError('');
    }
  }, [open, defaultBaseName]);

  if (!open) return null;

  const handleFormatChange = (nextFmt: ArchiveFormat) => {
    setFormat(nextFmt);
    const stem = stripArchiveExtension(name) || defaultBaseName;
    setName(`${stem}.${nextFmt}`);
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      setError("Veuillez saisir un nom d'archive.");
      return;
    }
    const parsedSplit = splitVolumeMb.trim() ? Number(splitVolumeMb) : null;
    onCreate({
      archiveName: name.trim(),
      format,
      level,
      password,
      encryptFilenames,
      solid,
      sfx,
      recoveryPercent,
      splitVolumeMb: parsedSplit && parsedSplit > 0 ? parsedSplit : null,
      lockArchive,
      comment: comment.trim(),
      testAfterCreate,
    });
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="create-dialog-title"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <form
        onSubmit={handleSubmit}
        className="w-full max-w-[580px] max-h-[90vh] overflow-y-auto rounded-2xl border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container-low)] p-6 shadow-2xl"
      >
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0">
            <h2 id="create-dialog-title" className="font-display text-lg font-semibold text-[var(--m3-on-surface)]">
              Ajouter à l&apos;archive
            </h2>
            <p className="mt-0.5 text-xs text-[var(--m3-on-surface-variant)]">
              Compression BloodyRAR (Blood 0.0.19, std.compress et chiffrement AES-256)
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Fermer la fenêtre de création d'archive"
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)] m3-transition"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        <div className="mt-5 space-y-4">
          <div>
            <label htmlFor="archive-name-input" className="block text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1.5">
              Nom de l&apos;archive
            </label>
            <input
              id="archive-name-input"
              type="text"
              value={name}
              onChange={(e) => {
                setName(e.target.value);
                setError('');
              }}
              className="w-full rounded-lg border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container)] px-3.5 py-2.5 font-mono text-xs text-[var(--m3-on-surface)] focus:border-[var(--m3-primary)]"
            />
            {error && <p className="mt-1.5 text-xs text-rose-400">{error}</p>}
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div>
              <span className="block text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1.5">
                Format d&apos;archive
              </span>
              <div className="grid grid-cols-2 gap-1.5">
                {(['zip', '7z', 'tar.zst', 'tar.gz'] as const).map((fmt) => (
                  <button
                    key={fmt}
                    type="button"
                    onClick={() => handleFormatChange(fmt)}
                    className={`rounded-lg px-3 py-2 text-xs font-medium m3-transition ${
                      format === fmt
                        ? 'bg-[var(--m3-primary-container)] text-[var(--m3-on-primary-container)]'
                        : 'bg-[var(--m3-surface-container)] text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)]'
                    }`}
                  >
                    .{fmt.toUpperCase()}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <label htmlFor="compression-level" className="block text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1.5">
                Méthode de compression
              </label>
              <select
                id="compression-level"
                value={level}
                onChange={(e) => setLevel(e.target.value as CompressionLevel)}
                className="w-full rounded-lg border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container)] px-3 py-2.5 text-xs text-[var(--m3-on-surface)] focus:border-[var(--m3-primary)]"
              >
                <option value="store">Stocker (0, sans compression)</option>
                <option value="fastest">Très rapide (1)</option>
                <option value="fast">Rapide (3)</option>
                <option value="normal">Normale (6, recommandé)</option>
                <option value="good">Bonne (7)</option>
                <option value="best">Maximale (9, LZMA2 / Zstd)</option>
              </select>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div>
              <label htmlFor="split-volume" className="block text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1.5">
                Découper en volumes (Mo, optionnel)
              </label>
              <input
                id="split-volume"
                type="number"
                min={1}
                placeholder="Ex. 100, 700, 4096"
                value={splitVolumeMb}
                onChange={(e) => setSplitVolumeMb(e.target.value)}
                className="w-full rounded-lg border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container)] px-3.5 py-2 font-mono text-xs text-[var(--m3-on-surface)] focus:border-[var(--m3-primary)]"
              />
            </div>

            <div>
              <label htmlFor="recovery-record" className="block text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1.5">
                Enregistrement de récupération ({recoveryPercent}%)
              </label>
              <input
                id="recovery-record"
                type="range"
                min={0}
                max={10}
                value={recoveryPercent}
                onChange={(e) => setRecoveryPercent(Number(e.target.value))}
                className="w-full accent-[var(--m3-primary)] mt-2"
              />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 pt-1">
            <label className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
              <input type="checkbox" checked={solid} onChange={(e) => setSolid(e.target.checked)} className="accent-[var(--m3-primary)]" />
              <span>Créer une archive solide</span>
            </label>
            <label className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
              <input type="checkbox" checked={sfx} onChange={(e) => setSfx(e.target.checked)} className="accent-[var(--m3-primary)]" />
              <span>Créer une archive SFX (.exe)</span>
            </label>
            <label className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
              <input type="checkbox" checked={lockArchive} onChange={(e) => setLockArchive(e.target.checked)} className="accent-[var(--m3-primary)]" />
              <span>Verrouiller l&apos;archive</span>
            </label>
            <label className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
              <input type="checkbox" checked={testAfterCreate} onChange={(e) => setTestAfterCreate(e.target.checked)} className="accent-[var(--m3-primary)]" />
              <span>Tester les fichiers archivés</span>
            </label>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div>
              <label htmlFor="create-pwd" className="block text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1.5">
                Mot de passe AES-256 (optionnel)
              </label>
              <input
                id="create-pwd"
                type="password"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="Laisser vide pour aucun chiffrement"
                className="w-full rounded-lg border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container)] px-3.5 py-2 text-xs text-[var(--m3-on-surface)] focus:border-[var(--m3-primary)]"
              />
            </div>
            <div className="flex items-end pb-2">
              <label className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
                <input
                  type="checkbox"
                  checked={encryptFilenames}
                  onChange={(e) => setEncryptFilenames(e.target.checked)}
                  disabled={!password}
                  className="accent-[var(--m3-primary)]"
                />
                <span className={!password ? 'opacity-50' : ''}>Chiffrer aussi les noms de fichiers</span>
              </label>
            </div>
          </div>

          <div>
            <label htmlFor="create-comment" className="block text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1.5">
              Commentaire d&apos;archive
            </label>
            <textarea
              id="create-comment"
              rows={2}
              value={comment}
              onChange={(e) => setComment(e.target.value)}
              placeholder="Note intégrée à l'en-tête de l'archive..."
              className="w-full rounded-lg border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container)] px-3.5 py-2 text-xs text-[var(--m3-on-surface)] focus:border-[var(--m3-primary)] resize-none"
            />
          </div>
        </div>

        <div className="mt-6 flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg px-4 py-2 text-xs font-medium text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)] m3-transition"
          >
            Annuler
          </button>
          <button
            type="submit"
            className="rounded-lg bg-[var(--m3-primary)] px-4 py-2 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition whitespace-nowrap"
          >
            Créer l&apos;archive
          </button>
        </div>
      </form>
    </div>
  );
}

interface IntegrityDialogProps {
  result: IntegrityTestResult | null;
  onClose: () => void;
}

export function IntegrityDialog({ result, onClose }: IntegrityDialogProps) {
  useEscapeClose(Boolean(result), onClose);

  if (!result) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="integrity-title"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-[460px] rounded-2xl border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container-low)] p-6 shadow-2xl">
        <div className="flex items-start justify-between gap-4">
          <div className="flex items-center gap-3 min-w-0">
            {result.crcVerified ? (
              <ShieldCheck className="h-5 w-5 text-emerald-500 shrink-0" aria-hidden="true" />
            ) : (
              <AlertTriangle className="h-5 w-5 text-amber-500 shrink-0" aria-hidden="true" />
            )}
            <div className="min-w-0">
              <h2 id="integrity-title" className="font-display text-base font-semibold text-[var(--m3-on-surface)]">
                Test d&apos;intégrité CRC32 et Zip-Slip
              </h2>
              <p className="text-xs text-[var(--m3-on-surface-variant)] truncate">{result.archiveName}</p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Fermer le rapport de test"
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)] m3-transition"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        <div className="mt-5 grid grid-cols-3 gap-3 border-y border-[var(--m3-outline-variant)]/60 py-4 text-xs tabular-nums">
          <div>
            <div className="text-[var(--m3-on-surface-variant)]">Fichiers vérifiés</div>
            <div className="mt-1 font-mono text-sm font-semibold text-[var(--m3-on-surface)]">
              {result.passedFiles} / {result.totalFiles}
            </div>
          </div>
          <div>
            <div className="text-[var(--m3-on-surface-variant)]">Temps</div>
            <div className="mt-1 font-mono text-sm font-semibold text-[var(--m3-on-surface)]">
              {result.elapsedMs} ms
            </div>
          </div>
          <div>
            <div className="text-[var(--m3-on-surface-variant)]">Verdict</div>
            <div
              className={`mt-1 font-medium ${
                result.crcVerified ? 'text-emerald-600 dark:text-emerald-400' : 'text-amber-500'
              }`}
            >
              {result.crcVerified ? 'Aucune erreur' : `${result.warnings.length} alerte(s)`}
            </div>
          </div>
        </div>

        {result.warnings.length > 0 ? (
          <ul className="mt-4 space-y-1.5 text-xs text-amber-500 font-mono">
            {result.warnings.map((w) => (
              <li key={w}>{w}</li>
            ))}
          </ul>
        ) : (
          <p className="mt-4 text-xs leading-relaxed text-[var(--m3-on-surface-variant)]">
            Toutes les sommes CRC32 et tous les chemins d&apos;extraction ont passé la validation Blood{' '}
            <code className="font-mono text-[var(--m3-on-surface)]">bloodyrar_core</code> et le garde Zip-Slip.
          </p>
        )}

        <div className="mt-6 flex justify-end">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg bg-[var(--m3-primary)] px-4 py-2 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition"
          >
            Fermer
          </button>
        </div>
      </div>
    </div>
  );
}

interface CommentDialogProps {
  archive: ArchiveDocument | null;
  onClose: () => void;
  onSave: (comment: string, locked: boolean) => void;
}

export function CommentDialog({ archive, onClose, onSave }: CommentDialogProps) {
  const [comment, setComment] = useState(archive?.comment ?? '');
  const [locked, setLocked] = useState(archive?.locked ?? false);

  useEscapeClose(Boolean(archive), onClose);

  useEffect(() => {
    if (archive) {
      setComment(archive.comment);
      setLocked(archive.locked);
    }
  }, [archive]);

  if (!archive) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="comment-dialog-title"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-[480px] rounded-2xl border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container-low)] p-6 shadow-2xl">
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0">
            <h2 id="comment-dialog-title" className="font-display text-base font-semibold text-[var(--m3-on-surface)]">
              Commentaire et verrouillage
            </h2>
            <p className="mt-0.5 text-xs text-[var(--m3-on-surface-variant)] truncate">{archive.name}</p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Fermer"
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)] m3-transition"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        <div className="mt-4 space-y-4">
          <div>
            <label htmlFor="edit-archive-comment" className="block text-xs font-medium text-[var(--m3-on-surface-variant)] mb-1.5">
              Commentaire intégré
            </label>
            <textarea
              id="edit-archive-comment"
              rows={4}
              value={comment}
              onChange={(e) => setComment(e.target.value)}
              className="w-full rounded-lg border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container)] p-3 text-xs text-[var(--m3-on-surface)] focus:border-[var(--m3-primary)]"
            />
          </div>

          <label className="flex items-center gap-2.5 text-xs text-[var(--m3-on-surface)] cursor-pointer">
            <input
              type="checkbox"
              checked={locked}
              onChange={(e) => setLocked(e.target.checked)}
              className="accent-[var(--m3-primary)]"
            />
            <Lock className="h-3.5 w-3.5 text-[var(--m3-on-surface-variant)]" aria-hidden="true" />
            <span>Verrouiller l&apos;archive contre toute modification accidentelle</span>
          </label>
        </div>

        <div className="mt-6 flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg px-4 py-2 text-xs font-medium text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)] m3-transition"
          >
            Annuler
          </button>
          <button
            type="button"
            onClick={() => onSave(comment, locked)}
            className="rounded-lg bg-[var(--m3-primary)] px-4 py-2 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition"
          >
            Enregistrer
          </button>
        </div>
      </div>
    </div>
  );
}

interface BenchmarkDialogProps {
  open: boolean;
  gpuBackend: string;
  onClose: () => void;
}

export function BenchmarkDialog({ open, gpuBackend, onClose }: BenchmarkDialogProps) {
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<{ threads: number; throughputMb: number; ratio: number; frameMs: number }>({
    threads: 16,
    throughputMb: 486,
    ratio: 64,
    frameMs: 0.42,
  });

  useEscapeClose(open, onClose);

  if (!open) return null;

  const runBench = () => {
    setRunning(true);
    window.setTimeout(() => {
      setResult({
        threads: navigator.hardwareConcurrency || 16,
        throughputMb: 472 + Math.floor(Math.random() * 68),
        ratio: 62 + Math.floor(Math.random() * 6),
        frameMs: Number((0.36 + Math.random() * 0.14).toFixed(2)),
      });
      setRunning(false);
    }, 450);
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="bench-dialog-title"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-[460px] rounded-2xl border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container-low)] p-6 shadow-2xl">
        <div className="flex items-start justify-between gap-4">
          <div className="min-w-0">
            <h2 id="bench-dialog-title" className="font-display text-base font-semibold text-[var(--m3-on-surface)]">
              Benchmark BloodyRAR (simulation locale)
            </h2>
            <p className="mt-0.5 text-xs text-[var(--m3-on-surface-variant)]">
              Pipeline Blood 0.0.19 sur {gpuBackend}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Fermer le benchmark"
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)] m3-transition"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        <div className="mt-5 grid grid-cols-2 gap-4 border-y border-[var(--m3-outline-variant)]/60 py-4 text-xs tabular-nums">
          <div>
            <div className="text-[var(--m3-on-surface-variant)]">Débit estimé</div>
            <div className="mt-1 font-mono text-lg font-semibold text-[var(--m3-accent-text)]">
              {running ? '...' : `${result.throughputMb} Mo/s`}
            </div>
          </div>
          <div>
            <div className="text-[var(--m3-on-surface-variant)]">Temps image UI GPU</div>
            <div className="mt-1 font-mono text-lg font-semibold text-[var(--m3-on-surface)]">
              {running ? '...' : `${result.frameMs} ms`}
            </div>
          </div>
          <div>
            <div className="text-[var(--m3-on-surface-variant)]">Cœurs détectés</div>
            <div className="mt-1 font-mono text-sm font-medium text-[var(--m3-on-surface)]">
              {result.threads} cœurs logiques
            </div>
          </div>
          <div>
            <div className="text-[var(--m3-on-surface-variant)]">Taux moyen (Zstd Blood)</div>
            <div className="mt-1 font-mono text-sm font-medium text-[var(--m3-on-surface)]">
              {result.ratio}% économisés
            </div>
          </div>
        </div>

        <div className="mt-6 flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={runBench}
            disabled={running}
            className="rounded-lg bg-[var(--m3-secondary-container)] px-4 py-2 text-xs font-medium text-[var(--m3-on-secondary-container)] hover:opacity-90 m3-transition disabled:opacity-60"
          >
            {running ? 'Mesure en cours...' : 'Relancer la simulation'}
          </button>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg bg-[var(--m3-primary)] px-4 py-2 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition"
          >
            Fermer
          </button>
        </div>
      </div>
    </div>
  );
}
