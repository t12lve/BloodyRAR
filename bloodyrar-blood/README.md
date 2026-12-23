# BloodyRAR

Archiveur natif écrit en **Blood 0.0.19** avec skin **Dracula**, rendu GPU (DirectX 12, Metal, Vulkan), parité complète WinRAR et menu contextuel natif sur Windows 11, macOS et Linux (x86-64 et ARM64).

## Architecture du workspace

- `core/` (`bloodyrar_core`) : CRC32 IEEE 802.3, Deflate/Gzip/Zstd via `std.compress`, protection Zip-Slip stricte, effets algébriques typés sans bloc `unsafe`.
- `shell/` (`bloodyrar_shell`) : menu contextuel principal Windows 11 (`IExplorerCommand` COM DLL + Sparse MSIX), macOS Finder Sync (`.appex`) et Linux Dolphin / Nautilus.
- `gui/` (`bloodyrar_gui`) : interface GPU `pkg/ui` et shader liquide WGSL `gui/shaders/bloodyrar_fluid.wgsl`.
- `cli/` (`bloodyrar_cli`) : binaire en ligne de commande et lanceur d’actions contextuelles.
- `docs/index.html` et `.github/workflows/pages.yml` : page GitHub Pages prête au déploiement.

## Vérification et compilation

```sh
blood load .
blood check
blood test --engine vm --all-reaching
./scripts/build-all-targets.sh
```
