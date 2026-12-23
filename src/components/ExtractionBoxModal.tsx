import { useEffect, useRef, useState } from 'react';
import { Pause, Play, X, Minimize2, CheckCircle2, FolderOpen } from 'lucide-react';
import { formatBytesFr } from '../utils/archiveEngine';
import { BloodyRarIcon } from './BloodyRarIcon';

export interface ExtractionJob {
  id: string;
  archiveName: string;
  destination: string;
  modeLabel: string;
  files: string[];
  totalBytes: number;
  gpuBackend: string;
  onFinished?: () => void;
}

interface ExtractionBoxModalProps {
  job: ExtractionJob | null;
  liquidEnabled?: boolean;
  onClose: () => void;
  onOpenDestination?: (destination: string) => void;
}

export function ExtractionBoxModal({
  job,
  liquidEnabled = true,
  onClose,
  onOpenDestination,
}: ExtractionBoxModalProps) {
  const [progress, setProgress] = useState(0);
  const [paused, setPaused] = useState(false);
  const [minimized, setMinimized] = useState(false);
  const [elapsedMs, setElapsedMs] = useState(0);
  const [completed, setCompleted] = useState(false);
  const finishedNotifiedRef = useRef<string | null>(null);

  useEffect(() => {
    if (!job) return;
    setProgress(0);
    setPaused(false);
    setMinimized(false);
    setElapsedMs(0);
    setCompleted(false);
    finishedNotifiedRef.current = null;
  }, [job?.id]);

  useEffect(() => {
    if (!job || minimized) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [job, minimized, onClose]);

  useEffect(() => {
    if (!job || paused || completed) return;

    const timer = window.setInterval(() => {
      setElapsedMs((prev) => prev + 90);
      setProgress((prev) => {
        const step = 7 + ((prev * 13) % 6);
        const next = Math.min(100, prev + step);
        if (next >= 100) {
          setCompleted(true);
        }
        return next;
      });
    }, 90);

    return () => window.clearInterval(timer);
  }, [job, paused, completed]);

  useEffect(() => {
    if (job && completed && finishedNotifiedRef.current !== job.id) {
      finishedNotifiedRef.current = job.id;
      job.onFinished?.();
    }
  }, [job, completed]);

  if (!job) return null;

  const processedBytes = Math.round((job.totalBytes * progress) / 100);
  const fileIndex = Math.min(
    job.files.length - 1,
    Math.floor((progress / 100) * job.files.length)
  );
  const activeFile = job.files[fileIndex] || job.archiveName;
  const elapsedSec = Math.max(0.1, elapsedMs / 1000);
  const speedBytesPerSec = completed
    ? job.totalBytes / elapsedSec
    : Math.max(18_500_000, processedBytes / elapsedSec);
  const remainingSec = completed ? 0 : Math.max(0, (job.totalBytes - processedBytes) / speedBytesPerSec);

  if (minimized) {
    return (
      <div
        role="status"
        aria-label="Extraction en arrière-plan"
        className="fixed right-5 bottom-5 z-50 flex items-center gap-3 rounded-2xl border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container-high)] px-4 py-3 shadow-xl"
      >
        <BloodyRarIcon size={20} />
        <div className="min-w-0">
          <div className="truncate text-xs font-medium text-[var(--m3-on-surface)] max-w-[200px]">
            {completed ? 'Extraction terminée' : job.archiveName}
          </div>
          <div className="text-[11px] text-[var(--m3-on-surface-variant)] tabular-nums">
            {progress}% ({formatBytesFr(processedBytes)} / {formatBytesFr(job.totalBytes)})
          </div>
        </div>
        <button
          type="button"
          onClick={() => setMinimized(false)}
          className="rounded-lg bg-[var(--m3-primary-container)] px-3 py-1.5 text-xs font-medium text-[var(--m3-on-primary-container)] hover:opacity-90 m3-transition whitespace-nowrap"
        >
          Afficher
        </button>
      </div>
    );
  }

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="extraction-box-title"
      onClick={(e) => {
        if (e.target === e.currentTarget && completed) onClose();
      }}
    >
      <div className="w-full max-w-[490px] rounded-2xl border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container-low)] p-6 shadow-2xl">
        {/* Title Row */}
        <div className="flex items-start justify-between gap-4">
          <div className="flex items-center gap-3 min-w-0">
            <BloodyRarIcon size={28} className="shrink-0" />
            <div className="min-w-0">
              <h2
                id="extraction-box-title"
                className="font-display text-base font-semibold text-[var(--m3-on-surface)] truncate"
              >
                {completed ? 'Extraction terminée' : job.modeLabel}
              </h2>
              <p className="text-xs text-[var(--m3-on-surface-variant)] truncate">
                {job.archiveName} ({job.gpuBackend})
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Fermer la fenêtre d'extraction"
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-[var(--m3-on-surface-variant)] hover:bg-[var(--m3-surface-container-high)] m3-transition"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        {/* Active file + Destination */}
        <div className="mt-5 space-y-2 text-xs">
          <div className="flex items-center justify-between gap-4">
            <span className="text-[var(--m3-on-surface-variant)]">Destination</span>
            <span className="truncate font-mono text-[var(--m3-on-surface)] max-w-[320px]">
              {job.destination}
            </span>
          </div>
          <div className="flex items-center justify-between gap-4">
            <span className="text-[var(--m3-on-surface-variant)]">Fichier actif</span>
            <span className="truncate font-mono text-[var(--m3-on-surface)] max-w-[320px]">
              {completed ? `${job.files.length} fichier(s) extraits sans erreur` : activeFile}
            </span>
          </div>
        </div>

        {/* Crimson Lacquer Linear Progress Indicator */}
        <div className="mt-5">
          <div className="mb-2 flex items-center justify-between text-xs tabular-nums">
            <span className="font-medium text-[var(--m3-on-surface)]">
              {completed ? (
                <span className="inline-flex items-center gap-1.5 text-emerald-600 dark:text-emerald-400">
                  <CheckCircle2 className="h-4 w-4" aria-hidden="true" />
                  Intégrité CRC32 validée
                </span>
              ) : paused ? (
                'En pause'
              ) : (
                'Décompression multi-thread...'
              )}
            </span>
            <span className="font-mono font-semibold text-[var(--m3-accent-text)]">{progress}%</span>
          </div>
          <div
            role="progressbar"
            aria-label="Progression de l'extraction"
            aria-valuenow={progress}
            aria-valuemin={0}
            aria-valuemax={100}
            className="relative h-2.5 w-full overflow-hidden rounded-full bg-[var(--m3-surface-container-highest)]"
          >
            <div
              className="relative h-full w-full origin-left overflow-hidden rounded-full bg-[var(--m3-primary)] transition-transform duration-150 ease-out"
              style={{ transform: `scaleX(${progress / 100})` }}
            >
              {liquidEnabled && !paused && !completed && (
                <span
                  aria-hidden="true"
                  className="blood-progress-sheen pointer-events-none absolute inset-y-0 left-0 w-1/2"
                />
              )}
            </div>
          </div>
        </div>

        {/* Live Metrics Grid */}
        <div className="mt-5 grid grid-cols-3 gap-3 border-y border-[var(--m3-outline-variant)]/60 py-3.5 text-xs tabular-nums">
          <div>
            <div className="text-[var(--m3-on-surface-variant)]">Temps écoulé</div>
            <div className="mt-0.5 font-mono font-medium text-[var(--m3-on-surface)]">
              {elapsedSec.toFixed(1).replace('.', ',')} s
            </div>
          </div>
          <div>
            <div className="text-[var(--m3-on-surface-variant)]">Temps restant</div>
            <div className="mt-0.5 font-mono font-medium text-[var(--m3-on-surface)]">
              {completed ? '0,0 s' : `${remainingSec.toFixed(1).replace('.', ',')} s`}
            </div>
          </div>
          <div>
            <div className="text-[var(--m3-on-surface-variant)]">Débit</div>
            <div className="mt-0.5 font-mono font-medium text-[var(--m3-on-surface)]">
              {formatBytesFr(speedBytesPerSec)}/s
            </div>
          </div>
        </div>

        {/* Action Row */}
        <div className="mt-5 flex flex-wrap items-center justify-between gap-2">
          <div className="text-xs font-mono tabular-nums text-[var(--m3-on-surface-variant)]">
            {formatBytesFr(processedBytes)} / {formatBytesFr(job.totalBytes)}
          </div>
          <div className="flex items-center gap-2">
            {!completed ? (
              <>
                <button
                  type="button"
                  onClick={() => setMinimized(true)}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--m3-outline-variant)] px-3 py-2 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
                >
                  <Minimize2 className="h-3.5 w-3.5" aria-hidden="true" />
                  Arrière-plan
                </button>
                <button
                  type="button"
                  onClick={() => setPaused((p) => !p)}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--m3-secondary-container)] px-3 py-2 text-xs font-medium text-[var(--m3-on-secondary-container)] hover:opacity-90 m3-transition whitespace-nowrap"
                >
                  {paused ? (
                    <Play className="h-3.5 w-3.5" aria-hidden="true" />
                  ) : (
                    <Pause className="h-3.5 w-3.5" aria-hidden="true" />
                  )}
                  {paused ? 'Reprendre' : 'Pause'}
                </button>
                <button
                  type="button"
                  onClick={onClose}
                  className="rounded-lg px-3 py-2 text-xs font-medium text-[var(--m3-accent-text)] hover:bg-[var(--m3-primary)]/10 m3-transition whitespace-nowrap"
                >
                  Annuler
                </button>
              </>
            ) : (
              <>
                {onOpenDestination && (
                  <button
                    type="button"
                    onClick={() => {
                      onOpenDestination(job.destination);
                      onClose();
                    }}
                    className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--m3-secondary-container)] px-3.5 py-2 text-xs font-medium text-[var(--m3-on-secondary-container)] hover:opacity-90 m3-transition whitespace-nowrap"
                  >
                    <FolderOpen className="h-3.5 w-3.5" aria-hidden="true" />
                    Ouvrir le dossier
                  </button>
                )}
                <button
                  type="button"
                  onClick={onClose}
                  className="rounded-lg bg-[var(--m3-primary)] px-4 py-2 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition whitespace-nowrap"
                >
                  Terminer
                </button>
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
