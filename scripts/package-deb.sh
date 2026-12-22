#!/usr/bin/env bash
set -euo pipefail
umask 022
export LC_ALL=C

if [[ $# -lt 2 || $# -gt 3 ]]; then
    printf 'Usage: %s BINARY OUTPUT_DIRECTORY [THIRD_PARTY_NOTICES]\n' "$0" >&2
    exit 2
fi

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
binary=$(realpath -e -- "$1")
output=$(realpath -m -- "$2")
[[ -f "$binary" && -x "$binary" ]] || { printf 'Expected an executable binary.\n' >&2; exit 1; }
if [[ $(dpkg --print-architecture) != amd64 ]] ||
    ! readelf -h -- "$binary" | grep -F 'Advanced Micro Devices X86-64' >/dev/null; then
    printf 'Expected an amd64 ELF binary on an amd64 packaging host.\n' >&2
    exit 1
fi

if [[ -n ${3:-} ]]; then
    notices=$(realpath -e -- "$3")
    [[ -f "$notices" && -s "$notices" ]] || { printf 'Expected nonempty third-party notices.\n' >&2; exit 1; }
fi

version=$(python3 "$root/scripts/release-metadata.py")
version=${version/-alpha./~alpha.}
export SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct)}
[[ "$SOURCE_DATE_EPOCH" =~ ^[0-9]+$ ]] || { printf 'Expected an integer SOURCE_DATE_EPOCH.\n' >&2; exit 1; }

stage=$(mktemp -d)
trap 'rm -rf -- "$stage"; if [[ -n ${candidate:-} ]]; then rm -f -- "$candidate"; fi' EXIT
package="$stage/debian/magenta"
doc="$package/usr/share/doc/magenta"
install -d -m 0755 -- "$package/DEBIAN" "$package/usr/bin" "$doc" \
    "$package/usr/share/applications" "$package/usr/share/icons/hicolor/scalable/apps" \
    "$stage/debian"
install -m 0755 -- "$binary" "$package/usr/bin/magenta"
install -m 0644 -- "$root/packaging/linux/magenta-1.desktop" "$package/usr/share/applications/magenta-1.desktop"
sed 's/currentColor/#b62472/g' "$root/crates/desktop/assets/icons/magenta.svg" \
    > "$package/usr/share/icons/hicolor/scalable/apps/magenta-1.svg"
install -m 0644 -- "$root/LICENSE" "$doc/copyright"
gzip -n -c -- "$root/CHANGELOG.md" > "$doc/changelog.gz"
if [[ -n ${notices:-} ]]; then
    install -m 0644 -- "$notices" "$doc/THIRD-PARTY-NOTICES.txt"
fi

# dpkg-shlibdeps needs a source control stanza even for direct dpkg-deb builds.
cat > "$stage/debian/control" <<'EOF'
Source: magenta
Section: utils
Priority: optional

Package: magenta
Architecture: any
Description: Native AI chat and project workbench
EOF
linked=$(cd -- "$stage" && dpkg-shlibdeps -O "-e$package/usr/bin/magenta")
[[ "$linked" == shlibs:Depends=* ]] || { printf 'Could not resolve ELF runtime dependencies.\n' >&2; exit 1; }
depends=$(python3 - "${linked#shlibs:Depends=}" "$root/packaging/linux/runtime-dependencies.txt" <<'PY'
from pathlib import Path
import re
import sys

linked = sys.argv[1].split(", ")
covered = {re.split(r"\s|:", package, maxsplit=1)[0] for package in linked}
manual = [
    line for line in Path(sys.argv[2]).read_text().splitlines()
    if line and not line.startswith("#") and line.split()[0] not in covered
]
print(", ".join(linked + manual))
PY
)
size=$(du -sk --apparent-size -- "$package/usr" | cut -f1)

cat > "$package/DEBIAN/control" <<EOF
Package: magenta
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Magenta maintainers <arapsum@users.noreply.github.com>
Installed-Size: $size
Depends: $depends
Recommends: bubblewrap, fonts-dejavu-core, gnome-keyring
Homepage: https://github.com/arapsum/magenta
Description: Native AI chat and project workbench
 Magenta is an experimental desktop client for conversations and reviewed
 work on local projects. It stores conversation history on this computer.
EOF

# Normalize ownership and timestamps without requiring a privileged builder.
find "$package" -exec touch -h --date="@$SOURCE_DATE_EPOCH" {} +
mkdir -p -- "$output"
destination="$output/magenta_${version}_amd64.deb"
candidate=$(mktemp -- "$output/.magenta-package.XXXXXX")
dpkg-deb --root-owner-group --uniform-compression --threads-max=1 -Zzstd -z9 \
    --build "$package" "$candidate" >&2
chmod 0644 -- "$candidate"
mv -T -- "$candidate" "$destination"
printf '%s\n' "$destination"
