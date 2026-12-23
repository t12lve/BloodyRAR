<div align="center">

<img src="./public/bloodyrar-logo.png" alt="Logo BloodyRAR" width="144" height="144" />

# BloodyRAR

**WinRAR alternative, written in Blood 0.0.19 — Dracula GPU skin, fluid crimson simulation, Zip-Slip guard & native Windows 11 / macOS / Linux shell integration.**

[![CI](https://github.com/t12lve/BloodyRAR/actions/workflows/ci.yml/badge.svg)](https://github.com/t12lve/BloodyRAR/actions/workflows/ci.yml)
[![GitHub Pages](https://github.com/t12lve/BloodyRAR/actions/workflows/pages.yml/badge.svg)](https://t12lve.github.io/BloodyRAR/)
[![Release](https://img.shields.io/github/v/release/t12lve/BloodyRAR?color=c8243c)](https://github.com/t12lve/BloodyRAR/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-8c1528.svg)](./LICENSE)

[Démo interactive & GitHub Pages](https://t12lve.github.io/BloodyRAR/) · [Releases](https://github.com/t12lve/BloodyRAR/releases) · [Workspace Blood](./bloodyrar-blood/README.md)

<img src="./src/assets/images/hero_bloodyrar_obsidian_lacquer_1798013932601.jpg" alt="BloodyRAR — Trois volumes d'archives en obsidienne et laque cramoisie" width="880" />

</div>

---

## Fonctionnalités

- **Moteur natif Blood 0.0.19 (`bloodyrar_core`)** : CRC32 IEEE 802.3, Deflate / Gzip / Zstd via `std.compress`, décompression bornée anti zip-bomb, garde **Zip-Slip** strict (`..`, lecteurs absolus, UNC, octets NUL, périphériques Windows `CON`/`PRN`/`AUX`/`NUL`/`COM1–COM9`/`LPT1–LPT9` insensibles à la casse) et effets algébriques typés sans bloc `unsafe`.
- **Intégration Shell multiplateforme (`bloodyrar_shell`)** :
  - **Windows 11 (x64 & ARM64)** : menu contextuel principal au premier niveau via `IExplorerCommand` COM `cdylib` (`@export` C-ABI + header `.h` généré) et manifeste Sparse MSIX.
  - **macOS (Apple Silicon & Intel)** : Finder Sync Extension (`.appex`) et chemins POSIX.
  - **Linux (x64 & ARM64)** : ServiceMenu KDE Dolphin / Nautilus (`.desktop`).
- **Interface GPU Dracula & shader WGSL (`bloodyrar_gui`)** : palettes **Dracula**, **Obsidienne** et **Parchemin**, rendu natif DirectX 12 / Metal / Vulkan via `pkg/ui` et shader d'ondulations liquides [`bloodyrar_fluid.wgsl`](./bloodyrar-blood/gui/shaders/bloodyrar_fluid.wgsl).
- **Atelier Web interactif (React 19 + Vite + Tailwind v4)** :
  - Page vitrine Dracula avec bassin de laque cramoisie physique interactif.
  - Gestionnaire d'archives complet (ouverture/création/export de vrais fichiers `.zip` via `fflate`, aperçu texte & hexadécimal, test CRC32, verrouillage, commentaires, boîte d'extraction animée).
  - Simulateur du menu contextuel Windows 11 / macOS Finder / Linux Dolphin.
  - Studio de consultation et export du workspace Blood 0.0.19.

---

## Cibles natives (x86-64 & ARM64)

| Plateforme | Triple Blood | Backend GPU | Menu contextuel |
| :--- | :--- | :--- | :--- |
| Windows 11 x86-64 | `x86_64-windows` | DirectX 12 / Vulkan | `IExplorerCommand` COM DLL + Sparse MSIX |
| Windows 11 ARM64 | `aarch64-windows` | DirectX 12 ARM64 | `IExplorerCommand` COM DLL + Sparse MSIX |
| macOS Apple Silicon | `aarch64-macos` | Metal | Finder Sync Extension (`.appex`) |
| macOS Intel | `x86_64-macos` | Metal | Finder Sync Extension (`.appex`) |
| Linux x86-64 | `x86_64-linux` | Vulkan (Wayland / XCB) | Dolphin ServiceMenu / Nautilus |
| Linux ARM64 | `aarch64-linux` | Vulkan ARM64 | Dolphin ServiceMenu / Nautilus |

---

## Téléchargement (Windows `.exe` & Linux)

Des binaires natifs autonomes (zéro dépendance externe, compilés en **Blood 0.0.19**) sont disponibles sur la page [Releases](https://github.com/t12lve/BloodyRAR/releases/latest) :

- **Windows 10/11 (x64)** : `bloodyrar-win-x64.exe` (PE32+ natif MSVC, sans MinGW, icône Nano Banana embarquée) et `BloodyRAR-windows-x64.zip` (pack portable + manifeste Windows 11).
- **Linux (x64)** : `bloodyrar-linux-x64`, `libbloodyrar_shell-linux-x64.so` + `bloodyrar_shell.h`.

---

## Démarrage rapide

### 1. Utilisation du binaire natif (`bloodyrar-win-x64.exe` / `bloodyrar-linux-x64`)

```powershell
# Créer une archive ZIP standard (Deflate + CRC32) à partir d'un fichier ou dossier
.\bloodyrar-win-x64.exe --quick-zip .\MonDossier
.\bloodyrar-win-x64.exe --zip .\sortie.zip .\fichier1.txt .\MonDossier

# Lister le contenu et vérifier l'intégrité CRC32 + Zip-Slip
.\bloodyrar-win-x64.exe --list .\sortie.zip
.\bloodyrar-win-x64.exe --test .\sortie.zip

# Extraire avec protection Zip-Slip et vérification CRC32
.\bloodyrar-win-x64.exe --extract-to-folder .\sortie.zip
.\bloodyrar-win-x64.exe --extract-here .\sortie.zip
.\bloodyrar-win-x64.exe --extract .\sortie.zip .\Destination
```

### 2. Compiler depuis les sources Blood 0.0.19

```sh
cd bloodyrar-blood
blood load .
blood check
blood lint
blood test --engine vm --all-reaching
./scripts/build-all-targets.sh
```

Sur **Windows 11** (installation du menu principal + Sparse MSIX) :

```powershell
cd bloodyrar-blood
.\scripts\install-win11-shell.ps1 -Arch x64
```

### 3. Application Web & Vitrine interactive

```sh
npm ci
npm run lint
npm test
npm run build
npm run dev
```

Synchroniser le miroir embarqué après une modification dans `bloodyrar-blood/` :

```sh
npm run sync:blood
```

---

## Licence

Distribué sous licence [MIT](./LICENSE).
