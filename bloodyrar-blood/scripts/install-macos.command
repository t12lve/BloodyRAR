#!/usr/bin/env bash
set -euo pipefail

# BloodyRAR 2.0.2 — Installeur universel macOS (Apple Silicon ARM64 & Intel x86_64)
# Compile localement l'IR LLVM Blood 0.0.19 fourni via Apple Clang (Xcode CLT — aucun compilateur Blood requis)
# ou installe directement le binaire Mach-O s'il est present a cote du script.

VERSION="2.0.2"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ARCH="$(uname -m)"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/Applications/BloodyRAR.app"

case "${ARCH}" in
  arm64|aarch64)
    IR_DIR="${SCRIPT_DIR}/ir-macos-arm64"
    PREBUILT="${SCRIPT_DIR}/bloodyrar-macos-arm64"
    CLANG_ARCH="arm64"
    ;;
  x86_64)
    IR_DIR="${SCRIPT_DIR}/ir-macos-x64"
    PREBUILT="${SCRIPT_DIR}/bloodyrar-macos-x64"
    CLANG_ARCH="x86_64"
    ;;
  *)
    echo "Architecture macOS non supportée : ${ARCH}" >&2
    exit 1
    ;;
esac

mkdir -p "${BIN_DIR}"

if [[ -f "${PREBUILT}" ]]; then
  echo "Installation du binaire Mach-O natif (${ARCH})..."
  install -m 0755 "${PREBUILT}" "${BIN_DIR}/bloodyrar"
elif [[ -d "${IR_DIR}" && -f "${IR_DIR}/MANIFEST.txt" ]]; then
  if ! command -v clang >/dev/null 2>&1; then
    echo "Apple Command Line Tools (clang) requis. Lancez : xcode-select --install" >&2
    exit 1
  fi
  echo "Assemblage natif Mach-O (${ARCH}) depuis l'IR LLVM Blood 0.0.19..."
  TMP_OBJ="$(mktemp -d)"
  trap 'rm -rf "${TMP_OBJ}"' EXIT

  CFLAGS_RAW="$(grep '^cflags:' "${IR_DIR}/MANIFEST.txt" | sed 's/^cflags: //')"
  # Adapter le deploiement minimum au SDK macOS local et activer LTO pour fusionner les shards Mach-O
  CFLAGS_CLEAN="$(echo "${CFLAGS_RAW}" | sed -E 's/--target=[^ ]+//g')"
  for ll in "${IR_DIR}"/[0-9][0-9][0-9][0-9]-*.ll; do
    base="$(basename "${ll}" .ll)"
    # shellcheck disable=SC2086
    clang -c -arch "${CLANG_ARCH}" -flto ${CFLAGS_CLEAN} -Wno-override-module "${ll}" -o "${TMP_OBJ}/${base}.o"
  done
  clang -arch "${CLANG_ARCH}" -flto "${TMP_OBJ}"/*.o -o "${BIN_DIR}/bloodyrar" -Wl,-dead_strip
  chmod 0755 "${BIN_DIR}/bloodyrar"
else
  echo "Aucun binaire ni IR macOS trouvé dans ${SCRIPT_DIR}." >&2
  exit 1
fi

ln -sf "${BIN_DIR}/bloodyrar" "${BIN_DIR}/bloodyrar-cli"

# Creer le bundle BloodyRAR.app minimal avec l'icone Nano Banana (.icns)
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"
cp "${BIN_DIR}/bloodyrar" "${APP_DIR}/Contents/MacOS/bloodyrar-cli"
if [[ -f "${SCRIPT_DIR}/BloodyRAR.icns" ]]; then
  cp "${SCRIPT_DIR}/BloodyRAR.icns" "${APP_DIR}/Contents/Resources/BloodyRAR.icns"
elif [[ -f "${SCRIPT_DIR}/../packaging/macos/BloodyRAR.icns" ]]; then
  cp "${SCRIPT_DIR}/../packaging/macos/BloodyRAR.icns" "${APP_DIR}/Contents/Resources/BloodyRAR.icns"
fi

cat > "${APP_DIR}/Contents/MacOS/BloodyRAR" <<'EOF'
#!/usr/bin/env bash
DIR="$(cd "$(dirname "$0")" && pwd)"
if [[ $# -gt 0 ]]; then
  exec "${DIR}/bloodyrar-cli" --extract-to-folder "$1"
else
  osascript -e 'tell application "Terminal" to do script "'"${DIR}/bloodyrar-cli"' --help"'
fi
EOF
chmod 0755 "${APP_DIR}/Contents/MacOS/BloodyRAR"

cat > "${APP_DIR}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>BloodyRAR</string>
  <key>CFBundleDisplayName</key>
  <string>BloodyRAR</string>
  <key>CFBundleIdentifier</key>
  <string>org.bloodyrar.cli</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleExecutable</key>
  <string>BloodyRAR</string>
  <key>CFBundleIconFile</key>
  <string>BloodyRAR.icns</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
</dict>
</plist>
EOF

echo ""
echo "BloodyRAR v${VERSION} (${ARCH}) installé avec succès !"
echo "  CLI : ${BIN_DIR}/bloodyrar"
echo "  App : ${APP_DIR}"
"${BIN_DIR}/bloodyrar" --version
if [[ ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
  echo "Ajoutez ceci à ~/.zshrc : export PATH=\"${BIN_DIR}:\$PATH\""
fi
