import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import assert from 'node:assert/strict';
import {
  computeCrc32Hex,
  sanitizeArchiveEntryPath,
  formatBytesFr,
  computeCompressionRatio,
  buildContextMenuItems,
  getEntriesAtFolder,
  buildRealZipBytes,
  parseRealZipBytes,
  verifyArchiveIntegrity,
  isArchiveFileName,
  stripArchiveExtension,
} from './archiveEngine';
import { BLOOD_WORKSPACE_FILES } from '../data/bloodWorkspaceSources';

test('CRC32 matches IEEE 802.3 standard vector for "123456789"', () => {
  assert.equal(computeCrc32Hex('123456789'), 'CBF43926');
});

test('Zip-Slip sanitizer blocks path traversal, drive letters, UNC, NUL, and Windows reserved devices', () => {
  assert.equal(sanitizeArchiveEntryPath('../../Windows/System32/evil.dll').safe, false);
  assert.equal(sanitizeArchiveEntryPath('C:\\Users\\victim\\file.txt').safe, false);
  assert.equal(sanitizeArchiveEntryPath('\\\\server\\share\\file.txt').safe, false);
  assert.equal(sanitizeArchiveEntryPath('folder/CON.txt').safe, false);
  assert.equal(sanitizeArchiveEntryPath('folder/Con.txt').safe, false);
  assert.equal(sanitizeArchiveEntryPath('folder/com9.log').safe, false);
  assert.equal(sanitizeArchiveEntryPath('Lpt4').safe, false);
  assert.equal(sanitizeArchiveEntryPath('folder/bad\0name.txt').safe, false);

  const ok = sanitizeArchiveEntryPath('Calques/Paysage_2X/ciel_hd.png');
  assert.equal(ok.safe, true);
  assert.equal(ok.normalized, 'Calques/Paysage_2X/ciel_hd.png');
});

test('Case-insensitive archive extension detection and stripping', () => {
  assert.equal(isArchiveFileName('Backup.TAR.GZ'), true);
  assert.equal(isArchiveFileName('Bundle.TAR.ZST'), true);
  assert.equal(stripArchiveExtension('Backup.TAR.GZ'), 'Backup');
  assert.equal(stripArchiveExtension('Bundle.TAR.ZST'), 'Bundle');
});

test('Context menu matches WinRAR cascading options for Windows (\\) and macOS/Linux (/)', () => {
  const winArchiveMenu = buildContextMenuItems('Calques Paysage 2X.zip', false, '\\');
  assert.equal(winArchiveMenu[0].label, 'Ouvrir avec BloodyRAR');
  assert.equal(winArchiveMenu[1].label, 'Extraire les fichiers...');
  assert.equal(winArchiveMenu[2].label, 'Extraire vers "Calques Paysage 2X\\"');
  assert.equal(winArchiveMenu[3].label, 'Extraire ici');

  const posixArchiveMenu = buildContextMenuItems('Calques Paysage 2X.zip', false, '/');
  assert.equal(posixArchiveMenu[2].label, 'Extraire vers "Calques Paysage 2X/"');

  const dirMenu = buildContextMenuItems('SteamLibrary', true);
  assert.equal(dirMenu[0].label, "Ajouter à l'archive...");
  assert.equal(dirMenu[1].label, 'Ajouter à "SteamLibrary.zip"');
  assert.equal(dirMenu[2].label, 'Ajouter à "SteamLibrary.7z"');
});

test('French byte formatting and compression ratio calculations', () => {
  assert.equal(formatBytesFr(512), '512 o');
  assert.equal(formatBytesFr(1536), '1,5 Ko');
  assert.equal(formatBytesFr(7_686_062), '7,33 Mo');
  assert.equal(computeCompressionRatio(1000, 350), 65);
  assert.equal(computeCompressionRatio(0, 0), 0);
});

