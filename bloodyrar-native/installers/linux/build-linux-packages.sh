#!/usr/bin/env bash
set -euo pipefail

# Packages BloodyRAR 2.0.0 Native GPU App + Blood 0.0.19 CLI into native Linux .deb, .rpm, and portable .tar.gz
VERSION="${1:-2.0.0}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
APP_BIN="${ROOT_DIR}/bloodyrar-native/target/release/BloodyRAR"
CLI_BIN="${ROOT_DIR}/bloodyrar-blood/dist/bloodyrar-linux-x64"
OUT_DIR="${2:-${ROOT_DIR}/bloodyrar-native/dist}"

test -x "${APP_BIN}"
test -x "${CLI_BIN}"
mkdir -p "${OUT_DIR}"

# 1. Native Debian / Ubuntu .deb package
DEB_ROOT="$(mktemp -d)"
trap 'rm -rf "${DEB_ROOT}"' EXIT

mkdir -p \
  "${DEB_ROOT}/DEBIAN" \
  "${DEB_ROOT}/usr/bin" \
  "${DEB_ROOT}/usr/share/applications" \
  "${DEB_ROOT}/usr/share/kio/servicemenus" \
  "${DEB_ROOT}/usr/share/icons/hicolor/256x256/apps"

install -m 0755 "${APP_BIN}" "${DEB_ROOT}/usr/bin/bloodyrar"
install -m 0755 "${CLI_BIN}" "${DEB_ROOT}/usr/bin/bloodyrar-cli"
install -m 0644 "${ROOT_DIR}/bloodyrar-native/installers/linux/bloodyrar.desktop" "${DEB_ROOT}/usr/share/applications/bloodyrar.desktop"
install -m 0644 "${ROOT_DIR}/bloodyrar-blood/packaging/linux/bloodyrar-servicemenu.desktop" "${DEB_ROOT}/usr/share/kio/servicemenus/bloodyrar-servicemenu.desktop"
install -m 0644 "${ROOT_DIR}/public/bloodyrar-logo.png" "${DEB_ROOT}/usr/share/icons/hicolor/256x256/apps/bloodyrar.png"

INSTALLED_KB="$(du -sk "${DEB_ROOT}/usr" | awk '{print $1}')"
cat > "${DEB_ROOT}/DEBIAN/control" <<EOF
Package: bloodyrar
Version: ${VERSION}
Section: utils
Priority: optional
Architecture: amd64
Installed-Size: ${INSTALLED_KB}
Depends: libc6, libgl1, libx11-6, libgtk-3-0 | libgtk-3-0t64, libssl3 | libssl3t64
Maintainer: t12lve <https://github.com/t12lve/BloodyRAR>
Homepage: https://t12lve.github.io/BloodyRAR/
Description: BloodyRAR — Native GPU Dracula WinRAR alternative (ZIP, RAR, 7Z, TAR, ZST)
 100% native GPU desktop archive manager (zero WebView/Tauri) bundled with
 the Blood 0.0.19 CLI archiver, Zip-Slip guard, CRC32 verification,
 KDE Dolphin ServiceMenu, and SHA-256 verified auto-updates.
EOF

dpkg-deb --build --root-owner-group "${DEB_ROOT}" "${OUT_DIR}/BloodyRAR-${VERSION}-linux-amd64.deb"

# 2. Native Fedora / RHEL / openSUSE .rpm package (using rpmbuild)
if command -v rpmbuild >/dev/null 2>&1; then
  RPM_TOP="$(mktemp -d)"
  mkdir -p "${RPM_TOP}"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
  cat > "${RPM_TOP}/SPECS/bloodyrar.spec" <<EOF
Name:           bloodyrar
Version:        ${VERSION}
Release:        1
Summary:        BloodyRAR — Native GPU Dracula WinRAR alternative
License:        MIT
URL:            https://github.com/t12lve/BloodyRAR
BuildArch:      x86_64
AutoReqProv:    no

%description
100% native GPU desktop archive manager (ZIP, RAR, 7Z, TAR, GZ, ZST)
with Blood 0.0.19 CLI, Zip-Slip guard, Dolphin ServiceMenu and auto-updates.

%install
mkdir -p %{buildroot}/usr/bin
mkdir -p %{buildroot}/usr/share/applications
mkdir -p %{buildroot}/usr/share/kio/servicemenus
mkdir -p %{buildroot}/usr/share/icons/hicolor/256x256/apps
install -m 0755 "${APP_BIN}" %{buildroot}/usr/bin/bloodyrar
install -m 0755 "${CLI_BIN}" %{buildroot}/usr/bin/bloodyrar-cli
install -m 0644 "${ROOT_DIR}/bloodyrar-native/installers/linux/bloodyrar.desktop" %{buildroot}/usr/share/applications/bloodyrar.desktop
install -m 0644 "${ROOT_DIR}/bloodyrar-blood/packaging/linux/bloodyrar-servicemenu.desktop" %{buildroot}/usr/share/kio/servicemenus/bloodyrar-servicemenu.desktop
install -m 0644 "${ROOT_DIR}/public/bloodyrar-logo.png" %{buildroot}/usr/share/icons/hicolor/256x256/apps/bloodyrar.png

%files
/usr/bin/bloodyrar
/usr/bin/bloodyrar-cli
/usr/share/applications/bloodyrar.desktop
/usr/share/kio/servicemenus/bloodyrar-servicemenu.desktop
/usr/share/icons/hicolor/256x256/apps/bloodyrar.png
EOF
  rpmbuild --define "_topdir ${RPM_TOP}" -bb "${RPM_TOP}/SPECS/bloodyrar.spec" >/dev/null
  cp "${RPM_TOP}/RPMS/x86_64/"*.rpm "${OUT_DIR}/BloodyRAR-${VERSION}-1.x86_64.rpm"
  rm -rf "${RPM_TOP}"
fi

# 3. Portable Linux x64 bundle (.tar.gz)
PORT_STAGE="$(mktemp -d)"
mkdir -p "${PORT_STAGE}/BloodyRAR-${VERSION}-linux-x64"
install -m 0755 "${APP_BIN}" "${PORT_STAGE}/BloodyRAR-${VERSION}-linux-x64/BloodyRAR"
install -m 0755 "${CLI_BIN}" "${PORT_STAGE}/BloodyRAR-${VERSION}-linux-x64/bloodyrar-cli"
install -m 0755 "${ROOT_DIR}/bloodyrar-blood/scripts/install-linux.sh" "${PORT_STAGE}/BloodyRAR-${VERSION}-linux-x64/install-linux.sh"
install -m 0644 "${ROOT_DIR}/public/bloodyrar-logo.png" "${PORT_STAGE}/BloodyRAR-${VERSION}-linux-x64/bloodyrar.png"
install -m 0644 "${ROOT_DIR}/bloodyrar-blood/packaging/linux/bloodyrar-servicemenu.desktop" "${PORT_STAGE}/BloodyRAR-${VERSION}-linux-x64/bloodyrar-servicemenu.desktop"
cp "${ROOT_DIR}/LICENSE" "${ROOT_DIR}/README.md" "${PORT_STAGE}/BloodyRAR-${VERSION}-linux-x64/"
tar -czf "${OUT_DIR}/BloodyRAR-${VERSION}-linux-x64-portable.tar.gz" -C "${PORT_STAGE}" "BloodyRAR-${VERSION}-linux-x64"
rm -rf "${PORT_STAGE}"

ls -lh "${OUT_DIR}"
