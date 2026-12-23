import { useEffect, useState } from 'react';
import {
  Scissors,
  Copy,
  Type,
  Share2,
  Trash2,
  ChevronRight,
  Folder,
  Film,
  FileCode,
  FileImage,
  FolderOutput,
  Star,
  FileArchive,
  Terminal,
  Wrench,
  Cloud,
  HardDrive,
  ExternalLink,
  MoreHorizontal,
} from 'lucide-react';
import { ExplorerFileItem } from '../data/sampleArchives';
import { TargetOs, ContextMenuItem, buildContextMenuItems } from '../utils/archiveEngine';
import { BloodyRarIcon } from './BloodyRarIcon';

interface Win11ContextMenuViewProps {
  items: ExplorerFileItem[];
  onTriggerShellAction: (
    item: ExplorerFileItem,
    action: ContextMenuItem['action'],
    os: TargetOs
  ) => void;
  lastShellNotice: string | null;
}

const SHELL_OS_META: Record<
  TargetOs,
  {
    label: string;
    shortLabel: string;
    heading: string;
    subtitle: string;
    breadcrumbs: [string, string, string];
    separator: '\\' | '/';
    openButtonLabel: string;
  }
> = {
  windows: {
    label: 'Windows 11 (x64 / ARM64)',
    shortLabel: 'Windows 11',
    heading: 'Menu contextuel Windows 11',
    subtitle:
      'Clic droit sur une archive ou un dossier pour afficher BloodyRAR au premier niveau, juste au-dessus de Afficher d’autres options.',
    breadcrumbs: ['Ce PC', 'Disque local (D:)', 'Projets Studio'],
    separator: '\\',
    openButtonLabel: 'Ouvrir le menu',
  },
  macos: {
    label: 'macOS Finder (ARM64 / Intel)',
    shortLabel: 'macOS',
    heading: 'Menu contextuel Finder macOS',
    subtitle:
      'Extension Finder Sync (.appex) pour Apple Silicon et Intel exposant le sous-menu BloodyRAR avec chemins POSIX.',
    breadcrumbs: ['Macintosh HD', 'Users / studio', 'Projets Studio'],
    separator: '/',
    openButtonLabel: 'Ouvrir le menu Finder',
  },
  linux: {
    label: 'Linux Dolphin / Nautilus (x64 / ARM64)',
    shortLabel: 'Linux',
    heading: 'Menu contextuel Linux',
    subtitle: 'ServiceMenu .desktop pour KDE Dolphin et Nautilus sur Linux x86-64 et ARM64.',
    breadcrumbs: ['/', 'home / studio', 'Projets Studio'],
    separator: '/',
    openButtonLabel: 'Ouvrir le menu Linux',
  },
};

function ExplorerRowIcon({ kind }: { kind: ExplorerFileItem['iconKind'] }) {
  switch (kind) {
    case 'archive':
      return <BloodyRarIcon size={18} className="shrink-0" />;
    case 'folder':
      return <Folder className="h-[18px] w-[18px] text-[#E6B84C] fill-[#E6B84C]/80 shrink-0" aria-hidden="true" />;
    case 'video':
      return <Film className="h-[18px] w-[18px] text-[#EA732E] shrink-0" aria-hidden="true" />;
    case 'psd':
      return <FileImage className="h-[18px] w-[18px] text-[#31A8FF] shrink-0" aria-hidden="true" />;
    default:
      return <FileCode className="h-[18px] w-[18px] text-[#D1D5DB] shrink-0" aria-hidden="true" />;
  }
}

