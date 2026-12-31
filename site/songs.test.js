// The music of the page against the engine that plays it. Run build-engine.sh first, then `bun test site`.
import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { Desk, KEY, instantiate } from './src/engine.js';
import * as songs from './src/songs.js';
import { gainOf } from './src/sound.js';

const engine = instantiate(new WebAssembly.Module(readFileSync(new URL('dist/engine.wasm', import.meta.url))));
const { opening, nightSignal, nightSignalInFull, lead, cleanToRiff, duet, lastChord, techniques } = songs;

test.each(Object.entries({ opening, nightSignal, nightSignalInFull, lead, cleanToRiff, duet, lastChord, techniques }))('%s holds no errors and lays out', (_, song) => {
  const desk = new Desk(engine, song);
  const checked = desk.call('validate', {});
  expect(checked.errors).toEqual([]);
  expect(checked.dangling_techniques).toEqual([]);
  expect(desk.page().systems.length).toBeGreaterThan(0);
});

test('barsOf carries the active sound mark into the first beat so loops reset cleanly', () => {
  const middle = songs.barsOf(cleanToRiff, 1, 3);
  expect(middle.tracks[0].bars[0].voices[0].beats[0].marks?.sound).toBe('clean');
  expect(middle.tracks[0].bars[1].voices[0].beats[0].marks?.sound).toBe('distorted');
  const tail = songs.barsOf(cleanToRiff, 3, 6);
  expect(tail.tracks[0].bars[0].voices[0].beats[0].marks?.sound).toBe('distorted');
  expect(cleanToRiff.tracks[0].bars[1].voices[0].beats[0].marks?.sound).toBeUndefined();
});

test('atTempo scales every bar tempo without mutating the source song', () => {
  const slower = songs.atTempo(cleanToRiff, 0.75);
  expect(slower.bars.map(({ tempo_bpm }) => tempo_bpm)).toEqual(cleanToRiff.bars.map(({ tempo_bpm }) => Math.round(tempo_bpm * 0.75)));
  expect(cleanToRiff.bars[0].tempo_bpm).toBe(108);
});

test('the volume follows the curve of the app, from silence to full', () => {
  expect([0, 50, 100].map(gainOf)).toEqual([0, 0.25, 1]);
});

test('the undo of an agent leaves the edit of the user', () => {
  const desk = new Desk(engine, duet);
  const written = desk.call('write_beat', { document: 'd1', expected_revision: 0, bar: 3, pos: '0', length: '1/4', notes: [{ string: 3, fret: 9 }] });
  desk.press(KEY.digit, 5);
  const undone = desk.call('undo', { document: 'd1', expected_revision: 2, revision: written.revision });
  const [first, , third] = desk.song().tracks[0].bars;
  expect(undone.ok).toBe(true);
  expect(first.voices[0].beats[0].notes).toContainEqual({ string: 1, fret: 5 });
  expect(third.voices[0].beats.some(({ notes }) => notes?.length)).toBe(false);
});
