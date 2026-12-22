#!/usr/bin/env python3
"""Verify the .deb payload and describe its Cargo and native dependencies."""

import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import subprocess
import tarfile
import tomllib
from urllib.parse import quote


ROOT = Path(__file__).resolve().parents[1]
PAYLOAD = {
    "usr/bin/magenta": 0o755,
    "usr/share/applications/magenta-1.desktop": 0o644,
    "usr/share/doc/magenta/changelog.gz": 0o644,
    "usr/share/doc/magenta/copyright": 0o644,
    "usr/share/doc/magenta/THIRD-PARTY-NOTICES.txt": 0o644,
    "usr/share/icons/hicolor/scalable/apps/magenta-1.svg": 0o644,
}


def assert_expected(condition, message):
    if not condition:
        raise SystemExit(message)


def sha256(stream):
    return hashlib.file_digest(stream, "sha256").hexdigest()


def file_sha256(path):
    with path.open("rb") as stream:
        return sha256(stream)


def archive_fields(package, tar_option, expected):
    directories = {parent.as_posix() for name in expected for parent in PurePosixPath(name).parents}
    hashes = {}
    with subprocess.Popen(["dpkg-deb", tar_option, package], stdout=subprocess.PIPE) as command:
        with tarfile.open(fileobj=command.stdout, mode="r|") as archive:
            for entry in archive:
                name = PurePosixPath(entry.name).as_posix()
                assert_expected(entry.uid == entry.gid == 0, f"{name} must be owned by root.")
                if entry.isdir() and name in directories:
                    assert_expected(entry.mode == 0o755, f"Unexpected directory mode on {name}.")
                    continue
                assert_expected(
                    entry.isfile() and name in expected and name not in hashes,
                    f"Unexpected or duplicate archive entry: {name}",
                )
                assert_expected(entry.mode == expected[name], f"Unexpected mode on {name}.")
                assert_expected(entry.size > 0, f"Archive member is empty: {name}")
                with archive.extractfile(entry) as contents:
                    hashes[name] = sha256(contents)
        # Consume padding before checking the dpkg exit status.
        command.stdout.read()
        assert_expected(command.wait() == 0, f"Could not read archive from {package}.")
    assert_expected(hashes.keys() == expected.keys(), "Package files are missing.")
    return hashes


def audit_package(package, binary, version):
    contents = archive_fields(package, "--fsys-tarfile", PAYLOAD)
    archive_fields(package, "--ctrl-tarfile", {"control": 0o644})
    assert_expected(contents["usr/bin/magenta"] == file_sha256(binary), "Packaged ELF differs from the audited binary.")
    readelf = subprocess.check_output(["readelf", "-W", "-d", "-l", binary], text=True)
    assert_expected("(RPATH)" not in readelf and "(RUNPATH)" not in readelf, "Unexpected ELF library search path.")
    stack = next((line.split() for line in readelf.splitlines() if "GNU_STACK" in line), [])
    assert_expected(bool(stack) and "E" not in stack[-2], "The ELF must declare a non-executable stack.")
    metadata = subprocess.check_output(["dpkg-deb", "-f", package], text=True)
    fields = dict(line.split(": ", 1) for line in metadata.splitlines() if ": " in line and not line.startswith(" "))
    assert_expected(fields.get("Package") == "magenta", "Unexpected Debian package name.")
    assert_expected(fields.get("Version") == version.replace("-alpha.", "~alpha."), "Package version differs from the Alpha tag.")
    assert_expected(fields.get("Architecture") == "amd64", "Expected an amd64 package.")
    assert_expected(bool(fields.get("Depends")), "Runtime dependencies are missing.")
    assert_expected(
        "bubblewrap" in fields.get("Recommends", "").split(", ") and "bubblewrap" not in fields["Depends"],
        "Bubblewrap must be recommended and optional.",
    )
    return contents, fields


def component(ref, name, version, kind, **extra):
    return {"bom-ref": ref, "type": kind, "name": name, "version": version, **extra}


def property_value(name, value):
    return {"name": name, "value": value}


def hash_value(value):
    return [{"alg": "SHA-256", "content": value}]


