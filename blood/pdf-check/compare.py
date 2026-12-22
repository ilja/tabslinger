# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "pymupdf"]
# ///
"""Compares every page of the Blood PDFs with the Rust ones: how many, their size, their text and
their picture. Run it in blood/ after `blood run pdf_check.main`:

    uv run pdf-check/compare.py
"""

import multiprocessing
import pathlib
import sys

import numpy
import pymupdf

GOLDENS = pathlib.Path("oracle/target/pdf")
ZOOM = 4
# Both files round places, and MuPDF puts letters on quarters of a pixel. So a pixel is right when
# its shade lies between those around the same place in the other picture, give or take SHADE.
# Where thin ends meet a few pixels still miss; the smallest dot of a score has more than SPECKS.
SHADE = 64
SPECKS = 10


def picture(page):
    pixels = page.get_pixmap(matrix=pymupdf.Matrix(ZOOM, ZOOM), colorspace=pymupdf.csGRAY)
    return numpy.frombuffer(pixels.samples, numpy.uint8).reshape(pixels.height, pixels.width)


def around(pixels, take):
    """The least or the most of each pixel and its eight neighbours."""
    for axis in (0, 1):
        ahead, behind = (numpy.roll(pixels, step, axis) for step in (1, -1))
        pixels = take(take(ahead, behind), pixels)
    return pixels


def misses(pixels, other):
    """How far each pixel is from the shades around its place in the other picture."""
    low, high = around(other, numpy.minimum), around(other, numpy.maximum)
    return numpy.maximum(low - numpy.minimum(low, pixels), pixels - numpy.minimum(pixels, high))


def same_text(wanted, found):
    """krilla writes no text for a character that no font has; Blood keeps it."""
    pairs = zip(wanted, found)
    return len(wanted) == len(found) and all(w == f or w == "\0" for w, f in pairs)


def compare(name):
    """The problems of one score, its pages, and how many pixels of a page miss at most."""
    rust, blood = (pymupdf.open(GOLDENS / f"{name}-{side}.pdf") for side in ("rust", "blood"))
    problems, most = [], 0
    if rust.page_count != blood.page_count:
        return [f"{name}: {blood.page_count} pages, not {rust.page_count}"], 0, 0
    if any(rust.metadata[key] != blood.metadata[key] for key in ("title", "author", "creator")):
        problems.append(f"{name}: {blood.metadata} is not {rust.metadata}")
    for number, (wanted, found) in enumerate(zip(rust, blood), 1):
        where = f"{name} page {number}"
        if wanted.rect != found.rect:
            problems.append(f"{where}: {found.rect}, not {wanted.rect}")
            continue
        if not same_text(wanted.get_text(), found.get_text()):
            problems.append(f"{where}: the text differs")
        rust_picture, blood_picture = picture(wanted), picture(found)
        off = numpy.maximum(misses(blood_picture, rust_picture), misses(rust_picture, blood_picture))
        missed = int((off > SHADE).sum())
        most = max(most, missed)
        if missed > SPECKS:
            problems.append(f"{where}: {missed} pixels differ, by up to {off.max()}")
    return problems, rust.page_count, most


if __name__ == "__main__":
    names = [line.split("|")[0] for line in (GOLDENS / "scores.txt").read_text().splitlines()]
    with multiprocessing.Pool() as pool:
        results = pool.map(compare, names)
    problems = [problem for found, _, _ in results for problem in found]
    print("\n".join(problems))
    pages, most = sum(pages for _, pages, _ in results), max(most for _, _, most in results)
    print(f"{len(names)} scores, {pages} pages, {len(problems)} problems; at most {most} pixels of a page miss")
    sys.exit(bool(problems))
