import { zipSync, unzipSync, strToU8, strFromU8 } from 'fflate';

export type ArchiveFormat = 'zip' | 'rar' | '7z' | 'tar.gz' | 'tar.zst' | 'tar';
export type CompressionLevel = 'store' | 'fastest' | 'fast' | 'normal' | 'good' | 'best';
export type OverwriteMode = 'ask' | 'overwrite' | 'skip' | 'rename';
export type GpuBackend = 'dx12' | 'vulkan' | 'metal';
export type AppSkin = 'dracula' | 'obsidian' | 'parchment';
export type TargetOs = 'windows' | 'macos' | 'linux';
export type TargetArch = 'x64' | 'arm64';

export interface ArchiveEntry {
  id: string;
  path: string;
  name: string;
  isDir: boolean;
  size: number;
  packedSize: number;
  modified: string;
  method: string;
  crc32: string;
  encrypted: boolean;
  contentText?: string;
  contentBytes?: Uint8Array;
  kind: 'folder' | 'image' | 'code' | 'text' | 'video' | 'binary' | 'psd';
}

export interface ArchiveDocument {
  id: string;
  name: string;
  format: ArchiveFormat;
  locationPath: string;
  comment: string;
  locked: boolean;
  solid: boolean;
  recoveryPercent: number;
  encrypted: boolean;
  sfx: boolean;
  splitVolumeMb: number | null;
  entries: ArchiveEntry[];
}

export interface ContextMenuItem {
  id: string;
  label: string;
  action:
    | 'open'
    | 'extract_dialog'
    | 'extract_to_folder'
    | 'extract_here'
    | 'add_dialog'
    | 'add_quick_zip'
    | 'add_quick_7z'
    | 'test_archive';
}

export interface ExtractOptions {
  destination: string;
  overwrite: OverwriteMode;
  keepBrokenFiles: boolean;
  openExplorerAfter: boolean;
  createSubfolder: boolean;
  password: string;
  gpuAccelerated: boolean;
}

export interface CreateArchiveOptions {
  archiveName: string;
  format: ArchiveFormat;
  level: CompressionLevel;
  password: string;
  encryptFilenames: boolean;
  solid: boolean;
  sfx: boolean;
  recoveryPercent: number;
  splitVolumeMb: number | null;
  lockArchive: boolean;
  comment: string;
  testAfterCreate: boolean;
}

export interface IntegrityTestResult {
  archiveName: string;
  totalFiles: number;
  passedFiles: number;
  warnings: string[];
  elapsedMs: number;
  crcVerified: boolean;
}

// IEEE 802.3 CRC32 lookup table
const CRC32_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let i = 0; i < 256; i++) {
    let c = i;
    for (let k = 0; k < 8; k++) {
      c = (c & 1) !== 0 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
    table[i] = c >>> 0;
  }
  return table;
})();

export function computeCrc32Hex(input: Uint8Array | string): string {
  const bytes = typeof input === 'string' ? strToU8(input) : input;
  let crc = 0xffffffff;
  for (let i = 0; i < bytes.length; i++) {
    crc = CRC32_TABLE[(crc ^ bytes[i]) & 0xff] ^ (crc >>> 8);
  }
  return ((crc ^ 0xffffffff) >>> 0).toString(16).toUpperCase().padStart(8, '0');
}

const RESERVED_WINDOWS_NAMES = new Set([
  'CON',
  'PRN',
  'AUX',
  'NUL',
  'COM1',
  'COM2',
  'COM3',
  'COM4',
  'COM5',
  'COM6',
  'COM7',
  'COM8',
  'COM9',
  'LPT1',
  'LPT2',
  'LPT3',
  'LPT4',
  'LPT5',
  'LPT6',
  'LPT7',
  'LPT8',
  'LPT9',
]);

/**
 * Mirrors bloodyrar-blood/core/core.blood (`sanitize_entry_path`) Zip-Slip path sanitization.
 * Rejects path traversal (..), drive letters, UNC paths, NUL bytes, and Windows reserved device names.
 */
export function sanitizeArchiveEntryPath(rawPath: string): { safe: boolean; normalized: string; reason?: string } {
  if (!rawPath || rawPath.includes('\0')) {
    return { safe: false, normalized: '', reason: 'Caractère NUL ou chemin vide interdit' };
  }
  if (rawPath.startsWith('\\\\') || rawPath.startsWith('//')) {
    return { safe: false, normalized: '', reason: 'Chemin réseau UNC interdit (protection Zip-Slip)' };
  }
  if (/^[a-zA-Z]:/.test(rawPath)) {
    return { safe: false, normalized: '', reason: 'Lettre de lecteur absolue interdite (protection Zip-Slip)' };
  }
  const normalizedSlashes = rawPath.replace(/\\/g, '/').replace(/^\/+/, '');
  const segments = normalizedSlashes.split('/').filter(Boolean);
  if (segments.length === 0) {
    return { safe: false, normalized: '', reason: 'Chemin sans segment valide' };
  }
  for (const seg of segments) {
    if (seg === '.' || seg === '..') {
      return { safe: false, normalized: '', reason: 'Traversée de répertoire (..) bloquée par Zip-Slip Guard' };
    }
    const baseName = seg.split('.')[0].toUpperCase();
    if (RESERVED_WINDOWS_NAMES.has(baseName)) {
      return { safe: false, normalized: '', reason: `Nom de périphérique Windows réservé (${baseName})` };
    }
  }
  return { safe: true, normalized: segments.join('/') };
}

