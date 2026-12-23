# BloodyRAR (Workspace Blood 0.0.19)

Archiveur natif écrit en **Blood 0.0.19** avec skin **Dracula**, rendu GPU (DirectX 12, Metal, Vulkan), parité complète WinRAR et menu contextuel natif sur Windows 11, macOS et Linux (x86-64 et ARM64).

## Architecture du workspace

- `core/` (`bloodyrar_core`) : CRC32 IEEE 802.3, Deflate/Gzip/Zstd via `std.compress`, protection Zip-Slip stricte (incluant `COM1–COM9` / `LPT1–LPT9` insensible à la casse), effets algébriques typés sans bloc `unsafe`.
- `shell/` (`bloodyrar_shell`) : menu contextuel principal Windows 11 (`IExplorerCommand` COM DLL `cdylib` + exports `@export` C-ABI + Sparse MSIX), macOS Finder Sync (`.appex`) et Linux Dolphin / Nautilus.
- `gui/` (`bloodyrar_gui`) : interface GPU `pkg/ui`, palettes Dracula / Obsidienne / Parchemin et shader liquide WGSL `gui/shaders/bloodyrar_fluid.wgsl`.
- `cli/` (`bloodyrar_cli`) : binaire CLI pur Blood (`--list`, `--test`, `--extract`, `--extract-here`, `--extract-to-folder`, `--quick-zip`, `--zip`, `--menu`, `--menu-posix`, `--crc32`, `--sanitize`, `--version`).
- `scripts/` : installeurs prêts à l'emploi pour Windows (`install-windows.ps1`, `install-win11-shell.ps1`), Linux (`install-linux.sh`) et macOS (`install-macos.command`).
- `docs/index.html` et `.github/workflows/pages.yml` : page statique autonome prête pour GitHub Pages.

## Vérification et compilation

```sh
blood load .
blood check
blood lint
blood test --engine vm --all-reaching
./scripts/build-all-targets.sh
```
