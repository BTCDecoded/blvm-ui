#!/usr/bin/env bash
# Package Commons Node (blvm-ui) release artifacts for Linux (x86_64, aarch64) and Windows (x86_64):
#   - Standalone binaries
#   - Self-contained archives (.tar.gz for Linux, .zip for Windows) with binary, web/, geo/, LICENSE, README
#   - Linux packages (.deb, .rpm, Arch .pkg.tar.gz) for amd64/x86_64 and arm64/aarch64
#   - Per-platform SHA256SUMS, SHA256SUMS-linux-packages.txt, build-config.json, and master checksums.sha256
#
# Usage: scripts/package-release.sh <tag-e.g.-v0.2.5> <out-dir>

set -euo pipefail

TAG="${1:?Usage: package-release.sh <version-tag> <out-dir>}"
OUT_DIR="${2:?Usage: package-release.sh <version-tag> <out-dir>}"
VERSION="${TAG#v}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

WEB_DIST="${WEB_DIST:-${REPO_ROOT}/web/dist}"
BIN_LINUX_X86_64="${BIN_LINUX_X86_64:-}"
if [ -z "${BIN_LINUX_X86_64}" ]; then
  if [ -f "${REPO_ROOT}/target/x86_64-unknown-linux-gnu/release/blvm-ui-next" ]; then
    BIN_LINUX_X86_64="${REPO_ROOT}/target/x86_64-unknown-linux-gnu/release/blvm-ui-next"
  else
    BIN_LINUX_X86_64="${REPO_ROOT}/target/release/blvm-ui-next"
  fi
fi
BIN_LINUX_AARCH64="${BIN_LINUX_AARCH64:-${REPO_ROOT}/target/aarch64-unknown-linux-gnu/release/blvm-ui-next}"
BIN_WINDOWS_X86_64="${BIN_WINDOWS_X86_64:-}"
if [ -z "${BIN_WINDOWS_X86_64}" ]; then
  if [ -f "${REPO_ROOT}/target/x86_64-pc-windows-msvc/release/blvm-ui-next.exe" ]; then
    BIN_WINDOWS_X86_64="${REPO_ROOT}/target/x86_64-pc-windows-msvc/release/blvm-ui-next.exe"
  else
    BIN_WINDOWS_X86_64="${REPO_ROOT}/target/x86_64-pc-windows-gnu/release/blvm-ui-next.exe"
  fi
fi
BIN_WINDOWS_DESKTOP_X86_64="${BIN_WINDOWS_DESKTOP_X86_64:-}"
if [ -z "${BIN_WINDOWS_DESKTOP_X86_64}" ]; then
  if [ -f "${REPO_ROOT}/target/x86_64-pc-windows-msvc/release/commons-node.exe" ]; then
    BIN_WINDOWS_DESKTOP_X86_64="${REPO_ROOT}/target/x86_64-pc-windows-msvc/release/commons-node.exe"
  elif [ -f "${REPO_ROOT}/target/x86_64-pc-windows-gnu/release/commons-node.exe" ]; then
    BIN_WINDOWS_DESKTOP_X86_64="${REPO_ROOT}/target/x86_64-pc-windows-gnu/release/commons-node.exe"
  fi
fi
INSTALLER_WINDOWS_X86_64="${INSTALLER_WINDOWS_X86_64:-}"

SOURCE_COMMIT="${SOURCE_COMMIT:-$(git -C "${REPO_ROOT}" rev-parse HEAD 2>/dev/null || echo unknown)}"
RUN_URL="${RUN_URL:-}"
REQUIRE_RPM="${REQUIRE_RPM:-1}"
FETCH_GEOIP="${FETCH_GEOIP:-1}"
REQUIRE_GEOIP="${REQUIRE_GEOIP:-0}"
GEOIP_MONTH="${GEOIP_MONTH:-}"
GEOIP_SHA256="${GEOIP_SHA256:-}"
GEO_DB="${GEO_DB:-}"

if [ ! -f "${WEB_DIST}/index.html" ]; then
  echo "ERROR: built web frontend not found at ${WEB_DIST}/index.html" >&2
  exit 1
fi

for req in "${BIN_LINUX_X86_64}" "${BIN_LINUX_AARCH64}" "${BIN_WINDOWS_X86_64}"; do
  if [ ! -f "${req}" ]; then
    echo "ERROR: required binary missing: ${req}" >&2
    exit 1
  fi
done

mkdir -p "${OUT_DIR}"
OUT_DIR="$(cd "${OUT_DIR}" && pwd)"
WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/blvm-ui-pkg.XXXXXX")"

