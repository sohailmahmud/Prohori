#!/usr/bin/env bash
# Build Linux release artifacts: a portable tarball and a .deb, with SHA256SUMS.
# Optional signing: set PROHORI_SIGNING_KEY to a GPG key id to produce detached
# armored signatures (*.asc) for each artifact and for SHA256SUMS.
#
# Usage: scripts/package_linux.sh [--skip-build]
# Output: dist/
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
VERSION="$(sed -n 's/^version: \([0-9.]*\).*/\1/p' apps/desktop/pubspec.yaml)"
ARCH=x64; DEB_ARCH=amd64
BUNDLE="$ROOT/apps/desktop/build/linux/$ARCH/release/bundle"
DIST="$ROOT/dist"
NAME="prohori-$VERSION-linux-$ARCH"

if [[ "${1:-}" != "--skip-build" ]]; then
  (cd apps/desktop && flutter build linux --release)
fi
[[ -x "$BUNDLE/prohori" ]] || { echo "missing release bundle at $BUNDLE"; exit 1; }
rm -rf "$DIST"; mkdir -p "$DIST"
STAGE="$(mktemp -d)"; trap 'rm -rf "$STAGE"' EXIT

# --- Portable tarball -------------------------------------------------------
mkdir -p "$STAGE/$NAME"
cp -a "$BUNDLE/." "$STAGE/$NAME/"
cp packaging/linux/dev.prohori.prohori.desktop "$STAGE/$NAME/"
cp packaging/icons/prohori-256.png "$STAGE/$NAME/dev.prohori.prohori.png"
# Apache-2.0 requires the license and NOTICE to travel with every distribution,
# together with the notices of bundled third-party code.
cp LICENSE NOTICE "$STAGE/$NAME/"
cp apps/desktop/assets/licenses/rust_crates.txt "$STAGE/$NAME/THIRD_PARTY_RUST_CRATES.txt"
cat > "$STAGE/$NAME/README.txt" <<TXT
Prohori $VERSION for Linux (x86-64): portable build.
Run ./prohori. Requires GTK 3. Data is stored in ~/.local/share/dev.prohori.prohori.
Prohori makes no network connections. Documentation: README.md in the source repository.
Licensed under the Apache License, Version 2.0 (LICENSE). Third-party notices: NOTICE,
THIRD_PARTY_RUST_CRATES.txt, and Settings > Open-source licenses in the app.
TXT
tar -C "$STAGE" --owner=0 --group=0 --sort=name -czf "$DIST/$NAME.tar.gz" "$NAME"

# --- Debian package ---------------------------------------------------------
PKG="$STAGE/deb"
mkdir -p "$PKG/DEBIAN" "$PKG/opt/prohori" "$PKG/usr/bin" "$PKG/usr/share/applications"
cp -a "$BUNDLE/." "$PKG/opt/prohori/"
ln -s /opt/prohori/prohori "$PKG/usr/bin/prohori"
cp packaging/linux/dev.prohori.prohori.desktop "$PKG/usr/share/applications/"
for s in 16 32 48 64 128 256 512; do
  d="$PKG/usr/share/icons/hicolor/${s}x${s}/apps"; mkdir -p "$d"
  cp "packaging/icons/prohori-$s.png" "$d/dev.prohori.prohori.png"
done
mkdir -p "$PKG/usr/share/icons/hicolor/scalable/apps"
cp packaging/icons/prohori.svg "$PKG/usr/share/icons/hicolor/scalable/apps/dev.prohori.prohori.svg"
DOC="$PKG/usr/share/doc/prohori"; mkdir -p "$DOC"
cp NOTICE apps/desktop/assets/licenses/rust_crates.txt "$DOC/"
cat > "$DOC/copyright" <<COPYRIGHT
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/
Upstream-Name: Prohori
Source: https://github.com/sohailmahmud/Prohori

Files: *
Copyright: 2026 The Prohori Authors
License: Apache-2.0
 On Debian systems the full text is in /usr/share/common-licenses/Apache-2.0.

Files: opt/prohori/data/flutter_assets/assets/fonts/inter/*
Copyright: 2016-2023 The Inter Project Authors
License: OFL-1.1
 The full text is in /opt/prohori/data/flutter_assets/assets/fonts/inter/OFL.txt.

Comment: Third-party Rust crates are listed with their license texts in
 /usr/share/doc/prohori/rust_crates.txt; Dart package licenses are shown in the
 app under Settings > Open-source licenses.
COPYRIGHT
SIZE_KB="$(du -sk "$PKG" | cut -f1)"
cat > "$PKG/DEBIAN/control" <<CTRL
Package: prohori
Version: $VERSION
Section: devel
Priority: optional
Architecture: $DEB_ARCH
Installed-Size: $SIZE_KB
Depends: libgtk-3-0t64 | libgtk-3-0, libc6
Maintainer: ${PROHORI_MAINTAINER:-Prohori maintainers <maintainers@prohori.invalid>}
Description: Developer storage manager with safe, reversible cleanup
 Prohori shows what AI coding agents and developer tools store on disk,
 classifies it with cited evidence, and moves only approved, revalidated
 items to a restorable quarantine. Offline; no telemetry or accounts.
CTRL
find "$PKG" -type d -exec chmod 755 {} +
dpkg-deb --root-owner-group --build "$PKG" "$DIST/prohori_${VERSION}_${DEB_ARCH}.deb" >/dev/null

# --- Checksums and optional signatures --------------------------------------
(cd "$DIST" && sha256sum -- *.tar.gz *.deb > SHA256SUMS)
if [[ -n "${PROHORI_SIGNING_KEY:-}" ]]; then
  for f in "$DIST"/*.tar.gz "$DIST"/*.deb "$DIST/SHA256SUMS"; do
    gpg --batch --yes --local-user "$PROHORI_SIGNING_KEY" --armor --detach-sign --output "$f.asc" "$f"
  done
  echo "Signed with $PROHORI_SIGNING_KEY."
else
  echo "UNSIGNED: set PROHORI_SIGNING_KEY to produce detached signatures."
fi
ls -l "$DIST"
