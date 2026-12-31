"""Run with python3 -m unittest discover -s blood/packaging/tests (requires macOS with Xcode)."""
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import tempfile
import unittest

# The compiler: it writes down what it is asked and makes a small program.
BLOOD = """#!/bin/sh
set -eu
echo "$@" >> "$COMPILER_LOG"
flags=
while [ "$#" -gt 0 ]; do
  case "$1" in
    -o) out=$2 ;;
    generate=*) flags="-fprofile-generate=${1#generate=}" ;;
  esac
  shift
done
exec cc $flags "$PROGRAM_SOURCE" -o "$out"
"""

# The app: its version, a picture for --snap and a file for the `export` line of a script.
PROGRAM = """
#include <stdio.h>
#include <string.h>
static int fill(const char *path) {
    FILE *file = fopen(path, "w");
    return !file || fputs("made", file) < 0 || fclose(file) != 0;
}
int main(int count, char **words) {
    const char *trace = "TRACE";
    if (count > 1 && !strcmp(words[1], "--version")) return printf("tabslinger VERSION (unknown)\\n") < 0;
    if (count > 2 && !strcmp(words[1], "--snap")) return fill(words[2]);
    if (count > 2 && !strcmp(words[1], "--script")) {
        char line[4096];
        FILE *script = fopen(words[2], "r");
        if (!script) return 1;
        while (fgets(line, sizeof line, script)) {
            line[strcspn(line, "\\n")] = 0;
            if (!strncmp(line, "export ", 7) && fill(line + 7)) return 1;
        }
        return fclose(script);
    }
    return trace[0] == 0;
}
"""


class PackageTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="tabslinger-package-")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        repository = Path(__file__).resolve().parents[3]
        for folder in ("blood/packaging", "blood/kit/fonts", "blood/app/assets"):
            shutil.copytree(repository / folder, self.root / folder)
        (self.root / "blood/mcp").mkdir()
        shutil.copy(repository / "blood/mcp/app_identity.blood", self.root / "blood/mcp")
        # A compiler in place of Blood; the packaging, the profile and the signer are the ones of the system.
        binaries = self.root / "bin"
        binaries.mkdir()
        (binaries / "blood").write_text(BLOOD)
        (binaries / "blood").chmod(0o755)
        self.log = self.root / "compiler.log"
        self.bundle = self.root / "target/package/TabSlinger.app"
        identity = (self.root / "blood/mcp/app_identity.blood").read_text()
        self.app_version = re.search(r'^pub const APP_VERSION: str = "([^"]+)"$', identity, re.M).group(1)

    def package(self, *flags, version=None, trace="nothing"):
        if version is None:
            version = self.app_version
        source = self.root / "program.c"
        source.write_text(PROGRAM.replace("VERSION", version).replace("TRACE", trace))
        environment = dict(os.environ, PATH=f"{self.root / 'bin'}:{os.environ['PATH']}", IBToolNeverDeque="1",
                           COMPILER_LOG=str(self.log), PROGRAM_SOURCE=str(source), GIT_CEILING_DIRECTORIES=str(self.root.parent))
        return subprocess.run(["sh", "blood/packaging/package.sh", *flags], cwd=self.root,
                              env=environment, capture_output=True, text=True)

    def test_a_release_is_trained_and_a_whole_signed_bundle(self):
        result = self.package()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        work = self.root.resolve() / "target/package/blood"
        self.assertEqual(self.log.read_text().splitlines(), [
            f"build --lto thin --pgo generate={work}/counts app.main -o {work}/training-app",
            f"build --lto thin --pgo use={work}/app.profdata app.main -o {work}/app",
        ])
        self.assertTrue((work / "app.profdata").is_file())
        self.assert_whole()

    def test_a_debug_bundle_is_built_once(self):
        result = self.package("--debug")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        work = self.root.resolve() / "target/package/blood"
        self.assertEqual(self.log.read_text().splitlines(), [f"build --dev app.main -o {work}/app"])
        self.assert_whole()

    def assert_whole(self):
        contents = self.bundle / "Contents"
        resources = contents / "Resources"
        with (contents / "Info.plist").open("rb") as file:
            info = plistlib.load(file)
        self.assertEqual(info["CFBundleDisplayName"], "TabSlinger")
        self.assertEqual(info["CFBundleName"], "TabSlinger")
        self.assertEqual(info["CFBundleIdentifier"], "dev.ilja.tabslinger")
        self.assertEqual(info["CFBundleShortVersionString"], self.app_version)
        self.assertEqual(info["LSMinimumSystemVersion"], "15.0")
        # `--version` and the About box read the commit from the file; there is no repository here.
        self.assertEqual(info["TabSlingerCommit"], "unknown")
        self.assertEqual((resources / "commit.txt").read_text(), "unknown\n")
        # Finder offers the app for .tsr files, and for .tabslinger files, which older songs are.
        [document_type] = info["CFBundleDocumentTypes"]
        [exported] = info["UTExportedTypeDeclarations"]
        self.assertEqual(document_type["LSItemContentTypes"], [exported["UTTypeIdentifier"]])
        self.assertEqual(exported["UTTypeTagSpecification"]["public.filename-extension"], ["tsr", "tabslinger"])
        # Every font ships with its licence.
        for font in ("Bravura.otf", "IBMPlexMono-Regular.ttf", "Inter-Medium.ttf", "Inter-Regular.ttf", "Inter-SemiBold.ttf"):
            self.assertTrue((resources / font).is_file(), font)
            licence = resources / f"{font.split('-')[0].split('.')[0]}-OFL.txt"
            self.assertIn("SIL Open Font License", licence.read_text().replace("SIL OPEN FONT LICENSE", "SIL Open Font License"))
        self.assertTrue((resources / "logo.png").is_file())
        # The Dock switches the icon with the system appearance.
        self.assertEqual(info["CFBundleIconName"], "AppIcon")
        self.assertTrue((resources / info["CFBundleIconFile"]).is_file())
        assets = json.loads(subprocess.check_output(["xcrun", "assetutil", "--info", str(resources / "Assets.car")]))
        images = {asset.get("Name") for asset in assets if asset.get("AssetType") == "Image"}
        self.assertLessEqual({"AppIcon_Assets/pick-light", "AppIcon_Assets/pick-dark"}, images)
        icons = [asset for asset in assets if asset.get("AssetType") == "IconImageStack"]
        self.assertLessEqual({"NSAppearanceNameAqua", "NSAppearanceNameDarkAqua"}, {icon.get("Appearance") for icon in icons})
        subprocess.run(["codesign", "--verify", "--deep", "--strict", str(self.bundle)], check=True, capture_output=True)
        self.assertTrue(os.access(contents / "MacOS" / info["CFBundleExecutable"], os.X_OK))

    def test_a_program_of_another_version_is_refused(self):
        result = self.package("--debug", version="0.0.9")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("--version says 'tabslinger 0.0.9 (unknown)'", result.stderr)

    def test_a_program_that_names_folders_of_this_machine_is_refused(self):
        result = self.package("--debug", trace="/Users/someone/blood/kit/fonts")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("paths of the machine that built it: /Users/someone/blood/kit/fonts", result.stderr)

    def test_a_changed_bundle_is_refused(self):
        self.assertEqual(self.package("--debug").returncode, 0)
        (self.bundle / "Contents/Resources/Bravura.otf").write_text("another font")
        result = subprocess.run(["sh", "blood/packaging/check-bundle.sh", str(self.bundle)], cwd=self.root, capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("a sealed resource is missing or invalid", result.stderr)

    def test_an_unknown_flag_builds_nothing(self):
        self.assertEqual(self.package("--fast").returncode, 2)
        self.assertFalse(self.log.exists())


if __name__ == "__main__":
    unittest.main()