echo "=== Packaging Commons Node ${TAG} (${VERSION}) ==="
echo "Output: ${OUT_DIR}"
echo "Work:   ${WORK_DIR}"

# Resolve optional DB-IP Country Lite database (CC BY 4.0) for peer map geolocation.
GEOIP_BUNDLED="false"
if [ -n "${GEO_DB}" ] && [ -f "${GEO_DB}" ]; then
  GEOIP_FILE="${GEO_DB}"
  GEOIP_BUNDLED="true"
elif [ -f "${REPO_ROOT}/geo/dbip-country-lite.mmdb" ]; then
  GEOIP_FILE="${REPO_ROOT}/geo/dbip-country-lite.mmdb"
  GEOIP_BUNDLED="true"
elif [ "${FETCH_GEOIP}" = "1" ]; then
  GEOIP_FILE=""
  if [ -n "${GEOIP_MONTH}" ]; then
    MONTHS="${GEOIP_MONTH}"
  else
    MONTHS="$(date -u +%Y-%m) $(date -u -d '-1 month' +%Y-%m 2>/dev/null || true)"
  fi
  for m in ${MONTHS}; do
    gz="${WORK_DIR}/dbip-country-lite-${m}.mmdb.gz"
    if curl -fsSL --retry 2 --max-time 60 -o "${gz}" "https://download.db-ip.com/free/dbip-country-lite-${m}.mmdb.gz"; then
      if [ -n "${GEOIP_SHA256}" ]; then
        echo "${GEOIP_SHA256}  ${gz}" | sha256sum -c -
      fi
      gunzip -f "${gz}"
      GEOIP_FILE="${WORK_DIR}/dbip-country-lite-${m}.mmdb"
      GEOIP_BUNDLED="true"
      echo "Fetched DB-IP Country Lite (${m}): ${GEOIP_FILE}"
      break
    fi
  done
  if [ "${GEOIP_BUNDLED}" != "true" ]; then
    if [ "${REQUIRE_GEOIP}" = "1" ]; then
      echo "ERROR: could not download DB-IP Country Lite database and REQUIRE_GEOIP=1" >&2
      exit 1
    fi
    echo "WARN: could not download DB-IP Country Lite database; peer map will use timezone fallback" >&2
  fi
else
  GEOIP_FILE=""
fi

# 1. Standalone raw binaries
cp -f "${BIN_LINUX_X86_64}" "${OUT_DIR}/blvm-ui-next-${VERSION}-linux-x86_64"
chmod 755 "${OUT_DIR}/blvm-ui-next-${VERSION}-linux-x86_64"

cp -f "${BIN_LINUX_AARCH64}" "${OUT_DIR}/blvm-ui-next-${VERSION}-linux-aarch64"
chmod 755 "${OUT_DIR}/blvm-ui-next-${VERSION}-linux-aarch64"

cp -f "${BIN_WINDOWS_X86_64}" "${OUT_DIR}/blvm-ui-next-${VERSION}-windows-x86_64.exe"
chmod 644 "${OUT_DIR}/blvm-ui-next-${VERSION}-windows-x86_64.exe"

if [ -n "${BIN_WINDOWS_DESKTOP_X86_64}" ] && [ -f "${BIN_WINDOWS_DESKTOP_X86_64}" ]; then
  cp -f "${BIN_WINDOWS_DESKTOP_X86_64}" "${OUT_DIR}/commons-node-${VERSION}-windows-x86_64.exe"
  chmod 644 "${OUT_DIR}/commons-node-${VERSION}-windows-x86_64.exe"
fi

if [ -n "${INSTALLER_WINDOWS_X86_64}" ] && [ -f "${INSTALLER_WINDOWS_X86_64}" ]; then
  cp -f "${INSTALLER_WINDOWS_X86_64}" "${OUT_DIR}/CommonsNode-${VERSION}-windows-x86_64-setup.exe"
  chmod 644 "${OUT_DIR}/CommonsNode-${VERSION}-windows-x86_64-setup.exe"
fi

