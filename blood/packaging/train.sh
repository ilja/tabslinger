#!/bin/sh
# Uses the app offscreen as someone who writes music does, to see which code is hot.
#
#     blood/packaging/train.sh PROGRAM SCRATCH
#
# PROGRAM is a build with `--pgo generate`. Each use is a process of its own; Clang adds up what
# they count. No window shows and no setting of the user is read.
set -eu

[ "$#" -eq 2 ] || { echo "usage: $0 PROGRAM SCRATCH" >&2; exit 2; }
program=$1
scratch=$2
scripts=$(CDPATH= cd -- "$(dirname -- "$0")/training" && pwd)

play() { "$program" --script "$scripts/$1.script" --scene "$2"; }

# Opening, scrolling, typing, undo and zoom, in a short song, a long one and one full of signs.
for scene in sample long techniques; do "$program" --measure --scene "$scene" 2>/dev/null; done

play editing editing
play editing voices
play commands light
play bend lens-bend
for scene in sample tracks-many sounds; do play playing "$scene"; done
for scene in whammy harmonic slide grace tuplet leftfinger rasgueado rake arpeggio scrape swell wah barre octave dynamic sound chordname text; do
  play lens "lens-$scene"
done
for scene in song-settings track-settings bar-settings-signs export connect-agent; do play dialog "$scene"; done

printf 'export %s/training.pdf\n' "$scratch" > "$scratch/pdf.script"
"$program" --script "$scratch/pdf.script" --scene export-pdf
[ -s "$scratch/training.pdf" ] || { echo "The training made no PDF." >&2; exit 1; }
