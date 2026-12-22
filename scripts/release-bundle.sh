#!/usr/bin/env bash
set -euo pipefail
umask 022
export LC_ALL=C

if [[ $# != 2 ]]; then
    printf 'Usage: %s TAG OUTPUT_DIRECTORY\n' "$0" >&2
    exit 2
fi

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd -- "$root"
if [[ $(. /etc/os-release; printf '%s:%s' "$ID" "$VERSION_ID") != ubuntu:24.04 ]] ||
    [[ $(dpkg --print-architecture) != amd64 ]]; then
    printf 'Build release bundles on Ubuntu 24.04 amd64.\n' >&2
    exit 1
fi

tag=$1
output=$(realpath -m -- "$2")
mkdir -p -- "$output/assets" "$output/audit"
version=$(python3 scripts/release-metadata.py --tag "$tag" --output "$output/assets")
source_commit=$(git rev-parse HEAD)
export SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)
printf '%s\n' "$source_commit" > "$output/audit/source-commit.txt"

target=x86_64-unknown-linux-gnu
build_dir="$root/target/alpha-release"
binary="$build_dir/$target/release/magenta"
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT

cargo audit --file Cargo.lock --db "$scratch/advisory-db" --json > "$output/audit/cargo-lock.json"
cargo auditable build --locked --release --target "$target" --target-dir "$build_dir" \
    --package magenta-desktop --bin magenta
rust-audit-info "$binary" > "$output/audit/embedded-cargo-dependencies.json"
cargo audit --db "$scratch/advisory-db" --no-fetch --json bin "$binary" > "$output/audit/cargo-binary.json"
git -C "$scratch/advisory-db" rev-parse HEAD > "$output/audit/rustsec-db-revision.txt"

notices="$output/assets/THIRD-PARTY-NOTICES.txt"
cargo about generate --locked --fail --manifest-path crates/desktop/Cargo.toml \
    --config packaging/release/about.toml packaging/release/notices.hbs > "$notices"
cargo metadata --locked --format-version 1 --filter-platform "$target" > "$scratch/cargo-metadata.json"
python3 - "$scratch/cargo-metadata.json" >> "$notices" <<'PY'
import json
from pathlib import Path
import sys

metadata = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
for crate, files in (
    ("gpui-kit-assets", ("LICENSE-LUCIDE",)),
    ("ratex-katex-fonts", ("fonts/FONT_NOTICE.txt", "fonts/OFL.txt")),
):
    matches = [package for package in metadata["packages"] if package["name"] == crate]
    if len(matches) != 1:
        sys.exit(f"Review the bundled asset notices for {crate}.")
    package = matches[0]
    source = Path(package["manifest_path"]).parent
    for filename in files:
        print(f"\n{crate} {package['version']} · {filename}\n")
        print((source / filename).read_text(encoding="utf-8"))
PY
onnx_commit=$(python3 - <<'PY'
import tomllib
with open("packaging/release/native-components.toml", "rb") as native:
    print(tomllib.load(native)["onnxruntime"]["source-commit"])
PY
)
[[ "$onnx_commit" =~ ^[0-9a-f]{40}$ ]] || { printf 'Expected a pinned ONNX Runtime source commit.\n' >&2; exit 1; }
onnx_source="https://raw.githubusercontent.com/microsoft/onnxruntime/$onnx_commit"
{
    printf '\nONNX Runtime, bundled by ort-sys\nSource and pinned version: %s\n\n' \
        "https://github.com/microsoft/onnxruntime/tree/$onnx_commit"
    curl --fail --silent --show-error --max-time 60 --proto '=https' "$onnx_source/LICENSE"
    printf '\nONNX Runtime notices for upstream components\n\n'
    curl --fail --silent --show-error --max-time 60 --proto '=https' "$onnx_source/ThirdPartyNotices.txt"
} >> "$notices"

desktop-file-validate packaging/linux/magenta-1.desktop
package=$(scripts/package-deb.sh "$binary" "$output/assets" "$notices")
sbom="${package%.deb}.cdx.json"
python3 scripts/release-audit-package.py "$package" "$binary" "$version" \
    --inventory "$output/audit/embedded-cargo-dependencies.json" --sbom "$sbom"

dpkg-deb -I "$package" > "$output/audit/package-control.txt"
dpkg-deb -c "$package" > "$output/audit/package-files.txt"
readelf -W -d -l "$binary" > "$output/audit/elf.txt"
dpkg --compare-versions "${version/-alpha./~alpha.}" lt "${version%-alpha.*}"
(
    cd -- "$output/assets"
    sha256sum -- "${package##*/}" "${sbom##*/}" CHANGELOG.md KNOWN-LIMITATIONS.md \
        THIRD-PARTY-NOTICES.txt > SHA256SUMS
)
