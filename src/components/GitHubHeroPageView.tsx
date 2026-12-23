import { useState } from 'react';
import { Check, Copy, Download, Droplets } from 'lucide-react';
import { AppSkin } from '../utils/archiveEngine';
import { BloodyRarIcon } from './BloodyRarIcon';
import { BloodLiquidCanvas } from './BloodLiquidCanvas';
import heroImageSrc from '../assets/images/hero_bloodyrar_obsidian_lacquer_1798013932601.jpg';

const REPO_URL = 'https://github.com/t12lve/BloodyRAR';

interface GitHubHeroPageViewProps {
  skin: AppSkin;
  onSelectSkin: (skin: AppSkin) => void;
  liquidEnabled: boolean;
  onToggleLiquid: () => void;
  onOpenManager: () => void;
  onOpenWin11Menu: () => void;
  onOpenBloodStudio: (initialPath?: string) => void;
  onDownloadWorkspaceZip: () => void;
}

type InstallTab = 'windows' | 'macos' | 'linux';

const RELEASES_URL = `${REPO_URL}/releases/latest`;

const INSTALL_COMMANDS: Record<
  InstallTab,
  { label: string; note: string; cmd: string }
> = {
  windows: {
    label: 'Windows (.exe Natif + Win11)',
    note: 'Installeur natif GPU BloodyRAR-2.0.0-windows-x64-setup.exe (zéro WebView, menu principal Windows 11 IExplorerCommand + Sparse MSIX + mises à jour auto SHA-256) :',
    cmd: 'irm https://raw.githubusercontent.com/t12lve/BloodyRAR/main/bloodyrar-blood/scripts/install-windows.ps1 | iex',
  },
  macos: {
    label: 'macOS (.dmg / .pkg)',
    note: 'Application universelle native GPU (Apple Silicon + Intel) .dmg / .pkg et pack universel BloodyRAR-macos-installer.tar.gz :',
    cmd: 'curl -fsSL https://github.com/t12lve/BloodyRAR/releases/latest/download/BloodyRAR-macos-installer.tar.gz | tar -xz && ./BloodyRAR-macos-installer/install-macos.command',
  },
  linux: {
    label: 'Linux (.deb / .rpm / portable)',
    note: 'Application native GPU (.deb, .rpm, portable) + binaires Blood x64/ARM64 + ServiceMenu Dolphin/Nautilus :',
    cmd: 'curl -fsSL https://raw.githubusercontent.com/t12lve/BloodyRAR/main/bloodyrar-blood/scripts/install-linux.sh | bash',
  },
};

const PLATFORM_MATRIX = [
  {
    platform: 'Windows 11 x86-64',
    triple: 'x86_64-windows',
    gpu: 'DirectX 12 / Vulkan',
    shell: 'IExplorerCommand COM DLL + Sparse MSIX',
  },
  {
    platform: 'Windows 11 ARM64',
    triple: 'aarch64-windows',
    gpu: 'DirectX 12 ARM64',
    shell: 'IExplorerCommand COM DLL + Sparse MSIX',
  },
  {
    platform: 'macOS Apple Silicon (M1–M4)',
    triple: 'aarch64-macos',
    gpu: 'Metal',
    shell: 'Finder Sync Extension (.appex)',
  },
  {
    platform: 'macOS Intel',
    triple: 'x86_64-macos',
    gpu: 'Metal',
    shell: 'Finder Sync Extension (.appex)',
  },
  {
    platform: 'Linux x86-64',
    triple: 'x86_64-linux',
    gpu: 'Vulkan (Wayland / XCB)',
    shell: 'Dolphin ServiceMenu / Nautilus',
  },
  {
    platform: 'Linux ARM64 (Pi 5, Asahi, Graviton)',
    triple: 'aarch64-linux',
    gpu: 'Vulkan ARM64',
    shell: 'Dolphin ServiceMenu / Nautilus',
  },
];

const PUBLISH_PAGES_CMD =
  'git init && git add . && git commit -m "BloodyRAR + GitHub Pages" && git branch -M main && git push -u origin main';

const SKIN_OPTIONS: { id: AppSkin; label: string; swatch: string }[] = [
  { id: 'dracula', label: 'Dracula', swatch: '#B81D34' },
  { id: 'obsidian', label: 'Obsidienne', swatch: '#5E1D2B' },
  { id: 'parchment', label: 'Parchemin', swatch: '#EAE1D9' },
];

