#!/usr/bin/env sh
# BloodyRAR (Blood 0.0.19) — Compilation multiplateforme Windows / macOS / Linux (x86-64 & ARM64)
set -eu

export PATH="$HOME/.blood/bin:$PATH"
OUT_DIR="dist"
mkdir -p "$OUT_DIR"

echo "1/3 Vérification & tests Blood 0.0.19..."
blood check
blood test

echo "2/3 Compilation binaire natif hôte..."
blood build bloodyrar_cli.main -o "$OUT_DIR/bloodyrar-cli"

echo "3/3 Cibles cross-compilation Blood supportées :"
echo "  - macOS Apple Silicon (ARM64) : blood build bloodyrar_cli.main --target aarch64-macos -o $OUT_DIR/bloodyrar-macos-arm64"
echo "  - macOS Intel (x86-64)        : blood build bloodyrar_cli.main --target x86_64-macos  -o $OUT_DIR/bloodyrar-macos-x64"
echo "  - Linux ARM64 (Pi 5 / Graviton): BLOOD_CPU=generic blood build bloodyrar_cli.main --target aarch64-linux -o $OUT_DIR/bloodyrar-linux-arm64"
echo "  - Linux x86-64                : blood build bloodyrar_cli.main --target x86_64-linux  -o $OUT_DIR/bloodyrar-linux-x64"
echo "  - Windows x86-64              : blood build bloodyrar_cli.main --target x86_64-windows -o $OUT_DIR/bloodyrar-win-x64.exe"
echo "  - Windows ARM64               : blood build bloodyrar_cli.main --target aarch64-windows -o $OUT_DIR/bloodyrar-win-arm64.exe"
echo "  - DLL Shell COM Windows 11    : blood build bloodyrar_shell --emit cdylib --emit-header $OUT_DIR/bloodyrar_shell.h -o $OUT_DIR/bloodyrar_shell.dll"