export function Win11ContextMenuView({
  items,
  onTriggerShellAction,
  lastShellNotice,
}: Win11ContextMenuViewProps) {
  const [targetOs, setTargetOs] = useState<TargetOs>('windows');
  const [selectedId, setSelectedId] = useState<string>(items[0]?.id ?? 'exp-calques-zip');
  const [menuTargetId, setMenuTargetId] = useState<string | null>(items[0]?.id ?? 'exp-calques-zip');
  const [submenuOpen, setSubmenuOpen] = useState<boolean>(true);

  useEffect(() => {
    if (!menuTargetId) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setMenuTargetId(null);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [menuTargetId]);

  const osMeta = SHELL_OS_META[targetOs];
  const menuTarget = items.find((i) => i.id === menuTargetId) ?? null;
  const menuEntries = menuTarget
    ? buildContextMenuItems(menuTarget.name, menuTarget.isDir, osMeta.separator)
    : [];

  const openContextMenuFor = (item: ExplorerFileItem) => {
    setSelectedId(item.id);
    setMenuTargetId(item.id);
    setSubmenuOpen(true);
  };

  return (
    <div className="flex flex-1 flex-col bg-[var(--m3-surface)] p-4 sm:p-6 gap-4 overflow-y-auto">
      {/* Header Controls */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="max-w-2xl">
          <h1 className="font-display text-xl font-semibold text-[var(--m3-on-surface)]">
            {osMeta.heading}
          </h1>
          <p className="mt-1 text-xs text-[var(--m3-on-surface-variant)] leading-relaxed">
            {osMeta.subtitle}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div
            role="tablist"
            aria-label="Système d'exploitation du menu contextuel"
            className="inline-flex items-center rounded-lg border border-[var(--m3-outline-variant)]/80 bg-[var(--m3-surface-container)] p-0.5"
          >
            {(['windows', 'macos', 'linux'] as const).map((osKey) => {
              const active = targetOs === osKey;
              return (
                <button
                  key={osKey}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => {
                    setTargetOs(osKey);
                    if (!menuTargetId) {
                      setMenuTargetId(selectedId);
                      setSubmenuOpen(true);
                    }
                  }}
                  className={`rounded-md px-3 py-1.5 text-xs font-medium m3-transition whitespace-nowrap ${
                    active
                      ? 'bg-[var(--m3-primary-container)] text-[var(--m3-on-primary-container)]'
                      : 'text-[var(--m3-on-surface-variant)] hover:text-[var(--m3-on-surface)]'
                  }`}
                >
                  {SHELL_OS_META[osKey].shortLabel}
                </button>
              );
            })}
          </div>
          <button
            type="button"
            onClick={() => {
              const target = items.find((i) => i.id === selectedId) ?? items[0];
              if (target) openContextMenuFor(target);
            }}
            className="inline-flex h-8 items-center rounded-lg bg-[var(--m3-primary)] px-3.5 text-xs font-semibold text-[var(--m3-on-primary)] hover:opacity-90 m3-transition whitespace-nowrap"
          >
            {osMeta.openButtonLabel}
          </button>
          {menuTarget && (
            <button
              type="button"
              onClick={() => setMenuTargetId(null)}
              className="inline-flex h-8 items-center rounded-lg border border-[var(--m3-outline-variant)] px-3 text-xs font-medium text-[var(--m3-on-surface)] hover:bg-[var(--m3-surface-container-high)] m3-transition whitespace-nowrap"
            >
              Fermer le menu
            </button>
          )}
        </div>
      </div>

      {lastShellNotice && (
        <div
          role="status"
          className="rounded-xl border border-[var(--m3-outline-variant)] bg-[var(--m3-surface-container)] px-4 py-2.5 text-xs text-[var(--m3-on-surface)]"
        >
          {lastShellNotice}
        </div>
      )}

      {/* Windows 11 Dark File Explorer Canvas */}
      <div
        className="relative min-h-[600px] rounded-xl border border-[#34363D] bg-[#191919] text-[#F3F3F3] overflow-visible"
        onClick={() => {
          if (menuTargetId) setMenuTargetId(null);
        }}
      >
        {/* Explorer Top Path Bar */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#2D2D2D] bg-[#202020] px-4 py-2.5 rounded-t-xl text-xs">
          <div className="flex items-center gap-2 text-[#D4D4D4] font-mono">
            <span>{osMeta.breadcrumbs[0]}</span>
            <ChevronRight className="h-3.5 w-3.5 opacity-60" aria-hidden="true" />
            <span>{osMeta.breadcrumbs[1]}</span>
            <ChevronRight className="h-3.5 w-3.5 opacity-60" aria-hidden="true" />
            <span className="text-white font-medium">{osMeta.breadcrumbs[2]}</span>
          </div>
          <span className="text-xs text-[#A4A4A4]">{osMeta.label}</span>
        </div>

        {/* Explorer Columns Table */}
        <div className="overflow-x-auto">
          <table className="w-full border-collapse text-left text-[13px]">
            <thead>
              <tr className="border-b border-[#2D2D2D] text-xs text-[#A8A8A8]">
                <th scope="col" className="py-2.5 pl-4 pr-3 font-normal w-[38%]">Nom</th>
                <th scope="col" className="py-2.5 px-3 font-normal w-[22%]">Modifié le</th>
                <th scope="col" className="py-2.5 px-3 font-normal w-[22%]">Type</th>
                <th scope="col" className="py-2.5 px-3 font-normal text-right w-[12%]">Taille</th>
                <th scope="col" className="py-2.5 pl-2 pr-4 font-normal text-right w-[6%]">
                  <span className="sr-only">Menu</span>
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#232323]">
              {items.map((item) => {
                const isSelected = selectedId === item.id;
                return (
                  <tr
                    key={item.id}
                    onClick={(e) => {
                      e.stopPropagation();
                      setSelectedId(item.id);
                    }}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      openContextMenuFor(item);
                    }}
                    className={`cursor-default select-none ${
                      isSelected ? 'bg-[#333333]' : 'hover:bg-[#262626]'
                    }`}
                  >
                    <td className="py-2 pl-4 pr-3">
                      <div className="flex items-center gap-2.5">
                        <ExplorerRowIcon kind={item.iconKind} />
                        <span className="truncate font-normal text-[#F3F3F3]">{item.name}</span>
                      </div>
                    </td>
                    <td className="py-2 px-3 font-mono text-xs tabular-nums text-[#BDBDBD]">
                      {item.modified}
                    </td>
                    <td className="py-2 px-3 text-xs text-[#BDBDBD]">{item.typeLabel}</td>
                    <td className="py-2 px-3 text-right font-mono text-xs tabular-nums text-[#BDBDBD]">
                      {item.sizeLabel}
                    </td>
                    <td className="py-2 pl-2 pr-4 text-right">
                      <button
                        type="button"
                        aria-label={`Menu contextuel pour ${item.name}`}
                        onClick={(e) => {
                          e.stopPropagation();
                          openContextMenuFor(item);
                        }}
                        className="inline-flex h-7 w-7 items-center justify-center rounded-md text-[#C4C4C4] hover:bg-[#3E3E3E] hover:text-white"
                      >
                        <MoreHorizontal className="h-4 w-4" aria-hidden="true" />
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>

        {/* Authentic Windows 11 Modern Context Menu Popup */}
        {menuTarget && (
          <div
            onClick={(e) => e.stopPropagation()}
            className="absolute left-4 sm:left-20 top-14 z-30 flex flex-col lg:flex-row items-start gap-1"
          >
            {/* Primary Windows 11 Context Menu Card */}
            <div
              role="menu"
              aria-label={`Menu contextuel pour ${menuTarget.name}`}
              className="w-[332px] sm:w-[348px] rounded-[10px] border border-[#444444] bg-[#2B2B2B]/98 p-1.5 text-[13px] text-[#F5F5F5] shadow-[0_18px_40px_rgba(0,0,0,0.62)]"
            >
              {/* Top Quick Actions Strip (Couper / Copier / Renommer / Partager / Supprimer) */}
              <div className="grid grid-cols-5 gap-0.5 border-b border-[#3D3D3D] pb-1.5 mb-1">
                {[
                  { icon: Scissors, label: 'Couper' },
                  { icon: Copy, label: 'Copier' },
                  { icon: Type, label: 'Renommer' },
                  { icon: Share2, label: 'Partager' },
                  { icon: Trash2, label: 'Supprimer' },
                ].map(({ icon: Icon, label }) => (
                  <button
                    key={label}
                    type="button"
                    onClick={() => setMenuTargetId(null)}
                    className="flex flex-col items-center justify-center gap-1 rounded-[6px] py-1.5 text-[11px] text-[#E6E6E6] hover:bg-[#3A3A3A]"
                  >
                    <Icon className="h-4 w-4 text-[#D0D0D0]" aria-hidden="true" />
                    <span>{label}</span>
                  </button>
                ))}
              </div>

              {/* Standard Explorer Entries */}
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  onTriggerShellAction(
                    menuTarget,
                    menuTarget.iconKind === 'archive' ? 'open' : 'add_dialog',
                    targetOs
                  );
                  setMenuTargetId(null);
                }}
                className="flex w-full items-center justify-between rounded-[6px] px-2.5 py-1.5 text-left hover:bg-[#3A3A3A] whitespace-nowrap"
              >
                <span className="flex items-center gap-3">
                  {menuTarget.iconKind === 'archive' ? (
                    <BloodyRarIcon size={16} />
                  ) : (
                    <Folder className="h-4 w-4 text-[#E6B84C]" aria-hidden="true" />
                  )}
                  <span>Ouvrir</span>
                </span>
                <span className="text-[11px] text-[#A4A4A4]">Entrée</span>
              </button>

              {!menuTarget.isDir && (
                <div className="flex w-full items-center justify-between rounded-[6px] px-2.5 py-1.5 text-[#E8E8E8] whitespace-nowrap">
                  <span className="flex items-center gap-3">
                    <ExternalLink className="h-4 w-4 text-[#7CC3FF]" aria-hidden="true" />
                    <span>Ouvrir avec</span>
                  </span>
                  <ChevronRight className="h-3.5 w-3.5 text-[#A4A4A4]" aria-hidden="true" />
                </div>
              )}

              {menuTarget.iconKind === 'archive' && (
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    onTriggerShellAction(menuTarget, 'extract_dialog', targetOs);
                    setMenuTargetId(null);
                  }}
                  className="flex w-full items-center gap-3 rounded-[6px] px-2.5 py-1.5 text-left hover:bg-[#3A3A3A] whitespace-nowrap"
                >
                  <FolderOutput className="h-4 w-4 text-[#7CC3FF]" aria-hidden="true" />
                  <span>Extraire tout...</span>
                </button>
              )}

              <div className="flex w-full items-center gap-3 rounded-[6px] px-2.5 py-1.5 text-[#E8E8E8] whitespace-nowrap">
                <Star className="h-4 w-4 text-[#7CC3FF]" aria-hidden="true" />
                <span>Ajouter aux Favoris</span>
              </div>

              <div className="flex w-full items-center justify-between rounded-[6px] px-2.5 py-1.5 text-[#E8E8E8] whitespace-nowrap">
                <span className="flex items-center gap-3">
                  <FileArchive className="h-4 w-4 text-[#7CC3FF]" aria-hidden="true" />
                  <span>Compresser vers...</span>
                </span>
                <ChevronRight className="h-3.5 w-3.5 text-[#A4A4A4]" aria-hidden="true" />
              </div>

              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  const prefix =
                    targetOs === 'windows'
                      ? 'D:\\Projets Studio\\'
                      : targetOs === 'macos'
                        ? '/Users/studio/Projets Studio/'
                        : '/home/studio/Projets Studio/';
                  void navigator.clipboard?.writeText(`${prefix}${menuTarget.name}`).catch(() => {});
                  setMenuTargetId(null);
                }}
                className="flex w-full items-center justify-between gap-3 rounded-[6px] px-2.5 py-1.5 text-left text-[#E8E8E8] hover:bg-[#3A3A3A] whitespace-nowrap"
              >
                <span className="flex items-center gap-3">
                  <Terminal className="h-4 w-4 text-[#7CC3FF] shrink-0" aria-hidden="true" />
                  <span>Copier en tant que chemin d&apos;accès</span>
                </span>
                <span className="text-[11px] text-[#A4A4A4]">Ctrl+Maj+C</span>
              </button>

              <div className="flex w-full items-center justify-between rounded-[6px] px-2.5 py-1.5 text-[#E8E8E8] whitespace-nowrap">
                <span className="flex items-center gap-3">
                  <Wrench className="h-4 w-4 text-[#C4C4C4]" aria-hidden="true" />
                  <span>Propriétés</span>
                </span>
                <span className="text-[11px] text-[#A4A4A4]">Alt+Entrée</span>
              </div>

              <div className="my-1 border-t border-[#3D3D3D]" />

              {/* Modern Win11 Shell Extensions (Notepad++, OneDrive, TeraCopy, BloodyRAR >) */}
              <div className="flex w-full items-center gap-3 rounded-[6px] px-2.5 py-1.5 text-[#D8D8D8] whitespace-nowrap">
                <FileCode className="h-4 w-4 text-[#9BE15D]" aria-hidden="true" />
                <span>Éditer avec Notepad++</span>
              </div>

              <div className="flex w-full items-center justify-between rounded-[6px] px-2.5 py-1.5 text-[#D8D8D8] whitespace-nowrap">
                <span className="flex items-center gap-3">
                  <Cloud className="h-4 w-4 text-[#28A8EA]" aria-hidden="true" />
                  <span>OneDrive</span>
                </span>
                <ChevronRight className="h-3.5 w-3.5 text-[#A4A4A4]" aria-hidden="true" />
              </div>

              <div className="flex w-full items-center gap-3 rounded-[6px] px-2.5 py-1.5 text-[#D8D8D8] whitespace-nowrap">
                <HardDrive className="h-4 w-4 text-[#A4A4A4]" aria-hidden="true" />
                <span>TeraCopy...</span>
              </div>

              {/* BLOODYRAR TOP-LEVEL ENTRY + Cascading Submenu */}
              <div className="relative">
                <button
                  type="button"
                  role="menuitem"
                  aria-haspopup="menu"
                  aria-expanded={submenuOpen}
                  onMouseEnter={() => setSubmenuOpen(true)}
                  onClick={() => setSubmenuOpen((prev) => !prev)}
                  className={`flex w-full items-center justify-between rounded-[6px] px-2.5 py-1.5 text-left font-medium whitespace-nowrap ${
                    submenuOpen ? 'bg-[#3D3D3D] text-white' : 'hover:bg-[#3A3A3A] text-white'
                  }`}
                >
                  <span className="flex items-center gap-3">
                    <BloodyRarIcon size={16} />
                    <span>BloodyRAR</span>
                  </span>
                  <ChevronRight className="h-3.5 w-3.5 text-[#D0D0D0]" aria-hidden="true" />
                </button>

                {submenuOpen && (
                  <div
                    role="menu"
                    aria-label="Sous-menu BloodyRAR"
                    className="mt-1 lg:mt-0 lg:absolute lg:left-full lg:top-0 lg:ml-2 w-full lg:w-[296px] rounded-[10px] border border-[#444444] bg-[#2B2B2B]/98 p-1.5 text-[13px] text-[#F5F5F5] shadow-[0_18px_40px_rgba(0,0,0,0.65)] z-40"
                  >
                    {menuEntries.map((sub) => (
                      <button
                        key={sub.id}
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          onTriggerShellAction(menuTarget, sub.action, targetOs);
                          setMenuTargetId(null);
                        }}
                        className="flex w-full items-center gap-3 rounded-[6px] px-2.5 py-2 text-left text-[#F5F5F5] hover:bg-[#3F3F3F] m3-transition whitespace-nowrap"
                      >
                        <BloodyRarIcon size={16} className="shrink-0" />
                        <span className="truncate">{sub.label}</span>
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div className="my-1 border-t border-[#3D3D3D]" />

              <div className="flex w-full items-center gap-3 rounded-[6px] px-2.5 py-1.5 text-[#C8C8C8] whitespace-nowrap">
                <ExternalLink className="h-4 w-4 text-[#7CC3FF]" aria-hidden="true" />
                <span>Afficher d&apos;autres options</span>
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