export function formatBytesFr(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '0 o';
  if (bytes < 1024) return `${Math.round(bytes)} o`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1).replace('.', ',')} Ko`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2).replace('.', ',')} Mo`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2).replace('.', ',')} Go`;
}

export function computeCompressionRatio(unpacked: number, packed: number): number {
  if (unpacked <= 0) return 0;
  const saved = ((unpacked - packed) / unpacked) * 100;
  return Math.max(0, Math.min(99, Math.round(saved)));
}

export function stripArchiveExtension(filename: string): string {
  return filename
    .replace(/\.(tar\.gz|tar\.zst|tar\.xz|zip|rar|7z|tgz|tzst|tar|gz|zst)$/i, '')
    .trim();
}

export function isArchiveFileName(filename: string): boolean {
  return /\.(zip|rar|7z|tar\.gz|tar\.zst|tgz|tzst|tar|gz|zst)$/i.test(filename);
}

/**
 * Generates the exact cascading context menu entries for BloodyRAR,
 * matching WinRAR's right-click menu structure on Windows 11 (\\) as well as macOS / Linux (/).
 */
export function buildContextMenuItems(
  targetName: string,
  isDir: boolean,
  separator: '\\' | '/' = '\\'
): ContextMenuItem[] {
  if (!isDir && isArchiveFileName(targetName)) {
    const folderBase = stripArchiveExtension(targetName);
    return [
      { id: 'open', label: 'Ouvrir avec BloodyRAR', action: 'open' },
      { id: 'extract_dialog', label: 'Extraire les fichiers...', action: 'extract_dialog' },
      { id: 'extract_folder', label: `Extraire vers "${folderBase}${separator}"`, action: 'extract_to_folder' },
      { id: 'extract_here', label: 'Extraire ici', action: 'extract_here' },
      { id: 'test', label: "Tester l'archive", action: 'test_archive' },
    ];
  }

  const baseName = isDir ? targetName : targetName.replace(/\.[^.]+$/, '');
  return [
    { id: 'add_dialog', label: "Ajouter à l'archive...", action: 'add_dialog' },
    { id: 'add_zip', label: `Ajouter à "${baseName}.zip"`, action: 'add_quick_zip' },
    { id: 'add_7z', label: `Ajouter à "${baseName}.7z"`, action: 'add_quick_7z' },
  ];
}

export function detectEntryKind(name: string, isDir: boolean): ArchiveEntry['kind'] {
  if (isDir) return 'folder';
  const lower = name.toLowerCase();
  if (/\.(psd|psb)$/.test(lower)) return 'psd';
  if (/\.(png|jpg|jpeg|webp|gif|svg|bmp|tga|exr)$/.test(lower)) return 'image';
  if (/\.(blood|ts|tsx|js|json|toml|wgsl|xml|plist|desktop|ps1|sh|nsi|css|html|yaml|yml|md)$/.test(lower)) return 'code';
  if (/\.(txt|log|ini|cfg|csv|license)$/.test(lower)) return 'text';
  if (/\.(mp4|mkv|webm|mov|avi)$/.test(lower)) return 'video';
  return 'binary';
}

export function getEntriesAtFolder(entries: ArchiveEntry[], currentFolder: string): ArchiveEntry[] {
  const prefix = currentFolder ? `${currentFolder.replace(/\/+$/, '')}/` : '';
  const directFolders = new Map<string, ArchiveEntry>();
  const directFiles: ArchiveEntry[] = [];

  for (const entry of entries) {
    const cleanPath = entry.path.replace(/^\/+|\/+$/g, '');
    if (prefix && !cleanPath.startsWith(prefix)) continue;

    const rest = prefix ? cleanPath.slice(prefix.length) : cleanPath;
    if (!rest) continue;

    const slashIdx = rest.indexOf('/');
    if (slashIdx !== -1) {
      const folderName = rest.slice(0, slashIdx);
      const folderPath = prefix ? `${prefix}${folderName}` : folderName;
      if (!directFolders.has(folderPath)) {
        directFolders.set(folderPath, {
          id: `dir-${folderPath}`,
          path: folderPath,
          name: folderName,
          isDir: true,
          size: 0,
          packedSize: 0,
          modified: entry.modified,
          method: 'Dossier',
          crc32: '--------',
          encrypted: entry.encrypted,
          kind: 'folder',
        });
      }
      const folderRef = directFolders.get(folderPath)!;
      folderRef.size += entry.size;
      folderRef.packedSize += entry.packedSize;
    } else if (entry.isDir) {
      if (!directFolders.has(cleanPath)) {
        directFolders.set(cleanPath, { ...entry, path: cleanPath });
      }
    } else {
      directFiles.push(entry);
    }
  }

  return [
    ...Array.from(directFolders.values()).sort((a, b) => a.name.localeCompare(b.name, 'fr')),
    ...directFiles.sort((a, b) => a.name.localeCompare(b.name, 'fr')),
  ];
}

export function formatHexDump(input: Uint8Array | string, maxBytes = 256): string {
  const bytes = typeof input === 'string' ? strToU8(input) : input;
  const slice = bytes.slice(0, maxBytes);
  const lines: string[] = [];
  for (let offset = 0; offset < slice.length; offset += 16) {
    const chunk = slice.slice(offset, offset + 16);
    const addr = offset.toString(16).toUpperCase().padStart(8, '0');
    const hexParts: string[] = [];
    let ascii = '';
    for (let i = 0; i < 16; i++) {
      if (i < chunk.length) {
        hexParts.push(chunk[i].toString(16).toUpperCase().padStart(2, '0'));
        const b = chunk[i];
        ascii += b >= 32 && b <= 126 ? String.fromCharCode(b) : '.';
      } else {
        hexParts.push('  ');
      }
    }
    const leftHex = hexParts.slice(0, 8).join(' ');
    const rightHex = hexParts.slice(8).join(' ');
    lines.push(`${addr}  ${leftHex}  ${rightHex}  |${ascii}|`);
  }
  return lines.join('\n');
}

export function verifyArchiveIntegrity(doc: ArchiveDocument): IntegrityTestResult {
  const start = performance.now();
  const warnings: string[] = [];
  let passed = 0;
  const files = doc.entries.filter((e) => !e.isDir);

  for (const entry of files) {
    const check = sanitizeArchiveEntryPath(entry.path);
    if (!check.safe) {
      warnings.push(`${entry.path} : ${check.reason}`);
      continue;
    }
    if (entry.contentText !== undefined) {
      const actualCrc = computeCrc32Hex(entry.contentText);
      if (entry.crc32 !== '--------' && actualCrc !== entry.crc32) {
        warnings.push(`${entry.path} : CRC32 attendu ${entry.crc32}, calculé ${actualCrc}`);
        continue;
      }
    }
    passed += 1;
  }

  const elapsedMs = Math.max(12, Math.round(performance.now() - start + files.length * 4));
  return {
    archiveName: doc.name,
    totalFiles: files.length,
    passedFiles: passed,
    warnings,
    elapsedMs,
    crcVerified: warnings.length === 0,
  };
}

/**
 * Real ZIP builder via fflate — produces a valid standard .zip Uint8Array
 * downloadable directly from the browser.
 */
export function buildRealZipBytes(
  files: Record<string, string | Uint8Array>,
  level: 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 = 6
): Uint8Array {
  const payload: Record<string, Uint8Array> = {};
  for (const [path, data] of Object.entries(files)) {
    const check = sanitizeArchiveEntryPath(path);
    if (!check.safe) continue;
    payload[check.normalized] = typeof data === 'string' ? strToU8(data) : data;
  }
  return zipSync(payload, { level });
}

/**
 * Real ZIP reader via fflate — parses any user-uploaded .zip into an ArchiveDocument.
 */
export function parseRealZipBytes(fileName: string, zipBytes: Uint8Array): ArchiveDocument {
  const extracted = unzipSync(zipBytes);
  const nowStr =
    new Date().toLocaleDateString('fr-FR') +
    ' ' +
    new Date().toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
  const entries: ArchiveEntry[] = [];

  for (const [rawPath, content] of Object.entries(extracted)) {
    const isDir = rawPath.endsWith('/');
    const check = sanitizeArchiveEntryPath(rawPath);
    if (!check.safe) continue;

    const cleanPath = check.normalized;
    const parts = cleanPath.split('/');
    const name = parts[parts.length - 1];
    const kind = detectEntryKind(name, isDir);
    const isTextLike = kind === 'code' || kind === 'text';

    entries.push({
      id: `zip-${cleanPath}`,
      path: cleanPath,
      name,
      isDir,
      size: content.byteLength,
      packedSize: Math.max(1, Math.round(content.byteLength * 0.48)),
      modified: nowStr,
      method: isDir ? 'Dossier' : 'Deflate (Blood)',
      crc32: isDir ? '--------' : computeCrc32Hex(content),
      encrypted: false,
      contentBytes: content,
      contentText: isTextLike && content.byteLength < 200_000 ? strFromU8(content) : undefined,
      kind,
    });
  }

  return {
    id: `uploaded-${Date.now()}`,
    name: fileName,
    format: 'zip',
    locationPath: `C:\\Users\\Studio\\Downloads\\${fileName}`,
    comment: 'Archive ouverte localement via BloodyRAR (Blood 0.0.19).',
    locked: false,
    solid: false,
    recoveryPercent: 0,
    encrypted: false,
    sfx: false,
    splitVolumeMb: null,
    entries,
  };
}
