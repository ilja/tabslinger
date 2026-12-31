"""Run with python3 -m unittest discover -s blood/packaging/tests."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


class MacOSDmgAndReleaseTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="tabslinger-dmg-test-")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.packaging = self.root / "blood/packaging"
        self.packaging.mkdir(parents=True)
        self.mcp = self.root / "blood/mcp"
        self.mcp.mkdir(parents=True)
        (self.mcp / "app_identity.blood").write_text(
            'namespace mcp\npub const APP_ID: str = "dev.ilja.tabslinger"\npub const APP_VERSION: str = "0.1.0"\n'
        )
        src_pkg = Path(__file__).resolve().parents[1]
        for script in ("dmg.sh", "dmg_background.py", "dmg_settings.py", "release.sh", "deploy-site.sh", "update-homebrew-tap.sh"):
            candidate = src_pkg / script
            if candidate.exists():
                shutil.copy(candidate, self.packaging / script)

        self.bin = self.root / "bin"
        self.bin.mkdir()
        self.log = self.root / "calls.log"
        self.write_stub("plutil", 'echo "0.1.0"')
        self.write_stub("tiffutil", 'echo "tiffutil $*" >> "$TEST_LOG"\ntouch "$5"')
        self.write_stub("hdiutil", 'echo "hdiutil $*" >> "$TEST_LOG"')
        self.write_stub(
            "uvx",
            'echo "uvx $*" >> "$TEST_LOG"\n'
            'case "$*" in\n'
            '  *dmg_background.py*)\n'
            '    out=""; prev=""\n'
            '    for a in "$@"; do\n'
            '      if [ "$prev" = "--out-1x" ] || [ "$prev" = "--out-2x" ]; then touch "$a"; fi\n'
            '      prev="$a"\n'
            '    done ;;\n'
            '  *dmgbuild*)\n'
            '    last=""; for a in "$@"; do last="$a"; done\n'
            '    printf "fake-dmg" > "$last" ;;\n'
            'esac',
        )

    def write_stub(self, name, body):
        path = self.bin / name
        path.write_text(f"#!/bin/sh\nset -eu\n{body}\n")
        path.chmod(0o755)

    def env(self, **extra):
        return dict(os.environ, PATH=f"{self.bin}:{os.environ['PATH']}", TEST_LOG=str(self.log), **extra)

    def make_fake_bundle(self):
        bundle = self.root / "target/package/TabSlinger.app/Contents/Resources"
        bundle.mkdir(parents=True, exist_ok=True)
        (self.root / "target/package/TabSlinger.app/Contents/Info.plist").write_text("<plist/>")
        (bundle / "AppIcon.icns").write_bytes(b"icns")

    def test_dmg_builds_versioned_image_from_existing_bundle(self):
        self.make_fake_bundle()
        result = subprocess.run(
            ["sh", "blood/packaging/dmg.sh", "--existing"],
            cwd=self.root, env=self.env(), capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        dmg = self.root / "target/package/TabSlinger-mac-arm64.dmg"
        self.assertTrue(dmg.exists())
        self.assertIn(str(dmg), result.stdout)
        calls = self.log.read_text()
        self.assertIn("dmg_background.py", calls)
        self.assertIn("tiffutil -cathidpicheck", calls)
        self.assertIn("dmgbuild", calls)
        self.assertIn("hdiutil verify", calls)

    def test_release_rejects_invalid_version(self):
        result = subprocess.run(
            ["sh", "blood/packaging/release.sh", "not-a-version"],
            cwd=self.root, env=self.env(), capture_output=True, text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("version", result.stderr.lower())

    def test_release_bumps_version_tags_and_publishes_dmg(self):
        # Set up a real local git repo + bare origin remote to test release flow end-to-end.
        origin = self.root / "origin.git"
        subprocess.run(["git", "init", "--bare", str(origin)], check=True, capture_output=True)
        subprocess.run(["git", "init", "-b", "master"], cwd=self.root, check=True, capture_output=True)
        subprocess.run(["git", "config", "user.email", "test@example.com"], cwd=self.root, check=True)
        subprocess.run(["git", "config", "user.name", "Test"], cwd=self.root, check=True)
        subprocess.run(["git", "remote", "add", "origin", str(origin)], cwd=self.root, check=True)

        # Stub scripts that release.sh invokes
        for rel, body in (
            ("blood/goldens.sh", 'echo "goldens $*" >> "$TEST_LOG"'),
            ("blood/pictures.sh", 'echo "pictures $*" >> "$TEST_LOG"'),
            ("blood/check.sh", 'echo "check $*" >> "$TEST_LOG"'),
            ("blood/packaging/package.sh", 'echo "package $*" >> "$TEST_LOG"\nmkdir -p target/package/TabSlinger.app/Contents/Resources\ntouch target/package/TabSlinger.app/Contents/Info.plist target/package/TabSlinger.app/Contents/Resources/AppIcon.icns'),
            ("blood/packaging/dmg.sh", 'echo "dmg $*" >> "$TEST_LOG"\nmkdir -p target/package\nprintf "dmg" > "target/package/TabSlinger-mac-arm64.dmg"\necho "$PWD/target/package/TabSlinger-mac-arm64.dmg"'),
        ):
            p = self.root / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(f"#!/bin/sh\nset -eu\n{body}\n")
            p.chmod(0o755)

        tap = self.root / "homebrew-tap.git"
        subprocess.run(["git", "init", "--bare", str(tap)], check=True, capture_output=True)
        tap_seed = self.root / "tap-seed"
        subprocess.run(["git", "clone", str(tap), str(tap_seed)], check=True, capture_output=True)
        subprocess.run(["git", "config", "user.email", "test@example.com"], cwd=tap_seed, check=True)
        subprocess.run(["git", "config", "user.name", "Test"], cwd=tap_seed, check=True)
        (tap_seed / "README.md").write_text("# Tap\n")
        subprocess.run(["git", "add", "."], cwd=tap_seed, check=True)
        subprocess.run(["git", "commit", "-m", "init"], cwd=tap_seed, check=True, capture_output=True)
        subprocess.run(["git", "push", "-u", "origin", "HEAD"], cwd=tap_seed, check=True, capture_output=True)

        self.write_stub("gh", 'echo "gh $*" >> "$TEST_LOG"')
        (self.root / ".gitignore").write_text("target/\nbin/\ncalls.log\norigin.git/\nhomebrew-tap.git/\ntap-seed/\n")
        subprocess.run(["git", "add", "."], cwd=self.root, check=True)
        subprocess.run(["git", "commit", "-m", "init"], cwd=self.root, check=True, capture_output=True)
        subprocess.run(["git", "push", "-u", "origin", "master"], cwd=self.root, check=True, capture_output=True)

        result = subprocess.run(
            ["sh", "blood/packaging/release.sh", "0.2.0"],
            cwd=self.root,
            env=self.env(TABSLINGER_SKIP_PACKAGING_TESTS="1", TABSLINGER_HOMEBREW_TAP_REPO=str(tap)),
            capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('pub const APP_VERSION: str = "0.2.0"', (self.mcp / "app_identity.blood").read_text())
        calls = self.log.read_text()
        self.assertIn("goldens", calls)
        self.assertIn("check", calls)
        self.assertIn("package --release", calls)
        self.assertIn("dmg --existing", calls)
        self.assertIn("gh release create v0.2.0", calls)
        self.assertIn("TabSlinger-mac-arm64.dmg", calls)
        tags = subprocess.run(["git", "tag"], cwd=self.root, capture_output=True, text=True, check=True).stdout
        self.assertIn("v0.2.0", tags)
        cask = subprocess.run(
            ["git", "--git-dir", str(tap), "show", "HEAD:Casks/tabslinger.rb"],
            capture_output=True, text=True, check=True,
        ).stdout
        self.assertIn('version "0.2.0"', cask)
        self.assertIn("TabSlinger-mac-arm64.dmg", cask)

    def test_deploy_site_pushes_index_and_nojekyll_to_gh_pages(self):
        origin = self.root / "origin.git"
        subprocess.run(["git", "init", "--bare", str(origin)], check=True, capture_output=True)
        subprocess.run(["git", "init", "-b", "master"], cwd=self.root, check=True, capture_output=True)
        subprocess.run(["git", "config", "user.email", "test@example.com"], cwd=self.root, check=True)
        subprocess.run(["git", "config", "user.name", "Test"], cwd=self.root, check=True)
        subprocess.run(["git", "remote", "add", "origin", str(origin)], cwd=self.root, check=True)

        site = self.root / "site"
        (site / "dist").mkdir(parents=True)
        (site / "build.mjs").write_text("// stub\n")
        (site / "dist/engine.wasm").write_bytes(b"wasm")
        self.write_stub("bun", 'mkdir -p dist\nprintf "<html>ok</html>" > dist/index.html')

        result = subprocess.run(
            ["sh", "blood/packaging/deploy-site.sh"],
            cwd=self.root, env=self.env(), capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        files = subprocess.run(
            ["git", "--git-dir", str(origin), "ls-tree", "--name-only", "gh-pages"],
            capture_output=True, text=True, check=True,
        ).stdout.splitlines()
        self.assertEqual(sorted(files), [".nojekyll", "index.html"])


if __name__ == "__main__":
    unittest.main()
