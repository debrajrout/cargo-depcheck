"""Validate release metadata and downloaded archives without extracting them."""

import argparse
import hashlib
from pathlib import Path
import re
import tarfile
import tomllib
import zipfile

TARGETS = (
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
    "x86_64-pc-windows-msvc",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
)


def check_tag(tag, manifest):
    version = tomllib.loads(manifest.read_text(encoding="utf-8"))["package"]["version"]
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag) or tag != f"v{version}":
        raise ValueError(f"Expected stable tag v{version}, got {tag!r}")


def check_assets(tag, directory):
    for target in TARGETS:
        stem = f"cargo-depcheck-{tag}-{target}"
        windows = "windows" in target
        archive = directory / (stem + (".zip" if windows else ".tar.gz"))
        digest = (directory / (stem + ".sha256")).read_text().split()
        with archive.open("rb") as stream:
            actual = hashlib.file_digest(stream, "sha256").hexdigest()
        if not digest or digest[0].lower() != actual:
            raise ValueError(f"Checksum mismatch for {archive.name}")
        if windows:
            with zipfile.ZipFile(archive) as bundle:
                files = {Path(f.filename).name for f in bundle.infolist() if f.file_size}
        else:
            with tarfile.open(archive, "r:gz") as bundle:
                files = {Path(f.name).name for f in bundle if f.isfile() and f.size}
        required = {"cargo-depcheck.exe" if windows else "cargo-depcheck", "cargo-depcheck.1"}
        required.update(f"cargo-depcheck.{s}" for s in ("bash", "fish", "zsh", "elvish", "powershell"))
        if missing := required - files:
            raise ValueError(f"{archive.name} missing {sorted(missing)}")
        print(f"Verified {archive.name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("tag")
    parser.add_argument("--assets", type=Path)
    args = parser.parse_args()
    check_tag(args.tag, Path("Cargo.toml"))
    if args.assets:
        check_assets(args.tag, args.assets)
