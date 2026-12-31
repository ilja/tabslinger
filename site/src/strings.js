// Six strings across the page. Each is a row of points that pull on their neighbours, so a pluck runs
// to both ends and comes back.
import { pitchOf } from './songs.js';

const POINT_GAP = 9;
const MOST_POINTS = 260;
const STEPS = 5;
const PULL = 0.34;
const GAUGES = [1.1, 1.5, 1.9, 2.5, 3.1, 3.8];

const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');

class StringRow {
  constructor(index) {
    this.index = index;
    this.energy = 0;
  }

  resize(points) {
    this.y = new Float32Array(points);
    this.v = new Float32Array(points);
    this.points = points;
  }

  pluck(at, height) {
    const centre = at * (this.points - 1);
    const reach = Math.max(5, this.points * 0.05);
    for (let i = 1; i < this.points - 1; i++) {
      const away = Math.abs(i - centre) / reach;
      if (away < 1) this.y[i] += height * (1 - away);
    }
    this.energy = 1;
  }

  /** The pick holds the string at `at`, `height` from its rest. */
  hold(at, height) {
    const centre = Math.max(1, Math.min(this.points - 2, Math.round(at * (this.points - 1))));
    for (let i = 0; i < this.points; i++) {
      this.y[i] = i < centre ? (height * i) / centre : (height * (this.points - 1 - i)) / (this.points - 1 - centre);
      this.v[i] = 0;
    }
    this.energy = 1;
  }

  step() {
    if (this.energy < 0.002) return;
    const { y, v, points } = this;
    const loss = 0.9972 - (5 - this.index) * 0.0003;
    for (let n = 0; n < STEPS; n++) {
      for (let i = 1; i < points - 1; i++) v[i] = (v[i] + 0.55 * (y[i - 1] + y[i + 1] - 2 * y[i])) * loss;
      for (let i = 1; i < points - 1; i++) y[i] += v[i];
    }
    let most = 0;
    for (let i = 0; i < points; i += 3) most = Math.max(most, Math.abs(y[i]));
    this.energy = Math.min(1, most / 5);
    if (this.energy < 0.002) {
      y.fill(0);
      v.fill(0);
    }
  }
}

/** A tab that streams past a playhead, on strings that can be strummed. */
export class StringStage {
  constructor(canvas, { sound, notes, length, bars, clock, chordAt, headAt = 0.36, pixelsPerSecond = 190, trace = null, loopMark = false }) {
    Object.assign(this, { canvas, sound, notes, length, bars, clock, chordAt, headAt, pixelsPerSecond, trace, loopMark });
    this.context = canvas.getContext('2d');
    this.rows = GAUGES.map((_, i) => new StringRow(i));
    this.lit = new Map();
    this.held = null;
    this.last = null;
    this.visible = false;
    new ResizeObserver(() => this.resize()).observe(canvas);
    new IntersectionObserver(([entry]) => {
      this.visible = entry.isIntersecting;
      if (this.visible) requestAnimationFrame(() => this.frame());
    }).observe(canvas);
    this.listenToPointer();
    this.resize();
  }

  resize() {
    const ratio = Math.min(devicePixelRatio, 2);
    this.width = this.canvas.clientWidth;
    this.height = this.canvas.clientHeight;
    this.canvas.width = this.width * ratio;
    this.canvas.height = this.height * ratio;
    this.context.setTransform(ratio, 0, 0, ratio, 0, 0);
    this.gap = this.height / 7.4;
    const points = Math.min(MOST_POINTS, Math.round(this.width / POINT_GAP));
    this.rows.forEach((row) => row.resize(points));
    this.ink = this.context.createLinearGradient(0, 0, this.width, 0);
    [[0, '#8f7cc9'], [0.38, '#cbbcf7'], [0.7, '#9feadb'], [1, '#4fa9a6']].forEach(([at, colour]) => this.ink.addColorStop(at, colour));
  }

  rowY(row) {
    return this.gap * (row + 1.2);
  }

  /** Sounds and shows a string from 1 to 6, picked at `at` of its length. */
  strike(string, { at = this.headAt, strength = 0.8, fret = this.chordAt(this.now)[string - 1], heard = true, up = false } = {}) {
    this.rows[string - 1].pluck(at, (up ? -1 : 1) * this.gap * PULL * strength);
    if (heard) this.sound.pick(string, pitchOf(string, fret), 0.35 + 0.5 * strength);
  }

  listenToPointer() {
    let before = null;
    const place = (event) => {
      const box = this.canvas.getBoundingClientRect();
      return { x: event.clientX - box.left, y: event.clientY - box.top, time: event.timeStamp };
    };
    this.canvas.addEventListener('pointermove', (event) => {
      const now = place(event);
      if (before) this.strum(before, now);
      before = now;
    });
    this.canvas.addEventListener('pointerdown', (event) => {
      const now = place(event);
      const row = Math.round(now.y / this.gap - 1.2);
      if (this.rows[row]) this.strike(row + 1, { at: now.x / this.width });
      before = now;
    });
    this.canvas.addEventListener('pointerleave', () => {
      this.release();
      before = null;
    });
  }

