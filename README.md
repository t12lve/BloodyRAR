<div align="center">

<img src="./public/bloodyrar-logo.png" alt="Logo BloodyRAR" width="144" height="144" />

# BloodyRAR 2.0

**Alternative WinRAR 100 % native GPU (zéro Tauri, zéro WebView, zéro Electron) — thème Dracula, lecture/extraction ZIP / RAR / 7Z / TAR.GZ / TAR.ZST, menu contextuel principal Windows 11 (`IExplorerCommand` COM + Sparse MSIX), moteur Blood 0.0.19 et mise à jour automatique vérifiée par SHA-256.**

[![Blood 0.0.19](https://img.shields.io/badge/Blood-0.0.19-b81d34.svg)](./bloodyrar-blood/README.md)
[![CI](https://github.com/t12lve/BloodyRAR/actions/workflows/ci.yml/badge.svg)](https://github.com/t12lve/BloodyRAR/actions/workflows/ci.yml)
[![GitHub Pages](https://github.com/t12lve/BloodyRAR/actions/workflows/pages.yml/badge.svg)](https://t12lve.github.io/BloodyRAR/)
[![Release](https://img.shields.io/github/v/release/t12lve/BloodyRAR?color=c8243c)](https://github.com/t12lve/BloodyRAR/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-8c1528.svg)](./LICENSE)

[Démo web & GitHub Pages](https://t12lve.github.io/BloodyRAR/) · [Télécharger les installeurs (Releases)](https://github.com/t12lve/BloodyRAR/releases/latest) · [Application Native GPU](./bloodyrar-native/Cargo.toml) · [Workspace Blood](./bloodyrar-blood/README.md)

<img src="./src/assets/images/hero_bloodyrar_obsidian_lacquer_1798013932601.jpg" alt="BloodyRAR — Trois volumes d'archives en obsidienne et laque cramoisie" width="880" />

</div>

---

## Téléchargement & Installeurs Natifs (Tous OS)

Tous les exécutables et installeurs sont publiés sur [**Releases**](https://github.com/t12lve/BloodyRAR/releases/latest) avec leurs empreintes `SHA256SUMS.txt` vérifiées automatiquement par le système de mise à jour intégré :

| OS | Installeurs Desktop 100 % Natifs GPU (zéro WebView) | CLI Blood 0.0.19 & Packs |
| :--- | :--- | :--- |
| **Windows 10/11 (x64)** | `BloodyRAR-2.0.2-windows-x64-setup.exe` *(NSIS FR/EN — installe `BloodyRAR.exe` GPU natif + **`bloodyrar_shell.dll` COM `IExplorerCommand` + `BloodyRAR_Shell.msix`** pour le **menu contextuel principal Windows 11** + menu classique Explorer + associations `.zip`/`.rar`/`.7z`/`.tar`/`.gz`/`.zst`)* | `BloodyRAR-2.0.2-windows-x64-portable.zip` *(GUI + CLI + COM DLL + Sparse MSIX + `register-windows-shell.ps1`)*<br>`bloodyrar-win-x64.exe` *(CLI pur Blood PE32+)* |
| **Linux (x64 & ARM64)** | `BloodyRAR-2.0.2-linux-amd64.deb` *(Debian / Ubuntu + ServiceMenu KDE Dolphin)*<br>`BloodyRAR-2.0.2-1.x86_64.rpm` *(Fedora / RHEL / openSUSE)*<br>`BloodyRAR-2.0.2-linux-x64-portable.tar.gz` *(portable natif)* | `bloodyrar-linux-x64` · `bloodyrar-linux-arm64`<br>`libbloodyrar_shell-linux-x64.so` + `bloodyrar_shell.h`<br>`install-linux.sh` |
| **macOS (Apple Silicon & Intel)** | `BloodyRAR-2.0.2-macos-universal.dmg` *(Apple Silicon M1–M4 + Intel)*<br>`BloodyRAR-2.0.2-macos-universal.pkg` *(paquet `.pkg`)* | `BloodyRAR-macos-installer.tar.gz` *(installeur universel `install-macos.command` ARM64/x64 via Apple Clang + `BloodyRAR.icns`)* |

---

## Nouveautés 2.0.2

- **Plantages corrigés** : la vérification de mise à jour fermait toute l'application (client HTTPS mal configuré). Une erreur interne n'arrête plus le programme et est consignée dans `BloodyRAR-crash.log` (dossier temporaire).
- **Création d'archives plus sûre** : écriture dans un fichier temporaire (une erreur ou une annulation n'abîme pas l'archive existante), l'archive ne s'inclut plus elle-même, refus d'écraser un fichier source, dossiers vides, dates et noms en double conservés, fichiers de plus de 4 Go (Zip64).
- **Extraction plus fiable** : un mot de passe faux ou une archive corrompue ne détruit plus le fichier déjà présent ; RAR multi-volumes et RAR à en-têtes chiffrés ; ZIP Deflate64 / LZMA / XZ / PPMd ; liens physiques TAR et gzip concaténés ; les archives TAR tronquées sont signalées.
- **Windows** : affichage en Direct3D 12 si OpenGL est indisponible, grandes sélections depuis l'Explorateur, « Ajouter à l'archive... » aussi dans le menu de secours (sans droits administrateur).
- **Sécurité** : une mise à jour sans empreinte SHA-256 est refusée ; la suppression de fichiers passe par la corbeille.

---

## Ce que fait BloodyRAR 2.0 (100 % réel sur vos fichiers)

- **Interface 100 % Native GPU (`bloodyrar-native/`, zéro Tauri / zéro WebView / zéro Electron)** :
  - Démarrage instantané (< 50 ms), rendu GPU natif (`egui`/`eframe` OpenGL, Direct3D 12 en secours sous Windows), thèmes **Dracula**, **Obsidienne** et **Parchemin**, barre de progression liquide cramoisie peinte sur GPU, glisser-déposer système et boîtes de dialogue OS natives.
  - **Explorateur de fichiers réel** (`C:\`, `D:\`, Bureau, Téléchargements, Accueil), navigation d'archives au double-clic, aperçu **Texte UTF-8** et **Hexadécimal** intégré.
  - **Formats gérés en natif** :
    - **Ouverture, aperçu, test CRC32 & extraction** : `.zip` (Deflate / Deflate64 / Store / Bzip2 / LZMA / XZ / PPMd / Zstd / AES-256 / ZipCrypto), **`.rar` (RAR4 & RAR5 pur Rust sans DLL externe)**, **`.7z` (LZMA / LZMA2 / PPMd / Bzip2 / Deflate / AES-256)**, `.tar`, `.tar.gz`/`.tgz`, `.tar.zst`/`.tzst`, `.gz`, `.zst`.
    - **Création d'archives** : `.zip` (niveaux 0–9 + chiffrement AES-256), `.7z`, `.tar.gz`, `.tar.zst`, `.tar`.
  - **Garde Zip-Slip strict** : bloque `..`, chemins absolus, UNC, préfixes de lecteur, octets NUL et noms réservés Windows (`CON`/`PRN`/`AUX`/`NUL`/`COM1–COM9`/`LPT1–LPT9` insensibles à la casse).
- **Menu contextuel principal Windows 11 + Menu classique (`bloodyrar_shell.dll`)** :
  - Véritable extension COM Win32 C++ (`IExplorerCommand` + `IEnumExplorerCommand`) empaquetée en **Sparse MSIX signé** (`BloodyRAR_Shell.msix`) : affiche **`BloodyRAR >`** avec l'icône Nano Banana **directement dans le menu principal Windows 11 au-dessus de *Afficher d'autres options*** (comme WinRAR, TeraCopy et Notepad++), ainsi que dans le menu classique (`HKLM CommandStore`).
  - Actions rapides en fenêtre flottante native (`Extraire vers "<nom>\"`, `Extraire ici`, `Extraire les fichiers...`, `Tester l'archive`, `Compresser en "<nom>.zip"`, `Ajouter à l'archive...`) + bouton intégré **Menu OS & MAJ** pour réparer l'intégration ou redémarrer Explorer en un clic.
- **Système de mise à jour automatique (`src/updater.rs`)** :
  - Vérifie automatiquement les nouvelles releases GitHub au démarrage (non bloquant) ou à la demande.
  - Télécharge l'installeur natif de votre OS, **vérifie son empreinte cryptographique SHA-256 contre `SHA256SUMS.txt`**, puis lance l'installation. Sans empreinte, la mise à jour est refusée.
- **Moteur CLI pur Blood 0.0.19 (`bloodyrar-blood/`)** :
  - Embarqué dans chaque installeur (`bloodyrar-cli.exe` / `bloodyrar-cli`), 11/11 tests VM, 0 lint, 0 `unsafe`.

---

## Compilation locale

### 1. Application Native GPU (Windows / Linux / macOS)

Rust 1.97.1 ou plus récent.

```sh
cargo test --manifest-path bloodyrar-native/Cargo.toml
cargo build --release --manifest-path bloodyrar-native/Cargo.toml
```

### 2. Moteur & CLI pur Blood 0.0.19

```sh
cd bloodyrar-blood
blood load .
blood check
blood lint
blood test --engine vm --all-reaching
./scripts/build-all-targets.sh
```

### 3. Vitrine Web & GitHub Pages

```sh
npm ci
npm run lint
npm test
npm run build
```

---

## Licence

Distribué sous licence [MIT](./LICENSE).