export function GitHubHeroPageView({
  skin,
  onSelectSkin,
  liquidEnabled,
  onToggleLiquid,
  onOpenManager,
  onOpenWin11Menu,
  onOpenBloodStudio,
  onDownloadWorkspaceZip,
}: GitHubHeroPageViewProps) {
  const [installTab, setInstallTab] = useState<InstallTab>('windows');
  const [copiedInstall, setCopiedInstall] = useState(false);
  const [copiedPublish, setCopiedPublish] = useState(false);
  const [heroImgFailed, setHeroImgFailed] = useState(false);

  const activeInstall = INSTALL_COMMANDS[installTab];

  const copyText = async (value: string, setter: (v: boolean) => void) => {
    try {
      await navigator.clipboard.writeText(value);
      setter(true);
      window.setTimeout(() => setter(false), 1800);
    } catch {
      setter(false);
    }
  };

  return (
    <div className="flex-1 bg-[var(--m3-surface)] text-[var(--m3-on-surface)] overflow-y-auto overflow-x-hidden">
      {/* Opening Hero Stage with Interactive Crimson Lacquer Liquid Pool */}
      <section className="relative border-b border-[var(--m3-outline-variant)]/70">
        <div className="relative z-10 mx-auto max-w-[1200px] px-4 sm:px-8 pt-10 pb-8 lg:pt-14 lg:pb-10">
          <div className="grid grid-cols-1 lg:grid-cols-12 items-stretch gap-8 lg:gap-12">
            {/* Hero Statement & Primary Actions */}
            <div className="lg:col-span-6 flex flex-col justify-center">
              <h1 className="font-display text-[clamp(2.35rem,4vw,3.65rem)] font-semibold leading-[1.04] tracking-tight text-[var(--m3-on-surface)]">
                L&apos;archiveur WinRAR natif, taillé dans le sang et l&apos;obsidienne.
              </h1>

              <p className="mt-5 text-sm sm:text-base leading-relaxed text-[var(--m3-on-surface-variant)] max-w-[54ch]">
                BloodyRAR reprend les fonctions complètes de WinRAR et son menu contextuel principal
                Windows 11 dans une interface GPU au thème Dracula. Le moteur Blood 0.0.19 compile
                sans bloc <code className="font-mono text-xs text-[var(--m3-accent-text)]">unsafe</code>{' '}
                pour DirectX 12, Metal et Vulkan sur Windows, macOS et Linux en x86-64 et ARM64.
              </p>

              {/* Primary CTA + Direct Product Links */}
              <div className="mt-7 flex flex-wrap items-center gap-3">
                <a
                  href={RELEASES_URL}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-2 rounded-lg bg-[var(--m3-primary)] px-4 py-2.5 text-sm font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition whitespace-nowrap"
                >
                  <Download className="h-4 w-4" aria-hidden="true" />
                  Télécharger BloodyRAR 2.0 (Natif .exe / .deb / .rpm / .dmg)
                </a>
                <button
                  type="button"
                  onClick={onOpenManager}
                  className="inline-flex items-center rounded-lg border border-[var(--m3-outline-variant)] px-3.5 py-2.5 text-sm font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
                >
                  Ouvrir l&apos;archiveur
                </button>
                <button
                  type="button"
                  onClick={onDownloadWorkspaceZip}
                  className="inline-flex items-center px-1.5 py-2.5 text-sm font-medium text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)] m3-transition whitespace-nowrap"
                >
                  Sources Blood (.zip)
                </button>
              </div>

              {/* Install Command Switcher */}
              <div className="mt-8 rounded-xl border border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] p-4">
                <div className="flex flex-wrap items-center justify-between gap-2 pb-3 border-b border-[var(--m3-outline-variant)]/50">
                  <span className="text-xs font-medium text-[var(--m3-on-surface)]">
                    Installeurs natifs tous OS
                  </span>
                  <div
                    role="tablist"
                    aria-label="Commande d'installation par plateforme"
                    className="inline-flex items-center gap-1 rounded-lg bg-[var(--m3-surface-container)] p-0.5"
                  >
                    {(['windows', 'macos', 'linux'] as const).map((tabKey) => {
                      const active = installTab === tabKey;
                      return (
                        <button
                          key={tabKey}
                          type="button"
                          role="tab"
                          aria-selected={active}
                          onClick={() => setInstallTab(tabKey)}
                          className={`rounded-md px-2.5 py-1 text-xs font-medium m3-transition whitespace-nowrap ${
                            active
                              ? 'bg-[var(--m3-primary-container)] text-[var(--m3-on-primary-container)]'
                              : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                          }`}
                        >
                          {INSTALL_COMMANDS[tabKey].label}
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div className="mt-3 flex items-center gap-2">
                  <code className="flex-1 min-w-0 overflow-x-auto font-mono text-xs text-[var(--m3-on-surface)] whitespace-nowrap py-1">
                    {activeInstall.cmd}
                  </code>
                  <button
                    type="button"
                    onClick={() => copyText(activeInstall.cmd, setCopiedInstall)}
                    aria-label="Copier la commande d'installation"
                    className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--m3-outline-variant)] px-3 py-1.5 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap shrink-0"
                  >
                    {copiedInstall ? (
                      <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                    )}
                    {copiedInstall ? 'Copié' : 'Copier'}
                  </button>
                </div>
                <p className="mt-2 text-xs text-[var(--m3-on-surface-variant)]">
                  {activeInstall.note}
                </p>
              </div>
            </div>

            {/* Unobstructed 16:9 Obsidian & Crimson Lacquer Product Artwork */}
            <div className="lg:col-span-6 flex">
              <div className="relative w-full min-h-[280px] sm:min-h-[360px] lg:h-full overflow-hidden rounded-2xl border border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container)]">
                {!heroImgFailed ? (
                  <img
                    src={heroImageSrc}
                    alt="Trois volumes d'archives BloodyRAR en métal obsidienne reliés par un fermoir argent et rubis, posés sur un socle en basalte entouré d'une flaque de laque grenat"
                    width={1376}
                    height={768}
                    fetchPriority="high"
                    onError={() => setHeroImgFailed(true)}
                    className="h-full w-full object-cover"
                  />
                ) : (
                  <div className="flex h-full w-full flex-col items-center justify-center bg-[var(--m3-surface-container)] p-8 text-center">
                    <BloodyRarIcon size={64} />
                    <div className="mt-4 font-display text-lg font-semibold text-[var(--m3-on-surface)]">
                      BloodyRAR
                    </div>
                  </div>
                )}
              </div>
            </div>
          </div>

          {/* Grounded Proof Strip + Live Skin & Liquid Controls */}
          <div className="mt-10 flex flex-col gap-6 border-t border-[var(--m3-outline-variant)]/60 pt-7 lg:flex-row lg:items-end lg:justify-between">
            <div className="grid grid-cols-2 gap-6 sm:grid-cols-4 tabular-nums">
              <div>
                <div className="font-display text-2xl font-semibold text-[var(--m3-accent-text)]">
                  6 cibles
                </div>
                <div className="mt-1 text-xs text-[var(--m3-on-surface-variant)]">
                  Windows, macOS, Linux (x64 / ARM64)
                </div>
              </div>
              <div>
                <div className="font-display text-2xl font-semibold text-[var(--m3-on-surface)]">
                  11 / 11 tests
                </div>
                <div className="mt-1 text-xs text-[var(--m3-on-surface-variant)]">
                  ZIP, CRC32, Zip-Slip, Zstd, C-ABI
                </div>
              </div>
              <div>
                <div className="font-display text-2xl font-semibold text-[var(--m3-on-surface)]">
                  0 unsafe
                </div>
                <div className="mt-1 text-xs text-[var(--m3-on-surface-variant)]">
                  Effets typés Blood sans GC
                </div>
              </div>
              <div>
                <div className="font-display text-2xl font-semibold text-[var(--m3-on-surface)]">
                  3 GPU
                </div>
                <div className="mt-1 text-xs text-[var(--m3-on-surface-variant)]">
                  DirectX 12, Metal, Vulkan
                </div>
              </div>
            </div>

            {/* Live Skin & Liquid Controls adjacent to the interactive pool */}
            <div className="flex flex-wrap items-center gap-2 shrink-0">
              <div
                role="group"
                aria-label="Choisir le skin BloodyRAR"
                className="inline-flex items-center gap-1 rounded-lg border border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] p-1"
              >
                {SKIN_OPTIONS.map((opt) => {
                  const active = skin === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => onSelectSkin(opt.id)}
                      aria-pressed={active}
                      className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium m3-transition whitespace-nowrap ${
                        active
                          ? 'bg-[var(--m3-primary-container)] text-[var(--m3-on-primary-container)]'
                          : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                      }`}
                    >
                      <span
                        aria-hidden="true"
                        className="h-2.5 w-2.5 rounded-full border border-black/25 dark:border-white/25 shrink-0"
                        style={{ backgroundColor: opt.swatch }}
                      />
                      {opt.label}
                    </button>
                  );
                })}
              </div>

              <button
                type="button"
                onClick={onToggleLiquid}
                aria-pressed={liquidEnabled}
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
              >
                <Droplets className="h-3.5 w-3.5 text-[var(--m3-accent-text)]" aria-hidden="true" />
                {liquidEnabled ? 'Liquide actif' : 'Liquide figé'}
              </button>
            </div>
          </div>
        </div>

        {/* Interactive Viscous Crimson Lacquer Puddle Surface */}
        <div className="relative w-full">
          <BloodLiquidCanvas skin={skin} enabled={liquidEnabled} height={108} />
        </div>
      </section>

      {/* Capabilities Asymmetric Grid */}
      <section className="mx-auto max-w-[1200px] px-4 sm:px-8 py-14 lg:py-16">
        <h2 className="font-display text-2xl sm:text-3xl font-semibold tracking-tight text-[var(--m3-on-surface)] max-w-xl">
          Remplace WinRAR dès le premier clic droit.
        </h2>

        <div className="mt-8 grid grid-cols-1 gap-4 lg:grid-cols-3">
          {/* Primary Wide Capability: Context Menu */}
          <article className="lg:col-span-2 rounded-2xl border border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] p-6 flex flex-col justify-between gap-6">
            <div className="grid grid-cols-1 md:grid-cols-12 gap-6 items-center">
              <div className="md:col-span-7">
                <h3 className="font-display text-lg font-semibold text-[var(--m3-on-surface)]">
                  Menu contextuel principal
                </h3>
                <p className="mt-2 text-sm leading-relaxed text-[var(--m3-on-surface-variant)]">
                  Sur Windows 11, <code className="font-mono text-xs text-[var(--m3-accent-text)]">bloodyrar_shell.dll</code>{' '}
                  et le manifeste Sparse MSIX placent <strong>BloodyRAR &gt;</strong> juste
                  au-dessus de <em>Afficher d&apos;autres options</em>. Sur macOS et Linux, le même
                  sous-menu s&apos;intègre à Finder, Dolphin et Nautilus.
                </p>
                <button
                  type="button"
                  onClick={onOpenWin11Menu}
                  className="mt-4 inline-flex items-center text-xs font-semibold text-[var(--m3-accent-text)] hover:underline"
                >
                  Tester le simulateur de menu
                </button>
              </div>

              {/* Authentic Cascading Submenu Preview */}
              <div className="md:col-span-5 rounded-xl border border-[#3E3E3E] bg-[#242424] p-2 text-xs text-[#F3F3F3]">
                {[
                  'Ouvrir avec BloodyRAR',
                  'Extraire les fichiers...',
                  'Extraire vers "Calques Paysage 2X\\"',
                  'Extraire ici',
                ].map((label, idx) => (
                  <div
                    key={label}
                    className={`flex items-center gap-2.5 rounded-md px-2.5 py-1.5 ${
                      idx === 2 ? 'bg-[#383838] font-medium' : ''
                    }`}
                  >
                    <BloodyRarIcon size={14} className="shrink-0" />
                    <span className="truncate">{label}</span>
                  </div>
                ))}
              </div>
            </div>
          </article>

          {/* Blood Core */}
          <article className="rounded-2xl border border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] p-6 flex flex-col justify-between">
            <div>
              <h3 className="font-display text-lg font-semibold text-[var(--m3-on-surface)]">
                Moteur pur Blood
              </h3>
              <p className="mt-2 text-sm leading-relaxed text-[var(--m3-on-surface-variant)]">
                Bloque les traversées <code className="font-mono text-xs">..</code>, chemins UNC et
                noms réservés Windows avant écriture. Vérifie les sommes CRC32 IEEE 802.3 et
                compresse en Deflate, Gzip et Zstd via{' '}
                <code className="font-mono text-xs">std.compress</code>.
              </p>
            </div>
            <button
              type="button"
              onClick={() => onOpenBloodStudio('core/core.blood')}
              className="mt-5 inline-flex items-center text-xs font-semibold text-[var(--m3-accent-text)] hover:underline"
            >
              Lire core/core.blood
            </button>
          </article>

          {/* Dracula Skin & Fluid Shader */}
          <article className="rounded-2xl border border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] p-6 flex flex-col justify-between">
            <div>
              <h3 className="font-display text-lg font-semibold text-[var(--m3-on-surface)]">
                Skin Dracula et shader liquide
              </h3>
              <p className="mt-2 text-sm leading-relaxed text-[var(--m3-on-surface-variant)]">
                Surfaces obsidienne, laque grenat et ondulations visqueuses compilées via{' '}
                <code className="font-mono text-xs">pkg/ui</code> et{' '}
                <code className="font-mono text-xs">bloodyrar_fluid.wgsl</code> sur DirectX 12,
                Metal et Vulkan.
              </p>
            </div>
            <button
              type="button"
              onClick={() => onOpenBloodStudio('gui/shaders/bloodyrar_fluid.wgsl')}
              className="mt-5 inline-flex items-center text-xs font-semibold text-[var(--m3-accent-text)] hover:underline"
            >
              Inspecter le shader WGSL
            </button>
          </article>

          {/* WinRAR Tooling */}
          <article className="lg:col-span-2 rounded-2xl border border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface-container-low)] p-6 flex flex-col justify-between">
            <div>
              <h3 className="font-display text-lg font-semibold text-[var(--m3-on-surface)]">
                Outils complets de WinRAR
              </h3>
              <p className="mt-2 text-sm leading-relaxed text-[var(--m3-on-surface-variant)] max-w-2xl">
                Découpage en volumes (<code className="font-mono text-xs">.part01</code>), archives
                solides, chiffrement AES-256 avec masquage des noms, enregistrement de récupération,
                verrouillage d&apos;archive, test CRC32 et aperçu texte ou hexadécimal.
              </p>
            </div>
            <div className="mt-5 flex flex-wrap items-center gap-4 text-xs text-[var(--m3-on-surface-variant)]">
              <button
                type="button"
                onClick={onOpenManager}
                className="inline-flex items-center font-semibold text-[var(--m3-accent-text)] hover:underline"
              >
                Ouvrir le gestionnaire d&apos;archives
              </button>
              <span aria-hidden="true">/</span>
              <span>ZIP, RAR5, 7Z, TAR.ZST, TAR.GZ</span>
            </div>
          </article>
        </div>
      </section>

      {/* Platform Matrix + GitHub Pages Deployment */}
      <section className="border-t border-[var(--m3-outline-variant)]/60 bg-[var(--m3-surface-container-low)]/50">
        <div className="mx-auto max-w-[1200px] px-4 sm:px-8 py-14 lg:py-16">
          <div className="grid grid-cols-1 gap-8 lg:grid-cols-12 items-start">
            {/* Platform Matrix Table */}
            <div className="lg:col-span-7">
              <h2 className="font-display text-2xl font-semibold tracking-tight text-[var(--m3-on-surface)]">
                Six cibles compilées depuis le même code Blood.
              </h2>

              <div className="mt-6 overflow-x-auto rounded-2xl border border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface)]">
                <table className="w-full border-collapse text-left text-xs">
                  <thead>
                    <tr className="border-b border-[var(--m3-outline-variant)]/60 text-[var(--m3-on-surface-variant)]">
                      <th scope="col" className="py-3 px-4 font-medium">Plateforme</th>
                      <th scope="col" className="py-3 px-4 font-medium">Cible Blood</th>
                      <th scope="col" className="py-3 px-4 font-medium">GPU</th>
                      <th scope="col" className="py-3 px-4 font-medium hidden sm:table-cell">Menu système</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[var(--m3-outline-variant)]/40">
                    {PLATFORM_MATRIX.map((row) => (
                      <tr key={row.triple}>
                        <td className="py-3 px-4 font-medium text-[var(--m3-on-surface)]">
                          {row.platform}
                        </td>
                        <td className="py-3 px-4 font-mono text-[var(--m3-accent-text)] whitespace-nowrap">
                          {row.triple}
                        </td>
                        <td className="py-3 px-4 text-[var(--m3-on-surface-variant)] whitespace-nowrap">
                          {row.gpu}
                        </td>
                        <td className="py-3 px-4 text-[var(--m3-on-surface-variant)] hidden sm:table-cell">
                          {row.shell}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>

            {/* GitHub Pages Deployment */}
            <div className="lg:col-span-5 rounded-2xl border border-[var(--m3-outline-variant)]/70 bg-[var(--m3-surface)] p-6">
              <h3 className="font-display text-xl font-semibold text-[var(--m3-on-surface)]">
                Publier cette page sur GitHub Pages
              </h3>
              <p className="mt-2 text-xs leading-relaxed text-[var(--m3-on-surface-variant)]">
                L&apos;archive <code className="font-mono">BloodyRAR-blood-0.0.19.zip</code> contient
                la page statique <code className="font-mono">docs/index.html</code> avec sa flaque
                interactive et le workflow <code className="font-mono">.github/workflows/pages.yml</code>.
              </p>

              <div className="mt-4 rounded-xl border border-[var(--m3-outline-variant)]/60 bg-[var(--m3-surface-container-low)] p-3">
                <div className="flex items-center justify-between gap-2 mb-2">
                  <span className="font-mono text-[11px] text-[var(--m3-on-surface-variant)]">
                    git push
                  </span>
                  <button
                    type="button"
                    onClick={() => copyText(PUBLISH_PAGES_CMD, setCopiedPublish)}
                    className="inline-flex items-center gap-1 text-xs font-medium text-[var(--m3-accent-text)] hover:underline"
                  >
                    {copiedPublish ? (
                      <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                    )}
                    {copiedPublish ? 'Copié' : 'Copier'}
                  </button>
                </div>
                <pre className="overflow-x-auto font-mono text-xs leading-relaxed text-[var(--m3-on-surface)]">
                  {PUBLISH_PAGES_CMD}
                </pre>
              </div>

              <div className="mt-5 flex flex-wrap items-center gap-3">
                <button
                  type="button"
                  onClick={onDownloadWorkspaceZip}
                  className="inline-flex items-center gap-2 rounded-lg bg-[var(--m3-primary)] px-4 py-2.5 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition whitespace-nowrap"
                >
                  <Download className="h-3.5 w-3.5" aria-hidden="true" />
                  Exporter le dépôt (.zip)
                </button>
                <button
                  type="button"
                  onClick={() => onOpenBloodStudio('.github/workflows/pages.yml')}
                  className="inline-flex items-center rounded-lg border border-[var(--m3-outline-variant)] px-3.5 py-2.5 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
                >
                  Voir pages.yml
                </button>
              </div>
            </div>
          </div>
        </div>
      </section>

      {/* Quiet Editorial Footer */}
      <footer className="border-t border-[var(--m3-outline-variant)]/60 bg-[var(--m3-surface)]">
        <div className="mx-auto max-w-[1200px] px-4 sm:px-8 py-6 flex flex-wrap items-center justify-between gap-4 text-xs text-[var(--m3-on-surface-variant)]">
          <div className="inline-flex items-center gap-2 font-display font-semibold text-[var(--m3-on-surface)]">
            <BloodyRarIcon size={18} />
            <span>BloodyRAR</span>
            <span className="font-sans font-normal text-[var(--m3-on-surface-variant)]">
              (Blood 0.0.19, licence MIT)
            </span>
          </div>
          <div className="flex flex-wrap items-center gap-5">
            <button
              type="button"
              onClick={onOpenManager}
              className="hover:text-[var(--m3-on-surface)] m3-transition"
            >
              Archives
            </button>
            <button
              type="button"
              onClick={onOpenWin11Menu}
              className="hover:text-[var(--m3-on-surface)] m3-transition"
            >
              Menu Windows 11
            </button>
            <button
              type="button"
              onClick={() => onOpenBloodStudio('docs/index.html')}
              className="hover:text-[var(--m3-on-surface)] m3-transition"
            >
              docs/index.html
            </button>
            <a
              href={REPO_URL}
              target="_blank"
              rel="noreferrer"
              className="hover:text-[var(--m3-on-surface)] m3-transition"
            >
              GitHub
            </a>
            <a
              href={`${REPO_URL}/releases`}
              target="_blank"
              rel="noreferrer"
              className="hover:text-[var(--m3-on-surface)] m3-transition"
            >
              Releases
            </a>
          </div>
        </div>
      </footer>
    </div>
  );
}