# 2. Self-contained archives (binary + web/ + geo/zone.tab + LICENSE + README.md + SHA256SUMS)
stage_bundle() {
  local platform="$1"
  local bin_src="$2"
  local bin_name="$3"
  local dir="${WORK_DIR}/bundle-${platform}/blvm-ui-${TAG}-${platform}"
  mkdir -p "${dir}/web" "${dir}/geo"
  cp -f "${bin_src}" "${dir}/${bin_name}"
  if [[ "${bin_name}" != *.exe ]]; then
    chmod 755 "${dir}/${bin_name}"
  fi
  if [[ "${platform}" == windows-* ]] && [ -n "${BIN_WINDOWS_DESKTOP_X86_64}" ] && [ -f "${BIN_WINDOWS_DESKTOP_X86_64}" ]; then
    cp -f "${BIN_WINDOWS_DESKTOP_X86_64}" "${dir}/commons-node.exe"
  fi
  cp -a "${WEB_DIST}/." "${dir}/web/"
  cp -f "${REPO_ROOT}/geo/zone.tab" "${dir}/geo/zone.tab"
  if [ "${GEOIP_BUNDLED}" = "true" ] && [ -n "${GEOIP_FILE}" ] && [ -f "${GEOIP_FILE}" ]; then
    cp -f "${GEOIP_FILE}" "${dir}/geo/dbip-country-lite.mmdb"
  fi
  cp -f "${REPO_ROOT}/LICENSE" "${dir}/LICENSE"
  cp -f "${REPO_ROOT}/README.md" "${dir}/README.md"

  local sum_file="${OUT_DIR}/SHA256SUMS-blvm-ui-${platform}"
  (
    cd "${dir}"
    if [[ "${platform}" == windows-* ]] && [ -f "commons-node.exe" ]; then
      sha256sum "${bin_name}" "commons-node.exe" > "${sum_file}"
    else
      sha256sum "${bin_name}" > "${sum_file}"
    fi
  )
  cp -f "${sum_file}" "${dir}/SHA256SUMS-blvm-ui-${platform}"

  if [[ "${platform}" == windows-* ]]; then
    local archive="${OUT_DIR}/blvm-ui-${TAG}-${platform}.zip"
    (
      cd "${WORK_DIR}/bundle-${platform}"
      zip -q -r "${archive}" "blvm-ui-${TAG}-${platform}"
    )
    echo "Created ${archive}"
  else
    local archive="${OUT_DIR}/blvm-ui-${TAG}-${platform}.tar.gz"
    tar --owner=0 --group=0 -czf "${archive}" -C "${WORK_DIR}/bundle-${platform}" "blvm-ui-${TAG}-${platform}"
    echo "Created ${archive}"
  fi
}

stage_bundle "linux-x86_64" "${BIN_LINUX_X86_64}" "blvm-ui-next"
stage_bundle "linux-aarch64" "${BIN_LINUX_AARCH64}" "blvm-ui-next"
stage_bundle "windows-x86_64" "${BIN_WINDOWS_X86_64}" "blvm-ui-next.exe"

# Helper: write packaged systemd unit pointing to /usr/bin/blvm-ui-next and /usr/share/blvm-ui/web
write_packaged_service() {
  local dest="$1"
  mkdir -p "$(dirname "${dest}")"
  sed \
    -e 's|^ExecStart=/usr/local/bin/blvm-ui-next$|ExecStart=/usr/bin/blvm-ui-next|' \
    -e '/^Environment=BLVM_UI_MODE=managed$/a Environment=BLVM_UI_WEB_DIR=/usr/share/blvm-ui/web' \
    "${REPO_ROOT}/deploy/blvm-ui.service" > "${dest}"
  chmod 644 "${dest}"
}

populate_linux_tree() {
  local root="$1"
  local bin_src="$2"
  mkdir -p \
    "${root}/usr/bin" \
    "${root}/usr/share/blvm-ui/web" \
    "${root}/usr/share/blvm-ui/geo" \
    "${root}/usr/share/doc/blvm-ui" \
    "${root}/usr/share/licenses/blvm-ui" \
    "${root}/usr/lib/systemd/system" \
    "${root}/usr/lib/sysusers.d"
  cp -f "${bin_src}" "${root}/usr/bin/blvm-ui-next"
  chmod 755 "${root}/usr/bin/blvm-ui-next"
  cp -a "${WEB_DIST}/." "${root}/usr/share/blvm-ui/web/"
  cp -f "${REPO_ROOT}/geo/zone.tab" "${root}/usr/share/blvm-ui/geo/zone.tab"
  if [ "${GEOIP_BUNDLED}" = "true" ] && [ -n "${GEOIP_FILE}" ] && [ -f "${GEOIP_FILE}" ]; then
    cp -f "${GEOIP_FILE}" "${root}/usr/share/blvm-ui/geo/dbip-country-lite.mmdb"
    chmod 644 "${root}/usr/share/blvm-ui/geo/dbip-country-lite.mmdb"
  fi
  cp -f "${REPO_ROOT}/README.md" "${root}/usr/share/doc/blvm-ui/README.md"
  cp -f "${REPO_ROOT}/LICENSE" "${root}/usr/share/licenses/blvm-ui/LICENSE"
  write_packaged_service "${root}/usr/lib/systemd/system/blvm-ui.service"
  cp -f "${REPO_ROOT}/deploy/blvm-ui.sysusers" "${root}/usr/lib/sysusers.d/blvm-ui.conf"
  chmod 644 "${root}/usr/lib/sysusers.d/blvm-ui.conf"
}

