<div align="center">

<img src="./public/bloodyrar-logo.png" alt="Logo BloodyRAR" width="144" height="144" />

# BloodyRAR

**WinRAR alternative, written in Blood 0.0.19 — Dracula desktop app & installers for Windows, Linux & macOS, fluid crimson simulation, Zip-Slip guard & native shell integration.**

[![CI](https://github.com/t12lve/BloodyRAR/actions/workflows/ci.yml/badge.svg)](https://github.com/t12lve/BloodyRAR/actions/workflows/ci.yml)
[![GitHub Pages](https://github.com/t12lve/BloodyRAR/actions/workflows/pages.yml/badge.svg)](https://t12lve.github.io/BloodyRAR/)
[![Release](https://img.shields.io/github/v/release/t12lve/BloodyRAR?color=c8243c)](https://github.com/t12lve/BloodyRAR/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-8c1528.svg)](./LICENSE)

[Démo interactive & GitHub Pages](https://t12lve.github.io/BloodyRAR/) · [Télécharger les installeurs (Releases)](https://github.com/t12lve/BloodyRAR/releases/latest) · [Workspace Blood](./bloodyrar-blood/README.md)

<img src="./src/assets/images/hero_bloodyrar_obsidian_lacquer_1798013932601.jpg" alt="BloodyRAR — Trois volumes d'archives en obsidienne et laque cramoisie" width="880" />

</div>

---

## Téléchargement & Installeurs (Tous OS)

Tous les exécutables et installeurs sont publiés sur la page [**Releases**](https://github.com/t12lve/BloodyRAR/releases/latest) avec leurs empreintes `SHA256SUMS.txt` :

| OS | Installeurs Desktop (GUI Dracula + CLI Blood 0.0.19) | CLI natif autonome & Packs |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `BloodyRAR_1.1.0_x64-setup.exe` *(NSIS FR/EN + menu clic droit Explorer + associations `.zip`/`.rar`/`.7z`)*<br>`BloodyRAR_1.1.0_x64_en-US.msi` *(installeur MSI)* | `bloodyrar-win-x64.exe` *(PE32+ MSVC autonome, icône Nano Banana)*<br>`BloodyRAR-windows-x64-portable.zip` *(portable + `install-windows.ps1` + Sparse MSIX)* |
| **Linux (x64 & ARM64)** | `BloodyRAR_1.1.0_amd64.deb` *(Debian / Ubuntu + ServiceMenu Dolphin)*<br>`BloodyRAR-1.1.0-1.x86_64.rpm` *(Fedora / RHEL / openSUSE)*<br>`BloodyRAR_1.1.0_amd64.AppImage` *(universel portable)* | `bloodyrar-linux-x64` · `bloodyrar-linux-arm64`<br>`libbloodyrar_shell-linux-x64.so` + `bloodyrar_shell.h`<br>`install-linux.sh` *(installeur CLI + Dolphin / Nautilus)* |
| **macOS (Apple Silicon & Intel)** | `BloodyRAR_1.1.0_aarch64.dmg` *(Apple Silicon M1–M4)*<br>`BloodyRAR_1.1.0_x64.dmg` *(Intel x64)*<br>`BloodyRAR_1.1.0_macos.pkg` *(paquet `.pkg`)* | `BloodyRAR-macos-installer.tar.gz` *(installeur universel `install-macos.command` ARM64/x64 via Apple Clang + `BloodyRAR.icns`)* |

### Installation express en ligne de commande

**Windows (PowerShell, sans droits admin)** :
```powershell
irm https://raw.githubusercontent.com/t12lve/BloodyRAR/main/bloodyrar-blood/scripts/install-windows.ps1 | iex
```

**Linux (x64 & ARM64 — CLI + menu Dolphin / Nautilus)** :
```bash
curl -fsSL https://raw.githubusercontent.com/t12lve/BloodyRAR/main/bloodyrar-blood/scripts/install-linux.sh | bash
```

**macOS (Apple Silicon & Intel — double-clic ou Terminal)** :
```bash
curl -fsSL https://github.com/t12lve/BloodyRAR/releases/latest/download/BloodyRAR-macos-installer.tar.gz | tar -xz
./BloodyRAR-macos-installer/install-macos.command
```

---

## Fonctionnalités

- **Application Desktop native (Tauri v2 + moteur Blood 0.0.19)** :
  - Interface graphique Dracula / Obsidienne / Parchemin avec ouverture directe des archives `.zip` au double-clic ou via le menu contextuel OS.
  - Embarque le binaire natif `bloodyrar-cli` compilé en **Blood 0.0.19** dans chaque installeur (`.exe`, `.msi`, `.deb`, `.rpm`, `.AppImage`, `.dmg`, `.pkg`).
- **Moteur natif Blood 0.0.19 (`bloodyrar_core`)** :
  - Encodeur/décodeur ZIP standard (Deflate/Store), CRC32 IEEE 802.3, Deflate / Gzip / Zstd via `std.compress`, décompression bornée anti zip-bomb, garde **Zip-Slip** strict (`..`, lecteurs absolus, UNC, octets NUL, périphériques Windows `CON`/`PRN`/`AUX`/`NUL`/`COM1–COM9`/`LPT1–LPT9` insensibles à la casse) et effets algébriques typés sans bloc `unsafe`.
- **Intégration Shell multiplateforme (`bloodyrar_shell`)** :
  - **Windows 10/11** : menu contextuel Windows Explorer enregistré par l'installeur NSIS `.exe` et `install-windows.ps1`, plus COM `cdylib` (`@export` C-ABI) + manifeste Sparse MSIX Windows 11.
  - **macOS (Apple Silicon & Intel)** : bundle `BloodyRAR.app` + Finder Sync Extension (`.appex`) et chemins POSIX.
  - **Linux (x64 & ARM64)** : ServiceMenu KDE Dolphin (`.desktop` inclus dans `.deb`/`.rpm`) + scripts GNOME Nautilus.
- **Atelier Web interactif (React 19 + Vite + Tailwind v4)** :
  - Déployé en continu sur [GitHub Pages](https://t12lve.github.io/BloodyRAR/).

---

## Utilisation du CLI natif Blood 0.0.19

```powershell
# Créer une archive ZIP standard (Deflate + CRC32) à partir d'un fichier ou dossier
bloodyrar --quick-zip .\MonDossier
bloodyrar --zip .\sortie.zip .\fichier1.txt .\MonDossier

# Lister le contenu et vérifier l'intégrité CRC32 + Zip-Slip
bloodyrar --list .\sortie.zip
bloodyrar --test .\sortie.zip

# Extraire avec protection Zip-Slip et vérification CRC32
bloodyrar --extract-to-folder .\sortie.zip
bloodyrar --extract-here .\sortie.zip
bloodyrar --extract .\sortie.zip .\Destination
```

---

## Compilation depuis les sources

### 1. Moteur & CLI natif Blood 0.0.19

```sh
cd bloodyrar-blood
blood load .
blood check
blood lint
blood test --engine vm --all-reaching
./scripts/build-all-targets.sh
```

### 2. Application Desktop & Installeurs (Tauri v2)

```sh
npm ci
npm run lint
npm test
npm run build
npm run tauri build
```

### 3. Synchronisation du miroir Blood embarqué

```sh
npm run sync:blood
```

---

## Licence

Distribué sous licence [MIT](./LICENSE).
