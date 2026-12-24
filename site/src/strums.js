// The notes of a song with the seconds at which they sound.
export function notesInTime(song, page) {
  const bars = song.tracks[0].bars;
  return page.times.flatMap(({ at, bar, beat }) => (bars[bar].voices[0].beats[beat].notes ?? [])
    .map(({ string, fret, marks }) => ({ at, string, fret, muted: Boolean(marks?.palm_mute) })));
}

export function barStarts(page) {
  return page.times.filter(({ beat }) => beat === 0).map(({ at }) => at);
}
