// The music on the page, in the app's own file format.
import nightSignalFile from './night-signal.json';
import techniquesFile from './techniques.json';

export const OPEN_STRINGS = [64, 59, 55, 50, 45, 40];

export const pitchOf = (string, fret) => OPEN_STRINGS[string - 1] + fret;

/** `beat('1/8', '5:9 4:7')`: strings and frets, then marks for its notes and for the beat. */
function beat(duration, notes, marks, beatMarks) {
  const parsed = notes ? notes.split(' ').map((note) => {
    const [string, fret] = note.split(':');
    return { string: Number(string), fret: fret === 'x' ? 'x' : Number(fret), ...(marks && { marks }) };
  }) : [];
  return { duration, ...(parsed.length && { notes: parsed }), ...(beatMarks && { marks: beatMarks }) };
}

function song({ title, tempo, key = { fifths: 1, mode: 'minor' }, sections = {}, bars }) {
  return {
    format_version: 1,
    title,
    bars: bars.map((_, i) => ({ meter: '4/4', key, tempo_bpm: tempo, ...(sections[i] && { section: sections[i] }) })),
    tracks: [{ name: 'Guitar', tuning: 'standard', bars: bars.map((beats) => ({ voices: [{ beats }] })) }],
  };
}

/** The last `sound` mark active before bar `from` on `track`. */
function soundBefore(track, from) {
  let active = null;
  for (let i = 0; i < from; i++) {
    for (const beat of track.bars[i]?.voices?.[0]?.beats ?? []) {
      if (beat.marks?.sound) active = beat.marks.sound;
    }
  }
  return active;
}

/** Bars `from` up to `to` of a song, as a song. Carries the active sound mark so loops reset cleanly. */
export function barsOf(source, from, to) {
  return {
    ...source,
    bars: source.bars.slice(from, to),
    tracks: source.tracks.map((track) => {
      const bars = track.bars.slice(from, to);
      const inherited = soundBefore(track, from);
      const first = bars[0]?.voices?.[0]?.beats?.[0];
      if (!inherited || !first || first.marks?.sound) return { ...track, bars };
      const [firstBar, ...restBars] = bars;
      const [firstVoice, ...restVoices] = firstBar.voices;
      const [firstBeat, ...restBeats] = firstVoice.beats;
      const patched = { ...firstBar, voices: [{ ...firstVoice, beats: [{ ...firstBeat, marks: { ...firstBeat.marks, sound: inherited } }, ...restBeats] }, ...restVoices] };
      return { ...track, bars: [patched, ...restBars] };
    }),
  };
}

export function repeated(source, times) {
  const again = (list) => Array.from({ length: times }, () => list).flat();
  return { ...source, bars: again(source.bars), tracks: source.tracks.map((track) => ({ ...track, bars: again(track.bars) })) };
}

export function atTempo(source, factor) {
  return { ...source, bars: source.bars.map((bar) => ({ ...bar, tempo_bpm: Math.round(bar.tempo_bpm * factor) })) };
}

const ring = { let_ring: true };
const muted = { palm_mute: true };
const eighths = (frets, marks) => frets.split(' ').map((note) => beat('1/8', note, marks));

export const opening = song({
  title: 'Strings attached',
  tempo: 88,
  bars: [
    eighths('6:0 5:2 4:4 3:0 2:0 1:0 2:0 3:0', ring),
    eighths('5:3 4:2 3:0 2:0 1:0 2:0 3:0 4:2', ring),
    eighths('6:3 4:0 3:0 2:3 1:3 2:3 3:0 4:0', ring),
    eighths('4:0 3:2 2:3 1:0 2:3 3:2 2:3 1:2', ring),
  ],
});

/** What the open strings are fretted at under each bar of `opening`, from string 1. */
export const OPENING_CHORDS = [[0, 0, 0, 4, 2, 0], [0, 0, 0, 2, 3, 3], [3, 3, 0, 0, 2, 3], [2, 3, 2, 0, 0, 2]];

export const nightSignal = nightSignalFile;

/** Its fourth bar is an eighth short on purpose; on paper a rest fills it. */
export const nightSignalInFull = structuredClone(nightSignal);
nightSignalInFull.tracks[0].bars[3].voices[0].beats.push(beat('1/8'));

