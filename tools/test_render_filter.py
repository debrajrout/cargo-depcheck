from __future__ import annotations

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET


RENDER_DEMO = Path(__file__).with_name("render-demo.py")


class RenderFilterTests(unittest.TestCase):
    def run_renderer(
        self, output: Path, capture: str
    ) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, str(RENDER_DEMO), str(output), "--strip", "^Loading$"],
            input=capture,
            text=True,
            capture_output=True,
            check=False,
        )

    def test_removed_capture_keeps_existing_output(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "demo.svg"
            original = b'<svg xmlns="http://www.w3.org/2000/svg"/>\n'
            output.write_bytes(original)

            result = self.run_renderer(output, "Loading\n")

            self.assertEqual(result.returncode, 1)
            self.assertIn("no visible lines remain", result.stderr)
            self.assertEqual(output.read_bytes(), original)

    def test_removed_capture_does_not_create_output(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "demo.svg"

            result = self.run_renderer(output, "\nLoading\n   \n")

            self.assertEqual(result.returncode, 1)
            self.assertIn("no visible lines remain", result.stderr)
            self.assertFalse(output.exists())

    def test_filtered_capture_renders_remaining_text(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "demo.svg"

            result = self.run_renderer(output, "Loading\nDependencies ready\n")

            self.assertEqual(result.returncode, 0, result.stderr)
            image = ET.parse(output)
            text = list(image.getroot().itertext())
            self.assertIn("Dependencies ready", text)
            self.assertNotIn("Loading", text)
