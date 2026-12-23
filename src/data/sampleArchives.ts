import { ArchiveDocument, computeCrc32Hex } from '../utils/archiveEngine';

const README_PAYSAGE = `# Calques Paysage 2X

Export haute résolution (4096x2160, sRGB 16-bit) généré pour la composition finale.
- 01_ciel_crepuscule_2x.png : couche atmosphérique principale
- 02_montagnes_brume_2x.png : profondeur z-buffer et masque alpha
- 03_premier_plan_roches.psd : calques vectoriels et courbes de niveau
- palette_couleurs.json : profils colorimétriques Dracula et Lut 3D
`;

const PALETTE_JSON = `{
  "project": "Calques Paysage 2X",
  "colorSpace": "Display-P3 / sRGB 16-bit",
  "layers": [
    { "id": "sky_01", "blendMode": "normal", "opacity": 1.0 },
    { "id": "mist_02", "blendMode": "screen", "opacity": 0.72 },
    { "id": "ridge_03", "blendMode": "multiply", "opacity": 0.88 }
  ],
  "exporter": "BloodyRAR Core 1.0 (Blood std.compress)"
}
`;

const SHADER_WGSL = `// Extrait du shader liquide WGSL BloodyRAR
struct FluidUniforms {
    resolution: vec2<f32>,
    pointer: vec2<f32>,
    time: f32,
    ripple_strength: f32,
};

@group(0) @binding(0) var<uniform> u: FluidUniforms;

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let dist = length(uv - u.pointer);
    let wave = sin(dist * 26.0 - u.time * 3.0) * exp(-dist * 5.0) * u.ripple_strength;
    let obsidian = vec3<f32>(0.05, 0.035, 0.055);
    let crimson = vec3<f32>(0.42, 0.06, 0.11);
    return vec4<f32>(mix(obsidian, crimson, clamp(0.18 + wave, 0.0, 1.0)), 1.0);
}
`;

const BLOOD_PACKAGE_SNIPPET = `Package {
    name: "bloodyrar_gui",
    version: "1.0.0",
    entry: "bloodyrar_gui.main",
    deps: [
        Dep { name: "bloodyrar_core", source: .Path { path: "../core" } },
        Dep { name: "bloodyrar_shell", source: .Path { path: "../shell" } },
        Dep { name: "ui", source: .Blood, allow_ffi: true },
        Dep { name: "shader", source: .Blood },
    ],
}
`;

