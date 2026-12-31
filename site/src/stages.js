// The two places where a tab streams over strings: the opening, and the riff through the amp.
import { Desk } from './engine.js';
import { StringStage } from './strings.js';
import { barStarts, notesInTime } from './strums.js';
import { OPENING_CHORDS, atTempo, barsOf, cleanToRiff, opening, repeated } from './songs.js';

const TURNS = 8;
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');

/** Seconds into a song that streams silently until it sounds. */
class StreamClock {
  #token = null;
  #start = performance.now() / 1000;
  #at = 0;

  constructor(sound, length) {
    Object.assign(this, { sound, length });
  }

  get playing() {
    return this.#token !== null;
  }

  now() {
    const heard = this.playing ? this.sound.position(this.#token) : null;
    const time = performance.now() / 1000;
    if (heard !== null) {
      this.#at = heard % this.length;
      this.#start = time - this.#at;
    } else if (!this.playing && !reducedMotion.matches) {
      this.#at = (time - this.#start) % this.length;
    }
    return this.#at;
  }

  async play(song, changed) {
    changed(true);
    const token = await this.sound.play(repeated(song, TURNS), { loop: true, onEnd: () => {
      this.#token = null;
      changed(false);
    } });
    this.#token = token;
  }

  stop() {
    this.sound.stop(this.#token);
  }

  setLength(length) {
    this.length = length;
    this.#at = 0;
    this.#start = performance.now() / 1000;
  }
}

function streamOf(engine, song) {
  const desk = new Desk(engine, song);
  const page = desk.page();
  desk.close();
  return { notes: notesInTime(song, page), bars: barStarts(page), length: page.length };
}

export function startOpening(canvas, engine, sound) {
  const stream = streamOf(engine, opening);
  const clock = new StreamClock(sound, stream.length);
  const chordAt = (now) => OPENING_CHORDS[Math.min(3, Math.floor((now / stream.length) * 4))];
  new StringStage(canvas, { sound, ...stream, clock: () => clock.now(), chordAt });
  let visible = true;
  new IntersectionObserver(([entry]) => {
    visible = entry.isIntersecting;
    if (!visible && clock.playing) clock.stop();
  }).observe(canvas);
  return { play: () => (visible ? clock.play(opening, () => {}) : sound.plugIn()) };
}

/** The wave the speaker gets, behind the strings. */
function paintWave(sound) {
  const samples = new Float32Array(2048);
  return (c, { width, height }) => {
    if (!sound.on) return;
    sound.analyser.getFloatTimeDomainData(samples);
    let start = 0;
    while (start < 1024 && !(samples[start] <= 0 && samples[start + 1] > 0)) start++;
    c.beginPath();
    for (let i = 0; i < 1000; i++) c.lineTo((i / 999) * width, height / 2 + samples[start % 1024 + i] * height * 0.95);
    c.strokeStyle = 'rgb(245 146 31 / .5)';
    c.lineWidth = 2;
    c.stroke();
  };
}

export function startAmp(root, engine, sound) {
  const button = root.querySelector('[data-play]');
  const chosen = () => Number(root.querySelector('[name="listening"]:checked').value);
  const region = () => root.querySelector('[name="region"]:checked').value.split('-').map(Number);
  const tempo = () => Number(root.querySelector('[name="tempo"]:checked').value);
  const buildSong = () => {
    const [from, to] = region();
    return { from, to, song: atTempo(barsOf(cleanToRiff, from, to), tempo()) };
  };
  let current = buildSong();
  let stream = streamOf(engine, current.song);
  let riffAt = current.from >= 2 ? 0 : current.to <= 2 ? Infinity : stream.bars[2];
  const clock = new StreamClock(sound, stream.length);
  const paint = paintWave(sound);
  const powerChord = () => [7, 8, 9, 9, 7, 0];
  const stage = new StringStage(root.querySelector('canvas'), { sound, ...stream, clock: () => clock.now(), chordAt: powerChord, pixelsPerSecond: 230, trace: (c, view) => {
    paint(c, view);
    const hot = clock.playing && (chosen() === 1 || (chosen() === -1 && view.now >= riffAt));
    root.dataset.amp = hot ? 'hot' : 'cool';
  } });
  const show = (playing) => {
    button.setAttribute('aria-pressed', playing);
    button.querySelector('[data-word]').textContent = playing ? 'Stop' : 'Play';
    // The other songs of the page sound as written.
    if (!playing) sound.listen(-1);
  };
  const listen = () => sound.listen(chosen());
  const play = async () => {
    await clock.play(current.song, show);
    listen();
  };
  const refresh = () => {
    current = buildSong();
    stream = streamOf(engine, current.song);
    riffAt = current.from >= 2 ? 0 : current.to <= 2 ? Infinity : stream.bars[2];
    Object.assign(stage, { notes: stream.notes, bars: stream.bars, length: stream.length, last: null });
    stage.lit.clear();
    clock.setLength(stream.length);
    if (clock.playing) play();
  };
  button.addEventListener('click', () => (clock.playing ? clock.stop() : play()));
  root.querySelectorAll('[name="listening"]').forEach((input) => input.addEventListener('change', () => (clock.playing ? listen() : play())));
  root.querySelectorAll('[name="region"], [name="tempo"]').forEach((input) => input.addEventListener('change', refresh));
}
