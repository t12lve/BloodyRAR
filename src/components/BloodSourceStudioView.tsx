import { useEffect, useState } from 'react';
import { Copy, Check, Download, FileCode2 } from 'lucide-react';
import {
  BLOOD_COMPILER_VERSION,
  BLOOD_WORKSPACE_FILES,
  BloodSourceFile,
} from '../data/bloodWorkspaceSources';
import { GpuBackend, TargetArch, TargetOs } from '../utils/archiveEngine';

interface BloodSourceStudioViewProps {
  gpuBackend: GpuBackend;
  onChangeGpuBackend: (backend: GpuBackend) => void;
  onDownloadBloodWorkspaceZip: () => void;
  initialPath?: string | null;
}

interface TargetProfile {
  id: string;
  label: string;
  shortLabel: string;
  os: TargetOs;
  arch: TargetArch;
  triple: string;
  gpuBackend: GpuBackend;
  gpuLabel: string;
  shellLabel: string;
  buildCmd: string;
  manifestPath: string;
}

const TARGET_PROFILES: TargetProfile[] = [
  {
    id: 'win-x64',
    label: 'Windows 11 x86-64',
    shortLabel: 'Win x64',
    os: 'windows',
    arch: 'x64',
    triple: 'x86_64-windows',
    gpuBackend: 'dx12',
    gpuLabel: 'DirectX 12 / Vulkan',
    shellLabel: 'IExplorerCommand COM DLL + Sparse MSIX',
    buildCmd: 'blood build bloodyrar_cli.main --target x86_64-windows -o dist/bloodyrar-win-x64.exe',
    manifestPath: 'packaging/windows/AppxManifest.xml',
  },
  {
    id: 'win-arm64',
    label: 'Windows 11 ARM64',
    shortLabel: 'Win ARM64',
    os: 'windows',
    arch: 'arm64',
    triple: 'aarch64-windows',
    gpuBackend: 'dx12',
    gpuLabel: 'DirectX 12 ARM64',
    shellLabel: 'IExplorerCommand COM DLL + Sparse MSIX',
    buildCmd: 'blood build bloodyrar_cli.main --target aarch64-windows -o dist/bloodyrar-win-arm64.exe',
    manifestPath: 'packaging/windows/AppxManifest.xml',
  },
  {
    id: 'macos-arm64',
    label: 'macOS Apple Silicon',
    shortLabel: 'macOS ARM64',
    os: 'macos',
    arch: 'arm64',
    triple: 'aarch64-macos',
    gpuBackend: 'metal',
    gpuLabel: 'Metal',
    shellLabel: 'Finder Sync Extension (.appex)',
    buildCmd: 'blood build bloodyrar_cli.main --target aarch64-macos -o dist/bloodyrar-macos-arm64',
    manifestPath: 'packaging/macos/FinderSyncInfo.plist',
  },
  {
    id: 'macos-x64',
    label: 'macOS Intel',
    shortLabel: 'macOS x64',
    os: 'macos',
    arch: 'x64',
    triple: 'x86_64-macos',
    gpuBackend: 'metal',
    gpuLabel: 'Metal',
    shellLabel: 'Finder Sync Extension (.appex)',
    buildCmd: 'blood build bloodyrar_cli.main --target x86_64-macos -o dist/bloodyrar-macos-x64',
    manifestPath: 'packaging/macos/FinderSyncInfo.plist',
  },
  {
    id: 'linux-x64',
    label: 'Linux x86-64',
    shortLabel: 'Linux x64',
    os: 'linux',
    arch: 'x64',
    triple: 'x86_64-linux',
    gpuBackend: 'vulkan',
    gpuLabel: 'Vulkan (Wayland / XCB)',
    shellLabel: 'Dolphin ServiceMenu / Nautilus',
    buildCmd: 'blood build bloodyrar_cli.main --target x86_64-linux -o dist/bloodyrar-linux-x64',
    manifestPath: 'packaging/linux/bloodyrar-servicemenu.desktop',
  },
  {
    id: 'linux-arm64',
    label: 'Linux ARM64',
    shortLabel: 'Linux ARM64',
    os: 'linux',
    arch: 'arm64',
    triple: 'aarch64-linux',
    gpuBackend: 'vulkan',
    gpuLabel: 'Vulkan ARM64',
    shellLabel: 'Dolphin ServiceMenu / Nautilus',
    buildCmd: 'BLOOD_CPU=generic blood build bloodyrar_cli.main --target aarch64-linux -o dist/bloodyrar-linux-arm64',
    manifestPath: 'packaging/linux/bloodyrar-servicemenu.desktop',
  },
];

