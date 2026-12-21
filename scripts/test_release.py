import tempfile
import unittest
from pathlib import Path

import release


class ReleaseTests(unittest.TestCase):
    def test_bump_highest_stable_version(self):
        tags = ["1.0.9", "v1.0.10", "v2.0.0-beta", "nightly"]
        self.assertEqual(release.next_version("0.1.0", tags), "1.0.11")
        self.assertEqual(release.next_version("1.1.1", tags), "1.1.2")
        self.assertEqual(release.next_version("1.1.1", tags, "2.0.0"), "2.0.0")

    def test_reject_invalid_or_reused_versions(self):
        for version in ["", "1.0", "1.0.2", "1.0.1", "01.2.3", "1.0.65536"]:
            with self.subTest(version=version), self.assertRaises(ValueError):
                release.next_version("1.0.1", ["1.0.2"], version)

    def test_only_change_app_versions(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            manifest = folder / "Cargo.toml"
            lock = folder / "Cargo.lock"
            manifest.write_bytes(b'[package]\r\nname = "translate"\r\nversion = "0.1.0"\r\n')
            dependency = b'[[package]]\nname = "dependency"\nversion = "0.1.0"\n'
            lock.write_bytes(dependency + b'[[package]]\nname = "translate"\nversion = "0.1.0"\n')
            release.update_versions(folder, "1.0.2")
            self.assertEqual(release.project_version(folder), "1.0.2")
            self.assertTrue(lock.read_bytes().startswith(dependency))
            self.assertIn(b'\r\nversion = "1.0.2"\r\n', manifest.read_bytes())
            lock.write_bytes(dependency)
            with self.assertRaises(ValueError):
                release.project_version(folder)


if __name__ == "__main__":
    unittest.main()
