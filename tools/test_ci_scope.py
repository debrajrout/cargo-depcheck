import subprocess
import unittest
from unittest.mock import patch

from ci_scope import docs_only


class ScopeTests(unittest.TestCase):
    @patch("ci_scope.subprocess.check_output")
    def test_documentation(self, diff):
        diff.return_value = b"README.md\0docs/SCORING.md\0docs-site/src/content/docs/index.mdx\0"
        self.assertTrue(docs_only("base"))
        self.assertIn("base..HEAD", diff.call_args.args[0])

    @patch("ci_scope.subprocess.check_output")
    def test_entire_pr_and_both_sides_of_renames(self, diff):
        diff.side_effect = [b"README.md\0", b"src/main.rs\0docs/example.md\0"]
        self.assertFalse(docs_only("base", "tip"))
        command = diff.call_args.args[0]
        self.assertIn("base...tip", command)
        self.assertIn("--no-renames", command)

    @patch("ci_scope.subprocess.check_output")
    def test_mixed_and_unknown_changes(self, diff):
        for path in ("Cargo.toml", "Cargo.lock", "action.yml", "tests/fixtures/README.md",
                     ".github/workflows/ci.yml", "docs-site/package.json", "tools/check.py",
                     "src/main.rs", "new.md", "docs/example.md\nsrc/main.rs"):
            with self.subTest(path=path):
                diff.return_value = b"README.md\0" + path.encode() + b"\0"
                self.assertFalse(docs_only("base"))

    @patch("ci_scope.subprocess.check_output")
    def test_missing_or_incomplete_diff(self, diff):
        for result in (b"", b"README.md"):
            diff.return_value = result
            self.assertFalse(docs_only("base"))
        diff.side_effect = subprocess.CalledProcessError(128, "git")
        self.assertFalse(docs_only("base"))
