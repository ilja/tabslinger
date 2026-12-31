// The two places where a tab streams over strings: the opening, and the riff through the amp.
import { Desk } from './engine.js';
import { StringStage } from './strings.js';
import { barStarts, notesInTime } from './strums.js';
import { OPENING_CHORDS, atTempo, barsOf, cleanToRiff, opening, pitchOf, repeated } from './songs.js';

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

function barTicks(song, barIndex) {
  const all = song.tracks[0].bars.flatMap(({ voices }) => voices[0].beats.flatMap(({ notes = [] }) => notes.filter(({ fret }) => fret !== 'x').map(({ string, fret }) => pitchOf(string, fret))));
  const [low, high] = [Math.min(...all), Math.max(...all)];
  const beats = song.tracks[0].bars[barIndex].voices[0].beats;
  return beats.flatMap(({ notes = [] }, i) => notes.filter(({ fret }) => fret !== 'x').map(({ string, fret }) => {
    const y = 17 - (14 * (pitchOf(string, fret) - low)) / (high - low || 1);
    return `<path d="M${((100 * i) / beats.length).toFixed(1)} ${y.toFixed(1)}h${(88 / beats.length).toFixed(1)}"/>`;
  })).join('');
}

export function startAmp(root, engine, sound) {
  const button = root.querySelector('[data-play]');
  const strip = root.querySelector('[data-loop-strip]');
  const totalBars = cleanToRiff.bars.length;
  const chosen = () => Number(root.querySelector('[name="listening"]:checked').value);
  const tempo = () => Number(root.querySelector('[name="tempo"]:checked').value);
  let range = [0, totalBars];

  strip.innerHTML = cleanToRiff.bars.map((bar, i) => {
    const label = bar.section ? `<b>${bar.section}</b>` : '';
    return `<div class="loop-bar" data-bar-slot="${i}"><span class="loop-bar-head">${i + 1}${label}</span><svg class="loop-ticks" viewBox="0 0 100 20" preserveAspectRatio="none" aria-hidden="true">${barTicks(cleanToRiff, i)}</svg></div>`;
  }).join('')
    + '<div class="loop-window" data-loop-window=""><button class="loop-grip" type="button" data-grip="start" aria-label="Loop start bar"></button><button class="loop-grip" type="button" data-grip="end" aria-label="Loop end bar"></button></div>'
    + '<i class="loop-head" data-loop-head=""></i>';

  const barSlots = [...strip.querySelectorAll('[data-bar-slot]')];
  const loopWindow = strip.querySelector('[data-loop-window]');
  const loopHead = strip.querySelector('[data-loop-head]');

  const buildSong = () => {
    const [from, to] = range;
    return { from, to, song: atTempo(barsOf(cleanToRiff, from, to), tempo()) };
  };
  let current = buildSong();
  let stream = streamOf(engine, current.song);
  let riffAt = current.from >= 2 ? 0 : current.to <= 2 ? Infinity : stream.bars[2 - current.from];
  const clock = new StreamClock(sound, stream.length);
  const paint = paintWave(sound);
  const powerChord = () => [7, 8, 9, 9, 7, 0];

  const paintStrip = () => {
    const [from, to] = range;
    loopWindow.style.insetInlineStart = `${(from / totalBars) * 100}%`;
    loopWindow.style.inlineSize = `${((to - from) / totalBars) * 100}%`;
    barSlots.forEach((slot, i) => slot.classList.toggle('in-loop', i >= from && i < to));
    const key = `${from}-${to}`;
    root.querySelectorAll('[name="region"]').forEach((input) => { input.checked = input.value === key; });
  };

  const stage = new StringStage(root.querySelector('canvas'), { sound, ...stream, clock: () => clock.now(), chordAt: powerChord, pixelsPerSecond: 230, loopMark: true, trace: (c, view) => {
    paint(c, view);
    const hot = clock.playing && (chosen() === 1 || (chosen() === -1 && view.now >= riffAt));
    root.dataset.amp = hot ? 'hot' : 'cool';
    const [from, to] = range;
    const share = stream.length > 0 ? (view.now % stream.length) / stream.length : 0;
    loopHead.style.insetInlineStart = `${((from + share * (to - from)) / totalBars) * 100}%`;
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
    paintStrip();
    current = buildSong();
    stream = streamOf(engine, current.song);
    riffAt = current.from >= 2 ? 0 : current.to <= 2 ? Infinity : stream.bars[2 - current.from];
    Object.assign(stage, { notes: stream.notes, bars: stream.bars, length: stream.length, last: null });
    stage.lit.clear();
    clock.setLength(stream.length);
    if (clock.playing) play();
  };

  let dragging = null;
  strip.addEventListener('pointerdown', (event) => {
    const grip = event.target.closest('[data-grip]');
    if (!grip) return;
    event.preventDefault();
    dragging = grip.dataset.grip;
    strip.classList.add('dragging');
    strip.setPointerCapture(event.pointerId);
  });
  strip.addEventListener('pointermove', (event) => {
    if (!dragging) return;
    const box = strip.getBoundingClientRect();
    const edge = Math.max(0, Math.min(totalBars, Math.round(((event.clientX - box.left) / box.width) * totalBars)));
    const next = dragging === 'start' ? [Math.min(edge, range[1] - 1), range[1]] : [range[0], Math.max(edge, range[0] + 1)];
    if (next[0] === range[0] && next[1] === range[1]) return;
    range = next;
    refresh();
  });
  const endDrag = () => {
    if (!dragging) return;
    dragging = null;
    strip.classList.remove('dragging');
  };
  strip.addEventListener('pointerup', endDrag);
  strip.addEventListener('pointercancel', endDrag);

  button.addEventListener('click', () => (clock.playing ? clock.stop() : play()));
  root.querySelectorAll('[name="listening"]').forEach((input) => input.addEventListener('change', () => (clock.playing ? listen() : play())));
  root.querySelectorAll('[name="region"]').forEach((input) => input.addEventListener('change', () => {
    range = input.value.split('-').map(Number);
    refresh();
  }));
  root.querySelectorAll('[name="tempo"]').forEach((input) => input.addEventListener('change', refresh));
  paintStrip();
}
