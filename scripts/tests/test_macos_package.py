"""Run with python3 -m unittest discover -s scripts/tests (requires macOS)."""
import json
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import tempfile
import unittest


class MacOSPackageTests(unittest.TestCase):
    def test_release_bundle_contains_signed_executable(self):
        self.assert_signed_bundle("release", ["--release"])

    def test_debug_bundle_uses_the_same_package_path(self):
        self.assert_signed_bundle("debug", [], "--debug")

    def assert_signed_bundle(self, profile, expected_cargo_flags, *package_flags):
        repository = Path(__file__).resolve().parents[2]
        with tempfile.TemporaryDirectory(prefix="tabslinger-package-test-") as temporary:
            root = Path(temporary)
            (root / "scripts").mkdir()
            shutil.copy(repository / "scripts/package-macos.sh", root / "scripts")
            shutil.copytree(repository / "packaging", root / "packaging")
            shutil.copytree(repository / "crates/tabslinger-ui/fonts",
                            root / "crates/tabslinger-ui/fonts")
            # Stub compilation only; run the real packaging and signer.
            # A small Mach-O executable keeps this test independent of a Rust build.
            binaries = root / "bin"
            binaries.mkdir()
            cargo = binaries / "cargo"
            cargo.write_text('#!/bin/sh\nset -eu\nprintf "%s\\n" "$@" > cargo-arguments\nmkdir -p target/"$TEST_PROFILE"\ncp /usr/bin/true target/"$TEST_PROFILE"/tabslinger\n')
            cargo.chmod(0o755)
            environment = dict(os.environ, PATH=f"{binaries}:{os.environ['PATH']}",
                               IBToolNeverDeque="1", TEST_PROFILE=profile)
            result = subprocess.run(["sh", "scripts/package-macos.sh", *package_flags], cwd=root,
                                    env=environment, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual((root / "cargo-arguments").read_text().splitlines(),
                             ["build", "--locked", "-p", "tabslinger", *expected_cargo_flags])
            bundle = root / "target/package/TabSlinger.app"
            contents = bundle / "Contents"
            with (contents / "Info.plist").open("rb") as file:
                info = plistlib.load(file)
            self.assertEqual(info["CFBundleDisplayName"], "TabSlinger")
            self.assertEqual(info["CFBundleIdentifier"], "dev.ilja.tabslinger")
            self.assertEqual(info["CFBundleExecutable"], "TabSlinger")
            self.assertEqual(info["LSMinimumSystemVersion"], "13.0")
            # Finder offers TabSlinger for .tabslinger files.
            [document_type] = info["CFBundleDocumentTypes"]
            [exported] = info["UTExportedTypeDeclarations"]
            self.assertEqual(document_type["LSItemContentTypes"], [exported["UTTypeIdentifier"]])
            self.assertEqual(exported["UTTypeTagSpecification"]["public.filename-extension"],
                             ["tabslinger"])
            # The bundled music font's SIL Open Font License ships with the app.
            self.assertIn("SIL Open Font License",
                          (contents / "Resources/Bravura-OFL.txt").read_text())
            # The Dock switches the icon with the system appearance.
            self.assertEqual(info["CFBundleIconName"], "AppIcon")
            self.assertTrue((contents / "Resources" / info["CFBundleIconFile"]).is_file())
            assets = json.loads(subprocess.check_output(
                ["xcrun", "assetutil", "--info", str(contents / "Resources/Assets.car")]))
            images = {asset.get("Name") for asset in assets if asset.get("AssetType") == "Image"}
            self.assertLessEqual({"AppIcon_Assets/pick-light", "AppIcon_Assets/pick-dark"}, images)
            icons = [asset for asset in assets if asset.get("AssetType") == "IconImageStack"]
            self.assertLessEqual({"NSAppearanceNameAqua", "NSAppearanceNameDarkAqua"},
                                 {icon.get("Appearance") for icon in icons})
            subprocess.run(["codesign", "--verify", "--deep", "--strict", str(bundle)],
                           check=True, capture_output=True)
            self.assertTrue(os.access(contents / "MacOS" / info["CFBundleExecutable"], os.X_OK))


if __name__ == "__main__":
    unittest.main()