# 3. Debian packages (.deb)
build_deb() {
  local deb_arch="$1"
  local bin_src="$2"
  local pkg_dir="${WORK_DIR}/deb-${deb_arch}"
  mkdir -p "${pkg_dir}/DEBIAN"
  populate_linux_tree "${pkg_dir}" "${bin_src}"
  cp -f "${REPO_ROOT}/deploy/debian/postinst" "${pkg_dir}/DEBIAN/postinst"
  cp -f "${REPO_ROOT}/deploy/debian/postrm" "${pkg_dir}/DEBIAN/postrm"
  chmod 755 "${pkg_dir}/DEBIAN/postinst" "${pkg_dir}/DEBIAN/postrm"
  cat > "${pkg_dir}/DEBIAN/control" <<EOF
Package: blvm-ui
Version: ${VERSION}
Section: net
Priority: optional
Architecture: ${deb_arch}
Maintainer: Bitcoin Commons Team <team@btcdecoded.org>
Description: Commons Node - operator console for Bitcoin Commons nodes
 Local web console for BLVM, its forks, and other nodes following the
 Bitcoin Commons specification or governance model. Installs blvm-ui-next,
 its web frontend under /usr/share/blvm-ui/web, and blvm-ui.service (disabled).
Homepage: https://thebitcoincommons.org/
EOF
  chmod 644 "${pkg_dir}/DEBIAN/control"
  local out="${OUT_DIR}/blvm-ui_${VERSION}_${deb_arch}.deb"
  dpkg-deb --root-owner-group --build "${pkg_dir}" "${out}"
  echo "Created ${out}"
}

build_deb "amd64" "${BIN_LINUX_X86_64}"
build_deb "arm64" "${BIN_LINUX_AARCH64}"

# 4. Arch Linux payload packages (.pkg.tar.gz)
build_arch() {
  local arch="$1"
  local bin_src="$2"
  local pkg_dir="${WORK_DIR}/arch-${arch}"
  populate_linux_tree "${pkg_dir}" "${bin_src}"
  cp -f "${REPO_ROOT}/deploy/blvm-ui.install" "${pkg_dir}/.INSTALL"
  chmod 644 "${pkg_dir}/.INSTALL"
  # pacman rejects hyphens in pkgver, so 0.2.8-rc.1 becomes 0.2.8.rc.1-1.
  local pkgver_arch="${VERSION//-/.}-1"
  local pkg_size
  pkg_size="$(du -sb "${pkg_dir}" | awk '{print $1}')"
  cat > "${pkg_dir}/.PKGINFO" <<EOF
pkgname = blvm-ui
pkgbase = blvm-ui
pkgver = ${pkgver_arch}
pkgdesc = Commons Node - operator console for Bitcoin Commons nodes
url = https://btcdecoded.org
builddate = $(date +%s)
packager = Bitcoin Commons Team <team@btcdecoded.org>
size = ${pkg_size}
arch = ${arch}
license = MIT
EOF
  chmod 644 "${pkg_dir}/.PKGINFO"
  local out="${OUT_DIR}/blvm-ui-${VERSION}-${arch}.pkg.tar.gz"
  tar --owner=0 --group=0 -czf "${out}" -C "${pkg_dir}" .PKGINFO .INSTALL usr
  if command -v pacman >/dev/null 2>&1; then
    pacman -Qp "${out}" >/dev/null
  fi
  echo "Created ${out}"
}

build_arch "x86_64" "${BIN_LINUX_X86_64}"
build_arch "aarch64" "${BIN_LINUX_AARCH64}"

