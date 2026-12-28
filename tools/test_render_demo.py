from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET


RENDER_DEMO = Path(__file__).with_name("render-demo.py")
SVG_NS = {"svg": "http://www.w3.org/2000/svg"}


class RenderDemoTests(unittest.TestCase):
    def test_title_and_report_text_survive_xml_escaping(self):
        title = 'A & B'
        report = 'x < y & z'
        with tempfile.TemporaryDirectory() as directory:
            capture = Path(directory) / "capture.txt"
            output = Path(directory) / "demo.svg"
            capture.write_text(report + "\n", encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(RENDER_DEMO), str(output), "--input",
                 str(capture), "--title", title],
                capture_output=True, text=True, check=False, timeout=10,
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            root = ET.parse(output).getroot()
            visible = ["".join(node.itertext()).strip()
                       for node in root.findall("svg:text", SVG_NS)]
            self.assertIn(title, visible)
            self.assertIn(report, visible)