export const INITIAL_ARCHIVES: ArchiveDocument[] = [
  {
    id: 'calques-paysage-2x',
    name: 'Calques Paysage 2X.zip',
    format: 'zip',
    locationPath: 'D:\\Projets\\Studio\\Calques Paysage 2X.zip',
    comment: 'Archive de production Calques Paysage 2X compressée avec BloodyRAR (intégrité CRC32 vérifiée).',
    locked: false,
    solid: false,
    recoveryPercent: 3,
    encrypted: false,
    sfx: false,
    splitVolumeMb: null,
    entries: [
      {
        id: 'cp-1',
        path: 'Calques/01_ciel_crepuscule_2x.png',
        name: '01_ciel_crepuscule_2x.png',
        isDir: false,
        size: 3_482_110,
        packedSize: 2_890_420,
        modified: '22/12/2026 01:34',
        method: 'Deflate (Blood)',
        crc32: 'A49C18E2',
        encrypted: false,
        kind: 'image',
      },
      {
        id: 'cp-2',
        path: 'Calques/02_montagnes_brume_2x.png',
        name: '02_montagnes_brume_2x.png',
        isDir: false,
        size: 2_914_600,
        packedSize: 2_194_300,
        modified: '22/12/2026 01:34',
        method: 'Deflate (Blood)',
        crc32: '71B20F4C',
        encrypted: false,
        kind: 'image',
      },
      {
        id: 'cp-3',
        path: 'Calques/03_premier_plan_roches.psd',
        name: '03_premier_plan_roches.psd',
        isDir: false,
        size: 4_820_992,
        packedSize: 2_560_120,
        modified: '22/12/2026 01:33',
        method: 'Deflate (Blood)',
        crc32: 'E831D09A',
        encrypted: false,
        kind: 'psd',
      },
      {
        id: 'cp-4',
        path: 'Metadonnees/palette_couleurs.json',
        name: 'palette_couleurs.json',
        isDir: false,
        size: new TextEncoder().encode(PALETTE_JSON).byteLength,
        packedSize: 186,
        modified: '22/12/2026 01:32',
        method: 'Deflate (Blood)',
        crc32: computeCrc32Hex(PALETTE_JSON),
        encrypted: false,
        contentText: PALETTE_JSON,
        kind: 'code',
      },
      {
        id: 'cp-5',
        path: 'Shaders/bloodyrar_fluid.wgsl',
        name: 'bloodyrar_fluid.wgsl',
        isDir: false,
        size: new TextEncoder().encode(SHADER_WGSL).byteLength,
        packedSize: 214,
        modified: '22/12/2026 01:31',
        method: 'Deflate (Blood)',
        crc32: computeCrc32Hex(SHADER_WGSL),
        encrypted: false,
        contentText: SHADER_WGSL,
        kind: 'code',
      },
      {
        id: 'cp-6',
        path: 'LISEZMOI.md',
        name: 'LISEZMOI.md',
        isDir: false,
        size: new TextEncoder().encode(README_PAYSAGE).byteLength,
        packedSize: 248,
        modified: '22/12/2026 01:34',
        method: 'Deflate (Blood)',
        crc32: computeCrc32Hex(README_PAYSAGE),
        encrypted: false,
        contentText: README_PAYSAGE,
        kind: 'text',
      },
    ],
  },
  {
    id: 'bloodyrar-release-7z',
    name: 'BloodyRAR-v1.0-blood-arm64-x64.7z',
    format: '7z',
    locationPath: 'D:\\Builds\\BloodyRAR-v1.0-blood-arm64-x64.7z',
    comment: 'Build natif Blood 0.0.19 pour Windows x64/ARM64, macOS Apple Silicon (Metal) et Linux ARM64/x64 (Vulkan).',
    locked: true,
    solid: true,
    recoveryPercent: 5,
    encrypted: true,
    sfx: false,
    splitVolumeMb: null,
    entries: [
      {
        id: 'br-1',
        path: 'bin/bloodyrar-win-x64.exe',
        name: 'bloodyrar-win-x64.exe',
        isDir: false,
        size: 4_120_320,
        packedSize: 1_480_144,
        modified: '22/12/2026 21:10',
        method: 'LZMA2 + AES-256',
        crc32: '9F44B201',
        encrypted: true,
        kind: 'binary',
      },
      {
        id: 'br-2',
        path: 'bin/bloodyrar_shell.dll',
        name: 'bloodyrar_shell.dll',
        isDir: false,
        size: 318_816,
        packedSize: 112_064,
        modified: '22/12/2026 21:10',
        method: 'LZMA2 + AES-256',
        crc32: '44AC91D0',
        encrypted: true,
        kind: 'binary',
      },
      {
        id: 'br-2b',
        path: 'bin/bloodyrar-macos-arm64',
        name: 'bloodyrar-macos-arm64',
        isDir: false,
        size: 3_890_400,
        packedSize: 1_364_000,
        modified: '22/12/2026 21:11',
        method: 'Zstd (Blood)',
        crc32: '72D8E41A',
        encrypted: true,
        kind: 'binary',
      },
      {
        id: 'br-2c',
        path: 'bin/bloodyrar-linux-arm64',
        name: 'bloodyrar-linux-arm64',
        isDir: false,
        size: 3_760_120,
        packedSize: 1_312_800,
        modified: '22/12/2026 21:11',
        method: 'Zstd (Blood)',
        crc32: '51A9F03C',
        encrypted: true,
        kind: 'binary',
      },
      {
        id: 'br-3',
        path: 'gui/package.blood',
        name: 'package.blood',
        isDir: false,
        size: new TextEncoder().encode(BLOOD_PACKAGE_SNIPPET).byteLength,
        packedSize: 158,
        modified: '22/12/2026 21:08',
        method: 'LZMA2 + AES-256',
        crc32: computeCrc32Hex(BLOOD_PACKAGE_SNIPPET),
        encrypted: true,
        contentText: BLOOD_PACKAGE_SNIPPET,
        kind: 'code',
      },
    ],
  },
  {
    id: 'assets-studio-rar',
    name: 'Rendus_Architecture_4K.rar',
    format: 'rar',
    locationPath: 'D:\\Archives\\Rendus_Architecture_4K.rar',
    comment: 'Archive RAR5 multi-volumes avec extraction sécurisée Zip-Slip et vérification CRC32.',
    locked: false,
    solid: true,
    recoveryPercent: 5,
    encrypted: false,
    sfx: false,
    splitVolumeMb: 100,
    entries: [
      {
        id: 'ar-1',
        path: 'Scenes/facade_nord_4k.png',
        name: 'facade_nord_4k.png',
        isDir: false,
        size: 14_210_000,
        packedSize: 11_804_200,
        modified: '18/12/2026 16:45',
        method: 'RAR5 (m3)',
        crc32: '3D8A110F',
        encrypted: false,
        kind: 'image',
      },
      {
        id: 'ar-2',
        path: 'Scenes/atrium_nuit_4k.png',
        name: 'atrium_nuit_4k.png',
        isDir: false,
        size: 12_980_440,
        packedSize: 9_620_110,
        modified: '18/12/2026 16:47',
        method: 'RAR5 (m3)',
        crc32: 'B02E7C44',
        encrypted: false,
        kind: 'image',
      },
    ],
  },
];