test('Real ZIP roundtrip encode, parse, folder listing, and CRC32 integrity verification', () => {
  const bytes = buildRealZipBytes({
    'docs/readme.txt': 'BloodyRAR Native Blood Archive Manager',
    'workspace.blood': 'Workspace {\n    members: ["core", "shell", "cli"],\n}\n',
  });

  const doc = parseRealZipBytes('BloodyRAR-test.zip', bytes);
  assert.equal(doc.entries.length, 2);

  const rootItems = getEntriesAtFolder(doc.entries, '');
  assert.equal(rootItems.length, 2);
  assert.equal(rootItems[0].isDir, true);
  assert.equal(rootItems[0].name, 'docs');
  assert.equal(rootItems[1].name, 'workspace.blood');

  const nestedItems = getEntriesAtFolder(doc.entries, 'docs');
  assert.equal(nestedItems.length, 1);
  assert.equal(nestedItems[0].name, 'readme.txt');

  const integrity = verifyArchiveIntegrity(doc);
  assert.equal(integrity.crcVerified, true);
  assert.equal(integrity.passedFiles, 2);
  assert.equal(integrity.warnings.length, 0);
});

test('BloodyRAR Blood 0.0.19 workspace includes C-ABI cdylib exports, ARM64 targets, fluid WGSL shader, GitHub Pages, and stays in sync with disk', () => {
  const shellFile = BLOOD_WORKSPACE_FILES.find((f) => f.path === 'shell/win11_shell.blood');
  assert.ok(shellFile);
  assert.ok(shellFile.content.includes('Ouvrir avec BloodyRAR'));
  assert.ok(shellFile.content.includes('@export("bloodyrar_shell_is_archive")'));
  assert.ok(shellFile.content.includes('aarch64-macos'));
  assert.ok(shellFile.content.includes('aarch64-linux'));
  assert.ok(shellFile.content.includes('aarch64-windows'));
  assert.equal(shellFile.content.includes('\r'), false);

  const fluidShader = BLOOD_WORKSPACE_FILES.find((f) => f.path === 'gui/shaders/bloodyrar_fluid.wgsl');
  assert.ok(fluidShader);
  assert.ok(fluidShader.content.includes('FluidUniforms'));

  const winManifest = BLOOD_WORKSPACE_FILES.find((f) => f.path === 'packaging/windows/AppxManifest.xml');
  assert.ok(winManifest);
  assert.ok(winManifest.content.includes('BloodyRAR'));

  const macManifest = BLOOD_WORKSPACE_FILES.find((f) => f.path === 'packaging/macos/FinderSyncInfo.plist');
  assert.ok(macManifest);
  assert.ok(macManifest.content.includes('BloodyRarFinderSync'));

  const linuxManifest = BLOOD_WORKSPACE_FILES.find((f) => f.path === 'packaging/linux/bloodyrar-servicemenu.desktop');
  assert.ok(linuxManifest);
  assert.ok(linuxManifest.content.includes('X-KDE-Submenu=BloodyRAR'));

  const pagesHtml = BLOOD_WORKSPACE_FILES.find((f) => f.path === 'docs/index.html');
  assert.ok(pagesHtml);
  assert.ok(pagesHtml.content.includes('BloodyRAR'));

  const pagesWorkflow = BLOOD_WORKSPACE_FILES.find((f) => f.path === '.github/workflows/pages.yml');
  assert.ok(pagesWorkflow);
  assert.ok(pagesWorkflow.content.includes('actions/deploy-pages@v5'));

  // Verify 100% parity between embedded BLOOD_WORKSPACE_FILES and bloodyrar-blood/ on disk
  const bloodRoot = path.resolve(import.meta.dirname, '../../bloodyrar-blood');
  for (const f of BLOOD_WORKSPACE_FILES) {
    const diskPath = path.join(bloodRoot, f.path);
    assert.ok(fs.existsSync(diskPath), `Missing on disk: ${f.path}`);
    const diskContent = fs.readFileSync(diskPath, 'utf8').replace(/\r\n/g, '\n');
    assert.equal(f.content, diskContent, `Content drift detected for ${f.path}`);
  }

  const fileMap: Record<string, string> = {};
  for (const f of BLOOD_WORKSPACE_FILES) {
    fileMap[`BloodyRAR/${f.path}`] = f.content;
  }
  const zipBytes = buildRealZipBytes(fileMap, 6);
  const parsed = parseRealZipBytes('BloodyRAR-blood-0.0.19.zip', zipBytes);
  assert.equal(parsed.entries.length, BLOOD_WORKSPACE_FILES.length);
});
