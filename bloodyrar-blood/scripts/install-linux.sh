#!/usr/bin/env bash
set -euo pipefail

# BloodyRAR 1.1.0 — Installeur natif Linux (x86_64 & ARM64)
# Installe le binaire Blood 0.0.19, l'icône Nano Banana et le menu contextuel Dolphin / Nautilus.

VERSION="1.1.0"
REPO="t12lve/BloodyRAR"
PREFIX="${HOME}/.local"
BIN_DIR="${PREFIX}/bin"
ICON_DIR="${PREFIX}/share/icons/hicolor/256x256/apps"
KIO_DIR="${PREFIX}/share/kio/servicemenus"
NAUTILUS_DIR="${PREFIX}/share/nautilus/scripts"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ "${1:-}" == "--uninstall" ]]; then
  rm -f "${BIN_DIR}/bloodyrar" "${BIN_DIR}/bloodyrar-cli" \
        "${ICON_DIR}/bloodyrar.png" \
        "${KIO_DIR}/bloodyrar-servicemenu.desktop" \
        "${NAUTILUS_DIR}/BloodyRAR - Extraire ici" \
        "${NAUTILUS_DIR}/BloodyRAR - Compresser en ZIP"
  echo "BloodyRAR a été désinstallé de ${PREFIX}."
  exit 0
fi

ARCH_RAW="$(uname -m)"
case "${ARCH_RAW}" in
  x86_64|amd64) BIN_ASSET="bloodyrar-linux-x64" ;;
  aarch64|arm64) BIN_ASSET="bloodyrar-linux-arm64" ;;
  *)
    echo "Architecture Linux non supportée : ${ARCH_RAW}" >&2
    exit 1
    ;;
esac

mkdir -p "${BIN_DIR}" "${ICON_DIR}" "${KIO_DIR}" "${NAUTILUS_DIR}"

# 1. Installer le binaire natif Blood 0.0.19
if [[ -f "${SCRIPT_DIR}/${BIN_ASSET}" ]]; then
  install -m 0755 "${SCRIPT_DIR}/${BIN_ASSET}" "${BIN_DIR}/bloodyrar-cli"
elif [[ -f "${SCRIPT_DIR}/../dist/${BIN_ASSET}" ]]; then
  install -m 0755 "${SCRIPT_DIR}/../dist/${BIN_ASSET}" "${BIN_DIR}/bloodyrar-cli"
else
  echo "Téléchargement de ${BIN_ASSET} (v${VERSION}) depuis GitHub Releases..."
  curl -fsSL "https://github.com/${REPO}/releases/download/v${VERSION}/${BIN_ASSET}" -o "${BIN_DIR}/bloodyrar-cli"
  chmod 0755 "${BIN_DIR}/bloodyrar-cli"
fi

if [[ ! -e "${BIN_DIR}/bloodyrar" ]]; then
  ln -sf "${BIN_DIR}/bloodyrar-cli" "${BIN_DIR}/bloodyrar"
fi

# 2. Installer l'icône Nano Banana
if [[ -f "${SCRIPT_DIR}/../docs/bloodyrar-logo.png" ]]; then
  install -m 0644 "${SCRIPT_DIR}/../docs/bloodyrar-logo.png" "${ICON_DIR}/bloodyrar.png"
elif [[ -f "${SCRIPT_DIR}/bloodyrar.png" ]]; then
  install -m 0644 "${SCRIPT_DIR}/bloodyrar.png" "${ICON_DIR}/bloodyrar.png"
fi

# 3. Installer le ServiceMenu KDE Dolphin
if [[ -f "${SCRIPT_DIR}/../packaging/linux/bloodyrar-servicemenu.desktop" ]]; then
  install -m 0644 "${SCRIPT_DIR}/../packaging/linux/bloodyrar-servicemenu.desktop" "${KIO_DIR}/bloodyrar-servicemenu.desktop"
elif [[ -f "${SCRIPT_DIR}/bloodyrar-servicemenu.desktop" ]]; then
  install -m 0644 "${SCRIPT_DIR}/bloodyrar-servicemenu.desktop" "${KIO_DIR}/bloodyrar-servicemenu.desktop"
fi

# 4. Installer les scripts Nautilus (GNOME Files)
cat > "${NAUTILUS_DIR}/BloodyRAR - Extraire ici" <<'EOF'
#!/usr/bin/env bash
for f in "$@"; do
  bloodyrar-cli --extract-here "$f"
done
EOF
chmod 0755 "${NAUTILUS_DIR}/BloodyRAR - Extraire ici"

cat > "${NAUTILUS_DIR}/BloodyRAR - Compresser en ZIP" <<'EOF'
#!/usr/bin/env bash
for f in "$@"; do
  bloodyrar-cli --quick-zip "$f"
done
EOF
chmod 0755 "${NAUTILUS_DIR}/BloodyRAR - Compresser en ZIP"

echo "BloodyRAR v${VERSION} (${BIN_ASSET}) installé dans ${BIN_DIR}."
"${BIN_DIR}/bloodyrar-cli" --version
if [[ ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
  echo "Ajoutez ceci à votre shell (~/.bashrc ou ~/.zshrc) : export PATH=\"${BIN_DIR}:\$PATH\""
fi