def cargo_component(dependency, digest=None):
    name, version, source = (dependency[key] for key in ("name", "version", "source"))
    entry = component(
        f"cargo:{source}:{name}@{version}", name, version, "library",
        properties=[
            property_value("magenta:cargo:source", source),
            property_value("magenta:cargo:kind", dependency.get("kind", "runtime")),
        ],
    )
    if source == "crates.io":
        entry["purl"] = f"pkg:cargo/{quote(name, safe='')}@{quote(version, safe='')}"
    if digest:
        entry.update(type="application", hashes=hash_value(digest))
    return entry


def sbom(package, version, payload, fields, inventory):
    packages = json.loads(inventory.read_text(encoding="utf-8"))["packages"]
    roots = [index for index, crate in enumerate(packages) if crate.get("root")]
    assert_expected(len(roots) == 1 and len(packages) > 1, "Expected the packaged binary's embedded Cargo graph.")
    root = roots[0]
    assert_expected(
        packages[root]["name"] == "magenta-desktop" and packages[root]["version"] == version,
        "Embedded Cargo root does not match the release.",
    )
    with (ROOT / "packaging/release/native-components.toml").open("rb") as mapping:
        onnx = tomllib.load(mapping)["onnxruntime"]
    ort_crates = [index for index, crate in enumerate(packages) if crate["name"] == "ort-sys"]
    assert_expected(
        len(ort_crates) == 1 and packages[ort_crates[0]]["version"] == onnx["ort-sys"],
        "Review the ONNX Runtime mapping for the ort-sys crate in this build.",
    )

    archive = component(
        "magenta:deb", "magenta", fields["Version"], "application",
        purl=f"pkg:deb/ubuntu/magenta@{quote(fields['Version'], safe='')}?arch=amd64&distro=noble",
        hashes=hash_value(file_sha256(package)),
        properties=[property_value(f"magenta:deb:{key.lower()}", fields[key]) for key in ("Depends", "Recommends")],
    )
    rust = [cargo_component(crate, payload["usr/bin/magenta"] if index == root else None)
            for index, crate in enumerate(packages)]
    rust_refs = [entry["bom-ref"] for entry in rust]
    assert_expected(len(set(rust_refs)) == len(rust_refs), "Duplicate components in Cargo inventory.")
    native = component(
        "magenta:onnxruntime", "ONNX Runtime", onnx["version"], "library",
        purl=f"pkg:github/microsoft/onnxruntime@{onnx['version']}",
        properties=[property_value("magenta:onnxruntime:source-commit", onnx["source-commit"]),
                    property_value("magenta:onnxruntime:archive-sha256", onnx["archive-sha256"])],
    )
    edges = [{"ref": archive["bom-ref"], "dependsOn": [rust_refs[root]]}]
    for index, crate in enumerate(packages):
        references = crate.get("dependencies", [])
        assert_expected(
            all(isinstance(dep, int) and 0 <= dep < len(rust) for dep in references),
            "Invalid dependency index in embedded Cargo graph.",
        )
        targets = {rust_refs[dep] for dep in references}
        if index == ort_crates[0]:
            targets.add(native["bom-ref"])
        edges.append({"ref": rust_refs[index], "dependsOn": sorted(targets)})
    edges.append({"ref": native["bom-ref"], "dependsOn": []})
    return {
        "$schema": "http://cyclonedx.org/schema/bom-1.6.schema.json",
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "version": 1,
        "metadata": {"component": archive},
        "components": rust + [native],
        "dependencies": edges,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("version", help="Application version from the Alpha tag")
    parser.add_argument("--inventory", type=Path, help="JSON extracted with rust-audit-info")
    parser.add_argument("--sbom", type=Path, help="Write a CycloneDX 1.6 JSON document")
    args = parser.parse_args()
    if (args.inventory is None) != (args.sbom is None):
        parser.error("--inventory and --sbom must be provided together")
    payload, fields = audit_package(args.package, args.binary, args.version)
    if args.inventory is not None:
        bom = sbom(args.package, args.version, payload, fields, args.inventory)
        args.sbom.write_text(json.dumps(bom, indent=2) + "\n", encoding="utf-8")
    print(f"Verified package layout and executable: {args.package}")


if __name__ == "__main__":
    main()