# 5. RPM packages (.rpm)
build_rpm() {
  local rpm_arch="$1"
  local bin_src="$2"
  local top="${WORK_DIR}/rpm-${rpm_arch}"
  local stage="${top}/STAGE"
  mkdir -p "${top}/BUILD" "${top}/RPMS" "${top}/SOURCES" "${top}/SPECS" "${top}/SRPMS" "${stage}"
  populate_linux_tree "${stage}" "${bin_src}"

  cat > "${top}/SPECS/blvm-ui.spec" <<EOF
%define __os_install_post %{nil}
%define _enable_debug_packages 0
%define debug_package %{nil}

Name:           blvm-ui
Version:        ${VERSION}
Release:        1
Summary:        Commons Node - operator console for Bitcoin Commons nodes
License:        MIT
URL:            https://thebitcoincommons.org/
AutoReqProv:    no

%description
Local web console for BLVM, its forks, and other nodes following the
Bitcoin Commons specification or governance model. Installs blvm-ui-next,
its web frontend under /usr/share/blvm-ui/web, and blvm-ui.service (disabled).

%install
cp -a "${stage}/." "%{buildroot}/"

%post
if command -v systemd-sysusers >/dev/null 2>&1; then
  systemd-sysusers blvm-ui.conf >/dev/null 2>&1 || systemd-sysusers /usr/lib/sysusers.d/blvm-ui.conf >/dev/null 2>&1 || true
fi
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload >/dev/null 2>&1 || true
fi

%postun
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload >/dev/null 2>&1 || true
fi

%files
/usr/bin/blvm-ui-next
/usr/share/blvm-ui
/usr/share/doc/blvm-ui/README.md
/usr/share/licenses/blvm-ui/LICENSE
/usr/lib/systemd/system/blvm-ui.service
/usr/lib/sysusers.d/blvm-ui.conf
EOF

  rpmbuild \
    --define "_topdir ${top}" \
    --target "${rpm_arch}-linux" \
    -bb "${top}/SPECS/blvm-ui.spec"

  local built
  built="$(find "${top}/RPMS" -name '*.rpm' | head -n 1)"
  if [ -z "${built}" ] || [ ! -f "${built}" ]; then
    echo "ERROR: rpmbuild did not produce an RPM for ${rpm_arch}" >&2
    exit 1
  fi
  local out="${OUT_DIR}/blvm-ui-${VERSION}-1.${rpm_arch}.rpm"
  cp -f "${built}" "${out}"
  echo "Created ${out}"
}

if command -v rpmbuild >/dev/null 2>&1; then
  build_rpm "x86_64" "${BIN_LINUX_X86_64}"
  build_rpm "aarch64" "${BIN_LINUX_AARCH64}"
elif [ "${REQUIRE_RPM}" = "1" ]; then
  echo "ERROR: rpmbuild not found (install rpm or pass REQUIRE_RPM=0 for local dry-run)" >&2
  exit 1
else
  echo "WARN: rpmbuild not found; skipping RPMs because REQUIRE_RPM=${REQUIRE_RPM}"
fi

# 6. Linux packages checksum list
(
  cd "${OUT_DIR}"
  : > SHA256SUMS-linux-packages.txt
  shopt -s nullglob
  pkgs=(./*.deb ./*.rpm ./*.pkg.tar.gz)
  if [ "${#pkgs[@]}" -gt 0 ]; then
    sha256sum "${pkgs[@]#./}" | LC_ALL=C sort -k2 > SHA256SUMS-linux-packages.txt
  fi
)

# 7. Build configuration metadata
cat > "${OUT_DIR}/blvm-ui-${TAG}-build-config.json" <<EOF
{
  "product": "Commons Node",
  "repository": "BTCDecoded/blvm-ui",
  "tag": "${TAG}",
  "version": "${VERSION}",
  "commit": "${SOURCE_COMMIT}",
  "built_at_utc": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "run_url": "${RUN_URL}",
  "targets": [
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc"
  ],
  "geoip_bundled": ${GEOIP_BUNDLED},
  "signed": false
}
EOF

# 8. Master checksums.sha256 covering every regular file in OUT_DIR
(
  cd "${OUT_DIR}"
  shopt -s nullglob
  files=()
  for entry in *; do
    if [ -f "${entry}" ] && [ "${entry}" != "checksums.sha256" ]; then
      files+=("${entry}")
    fi
  done
  if [ "${#files[@]}" -eq 0 ]; then
    echo "ERROR: no artifacts generated in ${OUT_DIR}" >&2
    exit 1
  fi
  sha256sum -- "${files[@]}" | LC_ALL=C sort -k2 > "${WORK_DIR}/checksums.sha256"
  mv "${WORK_DIR}/checksums.sha256" "${OUT_DIR}/checksums.sha256"
  sha256sum -c checksums.sha256
)

echo "=== Release artifacts ready (${OUT_DIR}) ==="
ls -lh "${OUT_DIR}"
