import hashlib
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
import zipfile

from check_release import TARGETS, check_assets, check_tag


class ReleaseChecks(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.tag = "v1.2.3"

    def test_tag_matches_manifest(self):
        manifest = self.root / "Cargo.toml"
        manifest.write_text('[package]\nversion = "1.2.3"\n')
        check_tag(self.tag, manifest)
        for tag in ("v1.2.4", "1.2.3", "v1.2.3-rc1"):
            with self.assertRaises(ValueError):
                check_tag(tag, manifest)

    def bundle(self, target, binary=True):
        stem = f"cargo-depcheck-{self.tag}-{target}"
        windows = "windows" in target
        archive = self.root / (stem + (".zip" if windows else ".tar.gz"))
        files = ["cargo-depcheck." + ext for ext in ("1", "bash", "fish", "zsh", "elvish", "powershell")]
        if binary:
            files.append("cargo-depcheck.exe" if windows else "cargo-depcheck")
        if windows:
            with zipfile.ZipFile(archive, "w") as z:
                for name in files:
                    z.writestr(name, b"x")
        else:
            with tarfile.open(archive, "w:gz") as t:
                for name in files:
                    entry = tarfile.TarInfo(name)
                    entry.size = 1
                    t.addfile(entry, io.BytesIO(b"x"))
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        (self.root / (stem + ".sha256")).write_text(f"{digest}  {archive.name}\n")
        return archive

    def test_matrix_and_corruption(self):
        with self.assertRaises(FileNotFoundError):
            check_assets(self.tag, self.root)
        for target in TARGETS:
            self.bundle(target)
        check_assets(self.tag, self.root)
        self.bundle(TARGETS[0], binary=False)
        with self.assertRaisesRegex(ValueError, "missing"):
            check_assets(self.tag, self.root)
        self.bundle(TARGETS[0]).write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "Checksum mismatch"):
            check_assets(self.tag, self.root)