export interface ExplorerFileItem {
  id: string;
  name: string;
  modified: string;
  typeLabel: string;
  sizeLabel: string;
  isDir: boolean;
  iconKind: 'archive' | 'video' | 'file' | 'psd' | 'folder' | 'app';
  linkedArchiveId?: string;
}

export const INITIAL_EXPLORER_ITEMS: ExplorerFileItem[] = [
  {
    id: 'exp-calques-zip',
    name: 'Calques Paysage 2X.zip',
    modified: '22/12/2026 01:34',
    typeLabel: 'Archive BloodyRAR ZIP',
    sizeLabel: '7,33 Mo',
    isDir: false,
    iconKind: 'archive',
    linkedArchiveId: 'calques-paysage-2x',
  },
  {
    id: 'exp-karen',
    name: 'karenBye.mp4',
    modified: '21/12/2026 19:12',
    typeLabel: 'Video File (VLC)',
    sizeLabel: '27,4 Mo',
    isDir: false,
    iconKind: 'video',
  },
  {
    id: 'exp-lettrvance',
    name: 'Lettrvance.crx',
    modified: '20/12/2026 14:05',
    typeLabel: 'Fichier CRX',
    sizeLabel: '442 Ko',
    isDir: false,
    iconKind: 'file',
  },
  {
    id: 'exp-checkout',
    name: 'checkout.mp4',
    modified: '19/12/2026 11:20',
    typeLabel: 'Video File (VLC)',
    sizeLabel: '49,1 Mo',
    isDir: false,
    iconKind: 'video',
  },
  {
    id: 'exp-conablivion',
    name: 'conablivion.psd',
    modified: '18/12/2026 22:40',
    typeLabel: 'Adobe Photoshop...',
    sizeLabel: '23,8 Mo',
    isDir: false,
    iconKind: 'psd',
  },
  {
    id: 'exp-bloodyrar-7z',
    name: 'BloodyRAR-v1.0-blood-arm64-x64.7z',
    modified: '22/12/2026 21:10',
    typeLabel: 'Archive BloodyRAR 7Z',
    sizeLabel: '4,27 Mo',
    isDir: false,
    iconKind: 'archive',
    linkedArchiveId: 'bloodyrar-release-7z',
  },
  {
    id: 'exp-steam',
    name: 'SteamLibrary',
    modified: '15/12/2026 09:00',
    typeLabel: 'Dossier de fichiers',
    sizeLabel: '',
    isDir: true,
    iconKind: 'folder',
  },
  {
    id: 'exp-tmp',
    name: 'tmp',
    modified: '14/12/2026 18:10',
    typeLabel: 'Dossier de fichiers',
    sizeLabel: '',
    isDir: true,
    iconKind: 'folder',
  },
  {
    id: 'exp-zide',
    name: 'zide-target-shared',
    modified: '13/12/2026 21:14',
    typeLabel: 'Dossier de fichiers',
    sizeLabel: '',
    isDir: true,
    iconKind: 'folder',
  },
  {
    id: 'exp-dbxssd',
    name: 'DBXSSD',
    modified: '08/12/2026 09:13',
    typeLabel: 'Dossier de fichiers',
    sizeLabel: '',
    isDir: true,
    iconKind: 'folder',
  },
];