const PACKAGE_LABELS: Record<BloodSourceFile['pkg'], string> = {
  workspace: 'Workspace',
  bloodyrar_core: 'bloodyrar_core',
  bloodyrar_gui: 'bloodyrar_gui',
  bloodyrar_shell: 'bloodyrar_shell',
  bloodyrar_cli: 'bloodyrar_cli',
  github_pages: 'GitHub Pages',
  packaging: 'Packaging',
};

export function BloodSourceStudioView({
  gpuBackend,
  onChangeGpuBackend,
  onDownloadBloodWorkspaceZip,
  initialPath,
}: BloodSourceStudioViewProps) {
  const [selectedPath, setSelectedPath] = useState<string>(initialPath || 'gui/shaders/bloodyrar_fluid.wgsl');
  const [selectedTargetId, setSelectedTargetId] = useState<string>('win-x64');
  const [copiedFile, setCopiedFile] = useState(false);
  const [copiedCmd, setCopiedCmd] = useState(false);

  useEffect(() => {
    if (initialPath) {
      setSelectedPath(initialPath);
    }
  }, [initialPath]);

  const activeFile =
    BLOOD_WORKSPACE_FILES.find((f) => f.path === selectedPath) ?? BLOOD_WORKSPACE_FILES[0];
  const activeTarget =
    TARGET_PROFILES.find((t) => t.id === selectedTargetId) ?? TARGET_PROFILES[0];

  const handleSelectTarget = (profile: TargetProfile) => {
    setSelectedTargetId(profile.id);
    onChangeGpuBackend(profile.gpuBackend);
  };

  const handleCopyFile = async () => {
    try {
      await navigator.clipboard.writeText(activeFile.content);
      setCopiedFile(true);
      window.setTimeout(() => setCopiedFile(false), 1800);
    } catch {
      setCopiedFile(false);
    }
  };

  const handleCopyCmd = async () => {
    try {
      await navigator.clipboard.writeText(activeTarget.buildCmd);
      setCopiedCmd(true);
      window.setTimeout(() => setCopiedCmd(false), 1800);
    } catch {
      setCopiedCmd(false);
    }
  };

  return (
    <div className="flex flex-1 min-h-0 flex-col bg-[var(--m3-surface)]">
      {/* Compact Engineering Header + Target Switcher */}
      <div className="border-b border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] px-4 sm:px-6 py-4 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="min-w-0">
            <h1 className="font-display text-lg sm:text-xl font-semibold text-[var(--m3-on-surface)]">
              Code source BloodyRAR ({BLOOD_COMPILER_VERSION})
            </h1>
            <p className="mt-0.5 text-xs text-[var(--m3-on-surface-variant)]">
              Workspace Blood natif (10 tests VM validés · 0 erreur blood lint), cdylib C-ABI, shader liquide WGSL et GitHub Page autonome.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <div
              role="group"
              aria-label="Backend GPU actif"
              className="inline-flex items-center rounded-lg bg-[var(--m3-surface-container)] p-0.5"
            >
              {(['dx12', 'metal', 'vulkan'] as const).map((b) => (
                <button
                  key={b}
                  type="button"
                  onClick={() => onChangeGpuBackend(b)}
                  className={`rounded-md px-2.5 py-1 font-mono text-xs font-medium m3-transition ${
                    gpuBackend === b
                      ? 'bg-[var(--m3-primary-container)] text-[var(--m3-on-primary-container)]'
                      : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                  }`}
                >
                  {b.toUpperCase()}
                </button>
              ))}
            </div>
            <button
              type="button"
              onClick={onDownloadBloodWorkspaceZip}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[var(--m3-primary)] px-3.5 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition whitespace-nowrap"
            >
              <Download className="h-3.5 w-3.5" aria-hidden="true" />
              Télécharger le dépôt (.zip)
            </button>
          </div>
        </div>

        {/* Single-Row Target Matrix & Build Command */}
        <div className="rounded-xl border border-[var(--m3-outline-variant)]/60 bg-[var(--m3-surface-container)] p-3.5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div
              className="flex flex-wrap items-center gap-1"
              role="tablist"
              aria-label="Cibles OS et architectures"
            >
              {TARGET_PROFILES.map((profile) => {
                const active = profile.id === activeTarget.id;
                return (
                  <button
                    key={profile.id}
                    type="button"
                    role="tab"
                    aria-selected={active}
                    onClick={() => handleSelectTarget(profile)}
                    className={`rounded-md px-2.5 py-1 text-xs font-medium m3-transition whitespace-nowrap ${
                      active
                        ? 'bg-[var(--m3-primary-container)] text-[var(--m3-on-primary-container)]'
                        : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                    }`}
                  >
                    {profile.shortLabel}
                  </button>
                );
              })}
            </div>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-[var(--m3-on-surface-variant)]">
              <span className="font-mono text-[var(--m3-accent-text)]">{activeTarget.triple}</span>
              <span>{activeTarget.gpuLabel}</span>
              <span>{activeTarget.shellLabel}</span>
            </div>
          </div>

          <div className="flex flex-wrap sm:flex-nowrap items-center gap-2">
            <code className="flex-1 min-w-0 overflow-x-auto rounded-lg border border-[var(--m3-outline-variant)]/60 bg-[var(--m3-surface)] px-3 py-1.5 font-mono text-xs text-[var(--m3-on-surface)] whitespace-nowrap">
              {activeTarget.buildCmd}
            </code>
            <button
              type="button"
              onClick={handleCopyCmd}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--m3-outline-variant)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap shrink-0"
            >
              {copiedCmd ? (
                <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
              ) : (
                <Copy className="h-3.5 w-3.5" aria-hidden="true" />
              )}
              {copiedCmd ? 'Copié' : 'Copier'}
            </button>
            <button
              type="button"
              onClick={() => setSelectedPath(activeTarget.manifestPath)}
              className="inline-flex h-8 items-center rounded-lg bg-[var(--m3-secondary-container)] px-3 text-xs font-medium text-[var(--m3-on-secondary-container)] hover:opacity-90 m3-transition whitespace-nowrap shrink-0"
            >
              Voir manifeste
            </button>
          </div>
        </div>
      </div>

      {/* Split Workspace Explorer + Code Viewer */}
      <div className="flex flex-1 min-h-0 flex-col lg:flex-row">
        <aside className="w-full lg:w-72 shrink-0 border-b lg:border-b-0 lg:border-r border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] p-4 overflow-y-auto">
          <div className="mb-2 text-xs font-medium text-[var(--m3-on-surface-variant)] tabular-nums">
            Fichiers ({BLOOD_WORKSPACE_FILES.length})
          </div>
          <ul className="space-y-1">
            {BLOOD_WORKSPACE_FILES.map((file) => {
              const active = file.path === activeFile.path;
              return (
                <li key={file.path}>
                  <button
                    type="button"
                    onClick={() => setSelectedPath(file.path)}
                    className={`w-full flex items-start gap-2.5 rounded-lg px-2.5 py-2 text-left m3-transition ${
                      active
                        ? 'bg-[var(--m3-secondary-container)] text-[var(--m3-on-secondary-container)]'
                        : 'text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)]/60'
                    }`}
                  >
                    <FileCode2
                      className="h-4 w-4 mt-0.5 shrink-0 text-[var(--m3-accent-text)]"
                      aria-hidden="true"
                    />
                    <div className="min-w-0 flex-1">
                      <div className="truncate font-mono text-xs font-medium">{file.path}</div>
                      <div className="text-[11px] text-[var(--m3-on-surface-variant)]">
                        {PACKAGE_LABELS[file.pkg]}
                      </div>
                    </div>
                  </button>
                </li>
              );
            })}
          </ul>
        </aside>

        <section className="flex flex-1 min-w-0 flex-col bg-[var(--m3-surface)]">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--m3-outline-variant)]/60 px-4 sm:px-5 py-3">
            <div className="min-w-0">
              <div className="font-mono text-xs font-semibold text-[var(--m3-on-surface)] truncate">
                bloodyrar-blood/{activeFile.path}
              </div>
              <p className="mt-0.5 text-xs text-[var(--m3-on-surface-variant)]">
                {activeFile.summary}
              </p>
            </div>
            <button
              type="button"
              onClick={handleCopyFile}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--m3-outline-variant)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
            >
              {copiedFile ? (
                <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
              ) : (
                <Copy className="h-3.5 w-3.5" aria-hidden="true" />
              )}
              {copiedFile ? 'Copié' : 'Copier'}
            </button>
          </div>

          <div className="flex-1 overflow-auto p-4 sm:p-5">
            <pre className="font-mono text-xs leading-6 text-[var(--m3-on-surface)] whitespace-pre">
              {activeFile.content}
            </pre>
          </div>
        </section>
      </div>
    </div>
  );
}
