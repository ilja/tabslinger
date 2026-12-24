// The app's own code, compiled to WebAssembly. One instance runs here for the pages, another in the
// audio worklet for the sound.
const encoder = new TextEncoder();
const decoder = new TextDecoder();

export function instantiate(module) {
  const { exports } = new WebAssembly.Instance(module, {});
  exports.__wasm_call_ctors?.();
  return exports;
}

/** Calls `use(pointer, length)` with `bytes` in the memory of the engine. */
export function withBytes(engine, bytes, use) {
  const pointer = engine.blood_alloc(bytes.length || 1, 16) >>> 0;
  new Uint8Array(engine.memory.buffer, pointer, bytes.length).set(bytes);
  try {
    return use(pointer, bytes.length);
  } finally {
    engine.blood_free(pointer, bytes.length || 1);
  }
}

export const KEY = { digit: 0, left: 1, right: 2, up: 3, down: 4, length: 5, halve: 6, double: 7, dot: 8, tie: 9, rest: 10, delete: 11, pad: 12, undo: 13, redo: 14, toggle: 15, addBar: 16 };
export const TOGGLE = { H: 0, V: 1, trill: 2, A: 3, K: 4, pop: 5, P: 6, L: 7, X: 8, O: 9, '>': 10, "'": 11, tremolo: 12, U: 13, '<': 14, M: 15, I: 16 };

/** An open song: the app's document, cursor and engraver. */
export class Desk {
  #engine;
  #handle;

  constructor(engine, song, { width = 100, header = 0 } = {}) {
    this.#engine = engine;
    this.#handle = withBytes(engine, encoder.encode(JSON.stringify(song)), (p, n) => engine.web_desk_new(p, n, width, header));
    if (!this.#handle) throw new Error('The engine does not read this song.');
  }

  /** "nothing", "edited", "moved" or "refused". */
  press(kind, value = 0) {
    return ['nothing', 'edited', 'moved', 'refused'][this.#engine.web_desk_press(this.#handle, kind, value)];
  }

  point(system, x, y) {
    return Boolean(this.#engine.web_desk_point(this.#handle, system, x, y));
  }

  setWidth(width) {
    this.#engine.web_desk_page_width(this.#handle, width);
  }

  /** Runs one of the app's MCP tools. */
  call(tool, args) {
    const e = this.#engine;
    withBytes(e, encoder.encode(tool), (tp, tn) =>
      withBytes(e, encoder.encode(JSON.stringify(args)), (ap, an) => e.web_desk_call(this.#handle, tp, tn, ap, an)));
    return JSON.parse(this.answer());
  }

  song() {
    this.#engine.web_desk_song(this.#handle);
    return JSON.parse(this.answer());
  }

  page() {
    this.#engine.web_desk_page(this.#handle);
    return parsePage(this.answer());
  }

  answer() {
    const e = this.#engine;
    const length = e.web_desk_out_len(this.#handle);
    const pointer = e.blood_alloc(length || 1, 16) >>> 0;
    e.web_desk_out(this.#handle, pointer, length);
    const text = decoder.decode(new Uint8Array(e.memory.buffer, pointer, length));
    e.blood_free(pointer, length || 1);
    return text;
  }

  close() {
    this.#engine.web_desk_free(this.#handle);
  }
}

/** Reads the lines of `web_desk_page`. Lengths are in staff spaces. */
export function parsePage(text) {
  const page = { systems: [], times: [], cursor: null, height: 0, length: 0 };
  let frames = 0;
  for (const line of text.split('\n')) {
    const words = line.match(/"(?:[^"\\]|\\.)*"|\S+/g);
    if (!words) continue;
    const system = page.systems.at(-1);
    const n = (i) => Number(words[i]);
    const address = () => (words.at(-1) === '-' ? null : words.at(-1));
    switch (words[0]) {
      case 'page':
        page.height = n(6);
        break;
      case 'system':
        page.systems.push({ from: n(1), to: n(2), y: n(3), height: n(4), width: n(5), items: [], columns: [] });
        break;
      case 'line':
        system.items.push({ kind: 'line', role: words[1], x1: n(2), y1: n(3), x2: n(4), y2: n(5), w: n(6), address: address() });
        break;
      case 'rect':
        system.items.push({ kind: 'rect', x: n(1), y: n(2), w: n(3), h: n(4), address: address() });
        break;
      case 'beam':
        system.items.push({ kind: 'polygon', points: words.slice(1, 9).map(Number), address: address() });
        break;
      case 'polygon':
        system.items.push({ kind: 'polygon', points: words.slice(2, 2 + 2 * n(1)).map(Number), address: address() });
        break;
      case 'glyph':
      case 'bar-rest':
        system.items.push({ kind: 'glyph', ghost: words[0] === 'bar-rest', code: parseInt(words[1].slice(2), 16), x: n(2), y: n(3), em: n(4), address: words[0] === 'glyph' ? address() : null });
        break;
      case 'ghost':
        system.items.push({ kind: 'ghost', code: parseInt(words[1].slice(2), 16), x: n(2), y: n(3), em: n(4), staff: words.slice(5, 9).map(Number), tab: words[9] === '-' ? null : words.slice(9, 13).map(Number) });
        break;
      case 'text':
        system.items.push({ kind: 'text', role: words[1], x: n(2), y: n(3), size: n(4), value: JSON.parse(words[5]), address: address() });
        break;
      case 'stroke':
        system.items.push(parseStroke(words, address()));
        break;
      case 'section':
        system.items.push({ kind: 'section', x: n(1), y: n(2), w: n(3), h: n(4) });
        break;
      case 'pill':
        system.items.push({ kind: 'pill', tone: words[1], x: n(2), y: n(3), w: n(4), value: JSON.parse(words[5]) });
        break;
      case 'column':
        system.columns.push({ bar: n(1), beat: n(2), x: n(3), voice: words[4] ? n(5) : 0 });
        break;
      case 'frame':
        Object.assign(page.systems[frames++], { staffTop: n(1), tabTop: n(2), tabBottom: n(3), body: n(4) });
        break;
      case 'cursor':
        page.cursor = { system: n(1), bar: n(2), beat: n(3), string: n(4) };
        break;
      case 'cursor-column':
        page.cursor.column = words.slice(1).map(Number);
        break;
      case 'cursor-fret':
        page.cursor.fret = words.slice(1).map(Number);
        break;
      case 'time':
        page.times.push({ at: n(1), system: n(2), x: n(3), bar: n(4), beat: n(5) });
        break;
      case 'end':
        page.length = n(1);
    }
  }
  return page;
}

function parseStroke(words, address) {
  const width = Number(words[1]);
  let i = 3;
  let dash = null;
  if (words[2] === 'dash') {
    dash = [Number(words[3]), Number(words[4])];
    i = 5;
  }
  let path = `M${words[i]} ${words[i + 1]}`;
  i += 2;
  while (words[i] === 'line' || words[i] === 'quad') {
    const count = words[i] === 'line' ? 2 : 4;
    path += `${count === 2 ? 'L' : 'Q'}${words.slice(i + 1, i + 1 + count).join(' ')}`;
    i += 1 + count;
  }
  return { kind: 'stroke', w: width, dash, path, address };
}