  strum(from, to) {
    const speed = Math.abs(to.y - from.y) / Math.max(1, to.time - from.time);
    const down = to.y > from.y;
    if (this.held) {
      const pull = to.y - this.rowY(this.held.row);
      if (Math.abs(pull) < this.gap * PULL && Math.sign(pull) !== -this.held.side) this.held = { ...this.held, at: to.x / this.width, pull };
      else this.release(speed);
    }
    const crossed = this.rows.map((_, i) => i).filter((i) => {
      const y = this.rowY(i);
      return down ? from.y < y && to.y >= y : from.y > y && to.y <= y;
    });
    if (!down) crossed.reverse();
    crossed.forEach((row, i) => {
      const pull = to.y - this.rowY(row);
      if (i === crossed.length - 1 && Math.abs(pull) < this.gap * PULL) this.held = { row, at: to.x / this.width, pull, side: down ? 1 : -1 };
      else this.strike(row + 1, { at: to.x / this.width, strength: Math.min(1, 0.45 + speed / 3), up: !down });
    });
  }

  release(speed = 0) {
    if (!this.held) return;
    const { row } = this.held;
    this.held = null;
    this.sound.pick(row + 1, pitchOf(row + 1, this.chordAt(this.now)[row]), Math.min(0.95, 0.5 + speed / 4));
  }

  frame() {
    if (!this.visible) return;
    this.now = this.clock();
    this.pluckPassed();
    this.rows.forEach((row) => (this.held?.row === row.index ? row.hold(this.held.at, this.held.pull) : row.step()));
    this.paint();
    requestAnimationFrame(() => this.frame());
  }

  /** The notes that went by the playhead since the last frame. */
  pluckPassed() {
    const before = this.last;
    this.last = this.now;
    if (before === null || reducedMotion.matches || Math.abs(this.now - before) > 0.4) return;
    for (const note of this.notes) {
      if (note.at > before && note.at <= this.now) {
        this.strike(note.string, { strength: note.muted ? 0.35 : 0.85, heard: false });
        this.lit.set(note, performance.now());
      }
    }
  }

  paint() {
    const { context: c, width, height, gap } = this;
    c.clearRect(0, 0, width, height);
    this.trace?.(c, this);
    this.paintBars(c);
    c.strokeStyle = this.ink;
    c.lineJoin = 'round';
    for (const row of this.rows) {
      const rest = this.rowY(row.index);
      const step = width / (row.points - 1);
      const line = (sign) => {
        c.beginPath();
        for (let i = 0; i < row.points; i++) c.lineTo(i * step, rest + sign * row.y[i]);
        c.stroke();
      };
      const gauge = GAUGES[row.index] * Math.min(1, gap / 44 + 0.25);
      if (row.energy > 0.002) {
        c.globalCompositeOperation = 'lighter';
        c.globalAlpha = 0.13 * row.energy;
        c.lineWidth = gauge * 6;
        line(1);
        c.globalAlpha = 0.34 * row.energy;
        c.lineWidth = gauge;
        line(-1);
        c.globalCompositeOperation = 'source-over';
      }
      c.globalAlpha = 0.5 + 0.5 * row.energy;
      c.lineWidth = gauge;
      line(1);
    }
    c.globalAlpha = 1;
    this.paintNotes(c);
  }

  xOf(at) {
    return this.width * this.headAt + (at - this.now) * this.pixelsPerSecond;
  }

  paintBars(c) {
    const top = this.rowY(0);
    const bottom = this.rowY(5);
    for (let i = 0; i < this.bars.length; i++) {
      const seam = this.loopMark && i === 0;
      c.strokeStyle = seam ? 'rgb(94 179 246 / .85)' : 'rgb(203 188 247 / .28)';
      c.lineWidth = seam ? 2.5 : 1.5;
      for (const x of this.places(this.bars[i])) {
        c.beginPath();
        c.moveTo(x - 24, seam ? top - this.gap * 0.45 : top);
        c.lineTo(x - 24, seam ? bottom + this.gap * 0.45 : bottom);
        c.stroke();
      }
    }
    const x = this.width * this.headAt;
    c.strokeStyle = '#f5921f';
    c.lineWidth = 2;
    c.beginPath();
    c.moveTo(x, this.rowY(0) - this.gap * 0.75);
    c.lineTo(x, this.rowY(5) + this.gap * 0.75);
    c.stroke();
  }

  /** Where `at` shows on a stream that starts over at `length`. */
  places(at) {
    return [-this.length, 0, this.length, 2 * this.length].map((turn) => this.xOf(at + turn)).filter((x) => x > -60 && x < this.width + 60);
  }

  paintNotes(c) {
    const size = Math.min(24, Math.max(13, this.gap * 0.5));
    c.font = `600 ${size}px "Inter"`;
    c.textAlign = 'center';
    c.textBaseline = 'middle';
    const time = performance.now();
    for (const note of this.notes) {
      const glow = this.lit.has(note) ? Math.max(0, 1 - (time - this.lit.get(note)) / 420) : 0;
      if (this.lit.has(note) && glow === 0) this.lit.delete(note);
      for (const x of this.places(note.at)) {
        const y = this.rowY(note.string - 1);
        const w = size * (String(note.fret).length > 1 ? 1.75 : 1.25);
        const h = size * 1.42;
        c.fillStyle = glow ? `rgb(245 146 31 / ${0.35 + 0.65 * glow})` : 'rgb(27 32 61 / .92)';
        c.beginPath();
        c.roundRect(x - w / 2, y - h / 2, w, h, size * 0.34);
        c.fill();
        c.fillStyle = glow > 0.3 ? '#1c1408' : x < this.width * this.headAt ? 'rgb(226 222 245 / .5)' : '#f2effc';
        c.fillText(note.fret, x, y + size * 0.05);
      }
    }
  }
}