export const lead = song({
  title: 'Lead',
  tempo: 84,
  bars: [[
    beat('1/4', '3:9'),
    beat('1/2', '2:10', { bend: [{ time: 0, quarter_tones: 0 }, { time: 4, quarter_tones: 4 }, { time: 8, quarter_tones: 4 }, { time: 12, quarter_tones: 0 }] }),
    beat('1/4', '2:8', { vibrato: 'slight' }),
  ]],
});

const chug = (last) => [
  beat('1/8', '6:0', muted), beat('1/16', '6:0', muted), beat('1/16', '6:0', muted), beat('1/8', '6:0', muted),
  beat('1/8', '6:3 5:5', { accent: 'normal' }), beat('1/8', '6:0', muted), beat('1/8', '6:0', muted), ...last,
];

export const cleanToRiff = song({
  title: 'Clean to riff',
  tempo: 108,
  sections: { 0: 'Clean', 2: 'Riff' },
  bars: [
    [beat('1/8', '5:7', ring, { sound: 'clean' }), ...eighths('4:9 3:9 2:8 1:7 2:8 3:9 4:9', ring)],
    eighths('5:3 4:5 3:4 2:5 1:3 2:5 3:4 4:5', ring),
    chug([beat('1/8', '6:5 5:7'), beat('1/8', '6:6 5:8')]).map((first, i) => (i ? first : { ...first, marks: { sound: 'distorted' } })),
    chug([]).slice(0, 5).concat([
      beat('1/4', '3:9', { bend: [{ time: 0, quarter_tones: 0 }, { time: 6, quarter_tones: 4 }, { time: 12, quarter_tones: 4 }] }),
      beat('1/4', '3:7', { vibrato: 'wide' }),
    ]),
    chug([beat('1/8', '6:5 5:7'), beat('1/8', '6:6 5:8')]),
    [beat('1/2', '6:0 5:2 4:2'), beat('1/2', '3:7', { harmonic: { kind: 'pinch' }, vibrato: 'wide' })],
  ],
});

export const duet = song({
  title: 'Second guitar',
  tempo: 100,
  sections: { 0: 'You', 2: 'Agent' },
  bars: [
    eighths('5:7 4:9 3:9 2:8 3:9 4:9 3:9 2:8'),
    [...eighths('5:5 4:7 3:7 2:5'), beat('1/4', '3:7', { vibrato: 'slight' }), beat('1/4', '3:9')],
    [],
    [],
  ],
});

export const lastChord = song({
  title: 'Coda',
  tempo: 60,
  bars: [[beat('1', '6:0 5:2 4:2 3:0 2:0 1:0', ring, { fermata: true, strum: 'down' })]],
});

const techniqueBars = {
  Rake: [beat('1/4', '3:9'), beat('1/4', '1:12', { vibrato: 'wide' }, { rake: { direction: 'down', strings: 3 } }), beat('1/4', '2:10'), beat('1/4', '1:10', null, { rake: { direction: 'down', strings: 4 } })],
  Arpeggio: [beat('1/2', '5:7 4:9 3:9 2:8', ring, { arpeggio: { direction: 'down', speed: '1/16' } }), beat('1/2', '5:3 4:5 3:4 2:5', ring, { arpeggio: { direction: 'up', speed: '1/32' } })],
  'Pick scrape': [beat('1/2', '6:x', { pick_scrape: 'down' }, { sound: 'distorted' }), beat('1/2', '6:0 5:2 4:2', null)],
  Wah: ['open', 'closed', 'open', 'closed', 'open', 'closed', 'open', 'closed'].map((pedal, i) => beat('1/8', ['4:9', '3:7', '3:9', '2:8'][i % 4], null, { wah: pedal })),
};

const WRITTEN_OUT = ['Words', 'Repeat', 'First ending', 'Second ending'];

/** One bar for each group of techniques: the app's own test song without its bars of plain words. */
export const techniques = (() => {
  const kept = techniquesFile.bars.map((bar, i) => ({ bar, notes: techniquesFile.tracks[0].bars[i] })).filter(({ bar }) => !WRITTEN_OUT.includes(bar.section));
  const added = Object.entries(techniqueBars).map(([section, beats]) => ({ bar: { ...kept[0].bar, section }, notes: { voices: [{ beats }] } }));
  const all = [...kept, ...added];
  return {
    ...techniquesFile,
    bars: all.map(({ bar }) => bar),
    tracks: [{ ...techniquesFile.tracks[0], bars: all.map(({ notes }) => notes) }],
  };
})();
