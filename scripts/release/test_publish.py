"""Exercise release publication without contacting GitHub or publishing a tag."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


SCRIPT = Path(__file__).with_name("publish.sh").resolve()
ASSETS = (
    "Velorbit-windows-x86_64.msi",
    "Velorbit-macos-universal.dmg",
    "Velorbit-linux-x86_64.AppImage",
    "Velorbit-linux-arm64.AppImage",
    "orqwa-cli-windows-x86_64.zip",
    "orqwa-cli-macos-universal.tar.gz",
    "orqwa-cli-linux-x86_64.tar.gz",
    "orqwa-cli-linux-arm64.tar.gz",
)


def versioned(name, version="0.1.0"):
    app = "orqwa-cli" if name.startswith("orqwa-cli-") else "Velorbit"
    return f"{app}-{version}-{name[len(app) + 1:]}"


class PublishTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / "dist").mkdir()
        for name in ASSETS:
            (self.root / "dist" / name).write_bytes(b"archive")
        self.log = self.root / "calls.jsonl"
        self.env = {
            **os.environ,
            "PATH": f"{self.root}:{os.environ['PATH']}",
            "RELEASE_TAG": "releases/v0.1.0",
            "GH_REPO": "example/ORQWA",
            "RELEASE_COMMIT": "0123456789abcdef0123456789abcdef01234567",
            "GH_TEST_LOG": str(self.log),
            "GH_TEST_STATE": "missing",
            "GH_TEST_FAIL": "",
            "ANDROID_RELEASE": "",
        }
        gh = self.root / "gh"
        gh.write_text('''#!/usr/bin/env python3
import json
import os
import sys

args = sys.argv[1:]
with open(os.environ["GH_TEST_LOG"], "a") as log:
    log.write(json.dumps(args) + "\\n")
if args[1] == os.environ["GH_TEST_FAIL"]:
    sys.exit(1)
if args[1] == "view":
    state = os.environ["GH_TEST_STATE"]
    if state == "missing":
        sys.exit(1)
    print("true" if state == "draft" else "false")
''')
        gh.chmod(0o755)

    def publish(self):
        return subprocess.run(
            ["sh", str(SCRIPT)], cwd=self.root, env=self.env,
            capture_output=True, text=True, check=False,
        )

    def calls(self):
        if not self.log.exists():
            return []
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def test_new_release_uploads_all_archives_before_publishing(self):
        result = self.publish()
        self.assertEqual(result.returncode, 0, result.stderr)
        calls = self.calls()
        self.assertEqual([call[1] for call in calls], ["view", "create", "upload", "edit"])
        # No tag before every build succeeded: publication makes it on the built commit.
        self.assertEqual(
            calls[1][calls[1].index("--target") + 1], self.env["RELEASE_COMMIT"]
        )
        self.assertIn("--generate-notes", calls[1])
        self.assertIn("--draft", calls[1])
        self.assertEqual(
            calls[2][3:-1],
            [f"dist/{versioned(name)}" for name in ASSETS] + ["dist/SHA256SUMS.txt"],
        )
        self.assertIn("--notes-file", calls[1])
        self.assertEqual(calls[2][-1], "--clobber")
        self.assertEqual(calls[3][-1], "--draft=false")
        for call in calls:
            self.assertEqual(call[2], self.env["RELEASE_TAG"])

    def test_each_download_carries_the_release_version(self):
        self.env["RELEASE_TAG"] = "v0.5.2"
        self.assertEqual(self.publish().returncode, 0)
        uploads = self.calls()[2]
        for name in (
            "Velorbit-0.5.2-windows-x86_64.msi",
            "Velorbit-0.5.2-macos-universal.dmg",
            "Velorbit-0.5.2-linux-x86_64.AppImage",
            "orqwa-cli-0.5.2-linux-arm64.tar.gz",
        ):
            self.assertIn(f"dist/{name}", uploads)
            self.assertEqual((self.root / "dist" / name).read_bytes(), b"archive")

    def test_no_download_goes_up_without_its_version(self):
        # Plain and legacy names were dropped after 0.5.3 (ADR 0023, R147).
        self.assertEqual(self.publish().returncode, 0)
        for upload in self.calls()[2][3:-1]:
            if upload != "dist/SHA256SUMS.txt":
                self.assertIn("-0.1.0-", upload)

    def test_checksums_list_every_download_under_its_released_name(self):
        # The one-line Linux installer checks its AppImage against this list (R343).
        self.assertEqual(self.publish().returncode, 0)
        lines = (self.root / "dist" / "SHA256SUMS.txt").read_text().splitlines()
        digest = hashlib.sha256(b"archive").hexdigest()
        self.assertEqual(lines, [f"{digest}  {versioned(name)}" for name in ASSETS])

    def test_release_notes_link_each_download_for_riders(self):
        self.env["RELEASE_TAG"] = "v0.5.2"
        self.assertEqual(self.publish().returncode, 0)
        notes = (self.root / "dist" / "release-notes.md").read_text()
        for name in ASSETS:
            if name.startswith("Velorbit-"):
                self.assertIn(
                    f"releases/download/v0.5.2/{versioned(name, '0.5.2')})", notes
                )

    def test_release_notes_link_the_guide_as_released(self):
        # Riders read the guide of the version they download, not of main (R391).
        self.env["RELEASE_TAG"] = "v0.5.2"
        self.assertEqual(self.publish().returncode, 0)
        notes = (self.root / "dist" / "release-notes.md").read_text()
        self.assertIn("/blob/v0.5.2/docs/guide/README.md)", notes)

    def test_a_versions_highlights_come_first_with_pictures_from_the_released_commit(self):
        self.env["RELEASE_TAG"] = "v0.5.2"
        (self.root / "docs" / "releases").mkdir(parents=True)
        (self.root / "docs" / "releases" / "0.5.2.md").write_text(
            "## New in {{version}}\n\n"
            "![Gears](https://raw.githubusercontent.com/{{repo}}/{{commit}}/docs/clip.webp)\n"
        )
        self.assertEqual(self.publish().returncode, 0)
        notes = (self.root / "dist" / "release-notes.md").read_text()
        self.assertTrue(notes.startswith("## New in 0.5.2\n"), notes)
        self.assertIn(
            "raw.githubusercontent.com/example/ORQWA/"
            f"{self.env['RELEASE_COMMIT']}/docs/clip.webp)",
            notes,
        )
        self.assertNotIn("{{", notes)
        self.assertLess(notes.index("New in 0.5.2"), notes.index("## Packages"))

    def test_a_version_without_highlights_starts_with_its_packages(self):
        self.env["RELEASE_TAG"] = "v0.5.2"
        (self.root / "docs" / "releases").mkdir(parents=True)
        (self.root / "docs" / "releases" / "0.5.1.md").write_text("## Not this one\n")
        self.assertEqual(self.publish().returncode, 0)
        notes = (self.root / "dist" / "release-notes.md").read_text()
        self.assertTrue(notes.startswith("## Packages\n"), notes)

    def test_the_android_app_is_released_only_when_turned_on(self):
        # R360: releases carry the APK once Velorbit's release key is registered.
        self.env["RELEASE_TAG"] = "v0.5.2"
        (self.root / "dist" / "Velorbit-android-arm64.apk").write_bytes(b"archive")
        self.assertEqual(self.publish().returncode, 0)
        self.assertFalse(any("android" in upload for upload in self.calls()[2]))
        self.assertNotIn("Android 10", (self.root / "dist" / "release-notes.md").read_text())
        self.log.unlink()
        self.env["ANDROID_RELEASE"] = "true"
        self.assertEqual(self.publish().returncode, 0)
        self.assertIn("dist/Velorbit-0.5.2-android-arm64.apk", self.calls()[2])
        sums = (self.root / "dist" / "SHA256SUMS.txt").read_text()
        self.assertIn("Velorbit-0.5.2-android-arm64.apk", sums)
        notes = (self.root / "dist" / "release-notes.md").read_text()
        self.assertIn("releases/download/v0.5.2/Velorbit-0.5.2-android-arm64.apk)", notes)
        self.assertLess(notes.index("Linux arm64"), notes.index("Android 10"))
        self.assertLess(notes.index("Android 10"), notes.index("SHA256SUMS.txt"))

    def test_a_missing_android_app_blocks_a_release_that_needs_it(self):
        self.env["ANDROID_RELEASE"] = "true"
        result = self.publish()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Velorbit-android-arm64.apk", result.stderr)
        self.assertEqual(self.calls(), [])

    def test_each_missing_or_empty_archive_blocks_all_github_changes(self):
        for name in ASSETS:
            asset = self.root / "dist" / name
            for empty in (False, True):
                with self.subTest(name=name, empty=empty):
                    asset.write_bytes(b"") if empty else asset.unlink()
                    result = self.publish()
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(name, result.stderr)
                    self.assertEqual(self.calls(), [])
                    asset.write_bytes(b"archive")

    def test_retry_completes_existing_draft(self):
        self.env["GH_TEST_STATE"] = "draft"
        self.assertEqual(self.publish().returncode, 0)
        calls = self.calls()
        self.assertEqual([call[1] for call in calls], ["view", "edit", "upload", "edit"])
        # A fix built since the draft: the tag goes on what this run built.
        self.assertEqual(calls[1][3:], ["--target", self.env["RELEASE_COMMIT"]])

    def test_published_release_is_preserved_on_retry(self):
        self.env["GH_TEST_STATE"] = "published"
        self.assertEqual(self.publish().returncode, 0)
        self.assertEqual([call[1] for call in self.calls()], ["view"])

    def test_failed_upload_leaves_release_unpublished(self):
        self.env["GH_TEST_FAIL"] = "upload"
        self.assertNotEqual(self.publish().returncode, 0)
        self.assertEqual([call[1] for call in self.calls()], ["view", "create", "upload"])

    def test_failed_creation_does_not_upload_or_publish(self):
        self.env["GH_TEST_FAIL"] = "create"
        self.assertNotEqual(self.publish().returncode, 0)
        self.assertEqual([call[1] for call in self.calls()], ["view", "create"])

    def test_missing_tag_repository_or_commit_blocks_publication(self):
        for key in ("RELEASE_TAG", "GH_REPO", "RELEASE_COMMIT"):
            with self.subTest(key=key):
                value = self.env.pop(key)
                self.assertNotEqual(self.publish().returncode, 0)
                self.assertEqual(self.calls(), [])
                self.env[key] = value


if __name__ == "__main__":
    unittest.main()
