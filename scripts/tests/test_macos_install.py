"""Tests for installing the locally packaged macOS app."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


class MacOSInstallTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="tabslinger-install-test-")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.applications = self.root / "Applications"
        self.applications.mkdir()
        scripts = self.root / "scripts"
        scripts.mkdir()
        repository = Path(__file__).resolve().parents[2]
        shutil.copy(repository / "scripts/install-macos.sh", scripts)
        package = scripts / "package-macos.sh"
        package.write_text("#!/bin/sh\nset -eu\nmkdir -p 'target/package/TabSlinger.app/Contents/MacOS'\nprintf 'new build' > 'target/package/TabSlinger.app/Contents/MacOS/TabSlinger'\nchmod +x 'target/package/TabSlinger.app/Contents/MacOS/TabSlinger'\n")
        package.chmod(0o755)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        for name, body in (
            ("codesign", "case \"$*\" in *'/Applications/TabSlinger.app') exit \"${FAIL_POST_SIGN:-0}\" ;; esac\nexit \"${FAIL_CODESIGN:-0}\""),
            ("pgrep", "[ -n \"${RUNNING_AS:-}\" ] && echo 42"),
            ("ps", "echo \"$RUNNING_AS\""),
            ("ditto", "if [ \"${FAIL_COPY:-0}\" = 1 ]; then exit 1; fi\ncp -R \"$1\" \"$2\""),
        ):
            executable = self.bin / name
            executable.write_text(f"#!/bin/sh\n{body}\n")
            executable.chmod(0o755)

    def install(self, **overrides):
        environment = dict(os.environ, PATH=f"{self.bin}:{os.environ['PATH']}",
                           TABSLINGER_APPLICATIONS_DIR=str(self.applications), **overrides)
        return subprocess.run(["sh", "scripts/install-macos.sh"], cwd=self.root,
                              env=environment, capture_output=True, text=True)

    def installed_executable(self):
        return self.applications / "TabSlinger.app/Contents/MacOS/TabSlinger"

    def test_installs_and_replaces_with_recoverable_backup(self):
        first = self.install()
        self.assertEqual(first.returncode, 0, first.stderr)
        self.assertEqual(self.installed_executable().read_text(), "new build")
        self.installed_executable().write_text("prior build")

        second = self.install()
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual(self.installed_executable().read_text(), "new build")
        backups = list(self.applications.glob(".tabslinger-backup.*/TabSlinger.app/Contents/MacOS/TabSlinger"))
        self.assertEqual(len(backups), 1)
        self.assertEqual(backups[0].read_text(), "prior build")

    def test_failed_build_preserves_existing_app(self):
        self.install()
        self.installed_executable().write_text("prior build")
        (self.root / "scripts/package-macos.sh").write_text("#!/bin/sh\nexit 1\n")

        result = self.install()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.installed_executable().read_text(), "prior build")

    def test_running_app_is_not_replaced(self):
        result = self.install(RUNNING_AS="/Applications/TabSlinger.app/Contents/MacOS/TabSlinger")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("quit TabSlinger", result.stderr)
        self.assertFalse(self.installed_executable().exists())

    def test_agent_connections_do_not_hold_up_an_install(self):
        result = self.install(RUNNING_AS="/Applications/TabSlinger.app/Contents/MacOS/TabSlinger mcp")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.installed_executable().read_text(), "new build")

    def test_failed_post_install_verification_restores_previous_app(self):
        self.install()
        self.installed_executable().write_text("prior build")

        result = self.install(FAIL_POST_SIGN="1")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.installed_executable().read_text(), "prior build")

    def test_failed_copy_or_signature_preserves_existing_app(self):
        self.install()
        self.installed_executable().write_text("prior build")
        for failure in ({"FAIL_COPY": "1"}, {"FAIL_CODESIGN": "1"}):
            with self.subTest(failure=failure):
                result = self.install(**failure)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.installed_executable().read_text(), "prior build")


if __name__ == "__main__":
    unittest.main()
