import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');
const bloodDir = path.join(rootDir, 'bloodyrar-blood');
const outFile = path.join(rootDir, 'src/data/bloodWorkspaceSources.ts');

const METADATA = [
  {
    path: '.github/workflows/pages.yml',
    pkg: 'github_pages',
    summary: 'Workflow GitHub Actions déployant automatiquement docs/ sur GitHub Pages.',
  },
  {
    path: 'cli/main.blood',
    pkg: 'bloodyrar_cli',
    summary: 'Point d’entrée CLI (--version, --menu, --test, --crc32, --sanitize) et dispatch système.',
  },
  {
    path: 'cli/package.blood',
    pkg: 'bloodyrar_cli',
    summary: 'Manifeste du binaire CLI bloodyrar_cli.',
  },
  {
    path: 'core/core_tests.blood',
    pkg: 'bloodyrar_core',
    summary: 'Suite de tests unitaires Blood VM pour bloodyrar_core (CRC32, Zip-Slip, Deflate/Gzip/Zstd).',
  },
  {
    path: 'core/core.blood',
    pkg: 'bloodyrar_core',
    summary: 'Moteur d’archivage pur Blood : CRC32 IEEE 802.3, Deflate/Gzip/Zstd, Zip-Slip Guard et effet ArchiveStore.',
  },
  {
    path: 'core/zip_archive.blood',
    pkg: 'bloodyrar_core',
    summary: 'Encodeur et décodeur ZIP standard pur Blood (Deflate/Store, Central Directory, Zip-Slip + CRC32).',
  },
  {
    path: 'core/package.blood',
    pkg: 'bloodyrar_core',
    summary: 'Manifeste du package bloodyrar_core (CRC32, std.compress, Zip-Slip Guard).',
  },
  {
    path: 'docs/index.html',
    pkg: 'github_pages',
    summary: 'Page GitHub Pages autonome (thème Dracula avec logo et simulation liquide interactive).',
  },
  {
    path: 'gui/main.blood',
    pkg: 'bloodyrar_gui',
    summary: 'Application graphique GPU BloodyRAR (skin Dracula, gestionnaire d’archives et boîte d’extraction).',
  },
  {
    path: 'gui/material3.blood',
    pkg: 'bloodyrar_gui',
    summary: 'Tokens de surfaces tonales Dracula / Obsidienne / Parchemin pour le rendu GPU Blood.',
  },
  {
    path: 'gui/package.blood',
    pkg: 'bloodyrar_gui',
    summary: 'Manifeste du package bloodyrar_gui (rendu GPU pkg/ui + pkg/shader).',
  },
  {
    path: 'gui/shaders/bloodyrar_fluid.wgsl',
    pkg: 'bloodyrar_gui',
    summary: 'Shader WGSL de surface tonale Dracula et d’ondes liquides cramoisies (DX12, Metal, Vulkan).',
  },
  {
    path: 'packaging/linux/bloodyrar-servicemenu.desktop',
    pkg: 'packaging',
    summary: 'ServiceMenu KDE Dolphin / Nautilus pour Linux x86-64 et ARM64.',
  },
  {
    path: 'packaging/macos/FinderSyncInfo.plist',
    pkg: 'packaging',
    summary: 'Descripteur Finder Sync Extension (.appex) pour macOS Apple Silicon et Intel.',
  },
  {
    path: 'packaging/windows/AppxManifest.xml',
    pkg: 'packaging',
    summary: 'Manifeste Sparse MSIX enregistrant BloodyRAR dans le menu principal Windows 11.',
  },
  {
    path: 'packaging/windows/bloodyrar.rc',
    pkg: 'packaging',
    summary: 'Script de ressources Win32 embarquant l’icône .ico Nano Banana et VERSIONINFO dans bloodyrar-win-x64.exe.',
  },
  {
    path: 'README.md',
    pkg: 'workspace',
    summary: 'Guide d’installation, architecture Blood 0.0.19 et compilation multiplateforme x86-64 / ARM64.',
  },
  {
    path: 'scripts/build-all-targets.sh',
    pkg: 'packaging',
    summary: 'Script de vérification, lint, tests VM et compilation Blood (CLI + cdylib).',
  },
  {
    path: 'scripts/install-linux.sh',
    pkg: 'packaging',
    summary: 'Installeur autonome Linux x64/ARM64 (binaire Blood, icône, Dolphin ServiceMenu et Nautilus).',
  },
  {
    path: 'scripts/install-macos.command',
    pkg: 'packaging',
    summary: 'Installeur universel macOS ARM64/x64 assemblant le binaire natif Mach-O via Apple Clang.',
  },
  {
    path: 'scripts/install-windows.ps1',
    pkg: 'packaging',
    summary: 'Installeur PowerShell Windows x64 sans UAC (CLI Blood, PATH utilisateur et menu Explorer).',
  },
  {
    path: 'scripts/install-win11-shell.ps1',
    pkg: 'packaging',
    summary: 'Script PowerShell compilant et enregistrant le menu Windows 11 (x64 et ARM64).',
  },
  {
    path: 'shell/package.blood',
    pkg: 'bloodyrar_shell',
    summary: 'Manifeste du package bloodyrar_shell avec exports C-ABI cdylib (Windows 11, macOS, Linux).',
  },
  {
    path: 'shell/win11_shell_tests.blood',
    pkg: 'bloodyrar_shell',
    summary: 'Tests unitaires Blood VM du menu contextuel multi-OS et des exports C-ABI.',
  },
  {
    path: 'shell/win11_shell.blood',
    pkg: 'bloodyrar_shell',
    summary: 'Menu contextuel BloodyRAR en cascade et exports @export C-ABI pour cdylib.',
  },
  {
    path: 'workspace.blood',
    pkg: 'workspace',
    summary: 'Manifeste du workspace Blood regroupant core, shell et cli.',
  },
];

const entries = METADATA.map((item) => {
  const fullPath = path.join(bloodDir, item.path);
  const content = fs.readFileSync(fullPath, 'utf8').replace(/\r\n/g, '\n');
  return {
    path: item.path,
    pkg: item.pkg,
    summary: item.summary,
    content,
  };
});

const output = `export interface BloodSourceFile {
  path: string;
  pkg:
    | "workspace"
    | "bloodyrar_core"
    | "bloodyrar_gui"
    | "bloodyrar_shell"
    | "bloodyrar_cli"
    | "github_pages"
    | "packaging";
  summary: string;
  content: string;
}

export const BLOOD_COMPILER_VERSION = "0.0.19";

export const BLOOD_WORKSPACE_FILES: BloodSourceFile[] = ${JSON.stringify(entries, null, 2)};
`;

fs.writeFileSync(outFile, output, 'utf8');
console.log(`Synced ${entries.length} Blood workspace files into src/data/bloodWorkspaceSources.ts`);
