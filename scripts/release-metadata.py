#!/usr/bin/env python3
"""Read the workspace Alpha version and prepare version-specific release notes."""

import argparse
from pathlib import Path
import re
import shutil
import tomllib


ROOT = Path(__file__).resolve().parents[1]


def workspace_version():
    with (ROOT / "Cargo.toml").open("rb") as manifest:
        version = tomllib.load(manifest)["workspace"]["package"]["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+-alpha\.[1-9][0-9]*", version):
        raise SystemExit("Expected an Alpha workspace version such as 0.1.0-alpha.1.")
    return version


def release_documents(directory, version):
    changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    heading = re.compile(rf"^## {re.escape(version)}(?:[ \t]+[^\n]*)?$", re.MULTILINE)
    matches = list(heading.finditer(changelog))
    if len(matches) != 1:
        raise SystemExit(f"Expected exactly one changelog section for {version}.")
    section = re.split(r"^##[ \t]+", changelog[matches[0].end():], maxsplit=1, flags=re.MULTILINE)[0]
    if not section.strip():
        raise SystemExit(f"The changelog section for {version} is empty.")

    directory.mkdir(parents=True, exist_ok=True)
    tag_url = f"https://github.com/arapsum/magenta/blob/v{version}"
    notes = (
        f"# Magenta {version}\n\n"
        f"{section.strip()}\n\n"
        f"[Full Alpha limitations and privacy]({tag_url}/docs/alpha.md)\n"
    )
    (directory / "CHANGELOG.md").write_text(notes, encoding="utf-8")
    shutil.copyfile(ROOT / "docs/alpha.md", directory / "KNOWN-LIMITATIONS.md")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", help="Check the tag against the workspace Alpha version")
    parser.add_argument("--output", type=Path, help="Write the release changelog and limitations")
    args = parser.parse_args()
    version = workspace_version()
    if args.tag is not None and args.tag != f"v{version}":
        parser.error(f"release tag must match the workspace version v{version}")
    if args.output is not None:
        release_documents(args.output, version)
    print(version)


if __name__ == "__main__":
    main()
