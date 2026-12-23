#!/usr/bin/env python3
"""Times builds of the app against each other, in turns, offscreen.

    blood/packaging/compare-builds.py [--rounds N] [--scene NAME]... BUILD BUILD...

Run it in blood/ for programs outside a bundle: they look for the fonts there. `start` is the whole
life of a process that opens a scene and draws its first frames. `editing`, `lenses` and `playing` count the instructions of a whole training script,
which other work on the machine does not change. The others are the `made` medians of `--measure`: the update with its drawing list, without what the
GPU does. Each number is the median over the rounds, and after the slash the least.
"""
import argparse
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile
import time

TRAINING = Path(__file__).parent / "training"

LINE = re.compile(r"^(?P<name>.+): \d+ frames.*\n  made:  (?P<median>[\d.]+) median", re.MULTILINE)


def start_ms(build, scene, script):
    begin = time.perf_counter()
    subprocess.run([build, "--script", script, "--scene", scene], check=True, capture_output=True)
    return (time.perf_counter() - begin) * 1000


def instructions(build, *arguments):
    done = subprocess.run(["/usr/bin/time", "-l", build, *arguments], check=True, capture_output=True, text=True)
    return int(re.search(r"(\d+)\s+instructions retired", done.stderr)[1]) / 1e6


def frame_ms(build, scene):
    done = subprocess.run([build, "--measure", "--scene", scene], check=True, capture_output=True, text=True)
    return {found["name"].split(":")[0]: float(found["median"]) for found in LINE.finditer(done.stderr)}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--scene", action="append")
    parser.add_argument("builds", nargs="+", type=os.path.abspath)
    options = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        script = Path(folder, "nothing.script")
        script.write_text("# Nothing: only the first frames.\n")
        for scene in options.scene or ["sample", "long", "techniques"]:
            times = {}
            for turn in range(options.rounds):
                # Every other round goes backwards, so that no build always follows the same one.
                for build in options.builds if turn % 2 == 0 else reversed(options.builds):
                    found = {"start": statistics.median(start_ms(build, scene, script) for _ in range(5))}
                    found["editing, M instructions"] = instructions(
                        build, "--script", TRAINING / "editing.script", "--scene", "editing")
                    found["lenses, M instructions"] = instructions(
                        build, "--script", TRAINING / "bend.script", "--scene", "lens-bend")
                    found["playing, M instructions"] = instructions(
                        build, "--script", TRAINING / "playing.script", "--scene", "sample")
                    found.update(frame_ms(build, scene))
                    for name, value in found.items():
                        times.setdefault(name, {}).setdefault(build, []).append(value)
            print(f"\n{scene}, ms".ljust(37) + "".join(Path(build).name[:15].rjust(16) for build in options.builds))
            for name, by_build in times.items():
                print(name[:36].ljust(36) + "".join(f"{statistics.median(by_build[build]):9.2f}/{min(by_build[build]):6.2f}" for build in options.builds))


if __name__ == "__main__":
    main()
