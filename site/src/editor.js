// The app's editor on a song of the page.
import { Desk, KEY, TOGGLE } from './engine.js';
import { Score, onWidth } from './score.js';
import { ScorePlayer } from './player.js';
import { barsOf, nightSignal, pitchOf } from './songs.js';

const FULL_BEND = { type: 'bend', points: [{ time: 0, quarter_tones: 0 }, { time: 6, quarter_tones: 4 }, { time: 12, quarter_tones: 4 }] };

const PLAIN_KEYS = {
  ArrowLeft: [KEY.left], ArrowRight: [KEY.right], ArrowUp: [KEY.up], ArrowDown: [KEY.down],
  '[': [KEY.halve], ']': [KEY.double], '.': [KEY.dot], t: [KEY.tie], r: [KEY.rest], Backspace: [KEY.delete], Delete: [KEY.delete],
};

export function commandOf(event) {
  const { key, metaKey, ctrlKey, shiftKey, altKey, code } = event;
  if (altKey) return null;
  if ((metaKey || ctrlKey) && key.toLowerCase() === 'z') return [shiftKey ? KEY.redo : KEY.undo];
  if (ctrlKey && /^Digit[1-8]$/.test(code)) return [KEY.length, Number(code.at(-1))];
  if (metaKey || ctrlKey) return null;
  if (/^[0-9]$/.test(key)) return [KEY.digit, Number(key)];
  if (key === ' ') return shiftKey ? [KEY.pad] : ['play'];
  if (key.toLowerCase() === 'b') return ['bend'];
  if (PLAIN_KEYS[key]) return PLAIN_KEYS[key];
  const toggle = TOGGLE[key.length === 1 ? key.toUpperCase() : key];
  return toggle === undefined || (shiftKey && /[a-z]/i.test(key)) ? null : [KEY.toggle, toggle];
}

export function startEditor(root, engine, sound) {
  const host = root.querySelector('[data-score]');
  const place = root.querySelector('[data-place]');
  const pace = root.querySelector('[data-pace]');
  const note = root.querySelector('[data-note]');
  const score = new Score(host, { pointsPerSpace: 8.6, label: 'Night Signal, a score you can edit' });
  const desk = new Desk(engine, barsOf(nightSignal, 0, 4), { width: score.width });
  const player = new ScorePlayer(sound, score, { button: root.querySelector('[data-command="play"]') });

  function show() {
    const page = desk.page();
    score.show(page, { cursor: true });
    const { bar, beat, string } = page.cursor;
    place.textContent = `bar ${bar + 1} · beat ${beat + 1} · string ${string}`;
  }

  function noteUnderCursor() {
    const { bar, beat, string } = score.page.cursor;
    return desk.song().tracks[0].bars[bar].voices[0].beats[beat]?.notes?.find((candidate) => candidate.string === string);
  }

  function hearNote() {
    const found = noteUnderCursor();
    if (found && found.fret !== 'x' && !player.playing) sound.pick(found.string, pitchOf(found.string, found.fret), 0.75, found.marks?.palm_mute ? 0.75 : 0);
  }

  function bend() {
    const { bar, beat, string } = score.page.cursor;
    const found = noteUnderCursor();
    if (!found) return 'There is no note here to bend.';
    const { document, revision } = desk.call('get_outline', {});
    const pos = desk.call('get_bars', { document, first_bar: bar + 1, last_bar: bar + 1 }).text.split('\n').filter((line) => line.startsWith('pos '))[beat].split(' ')[1];
    const reply = desk.call(found.marks?.bend ? 'clear_technique' : 'set_technique', {
      document, expected_revision: revision, bar: bar + 1, pos, string, technique: found.marks?.bend ? 'bend' : FULL_BEND,
    });
    return reply.ok ? '' : reply.message;
  }

  function run([command, value]) {
    if (command === 'play') return player.playing ? player.stop() : player.play(desk.song());
    const began = performance.now();
    const refusal = command === 'bend' ? bend() : null;
    const done = command === 'bend' ? (refusal ? 'refused' : 'edited') : desk.press(command, value);
    const took = performance.now() - began;
    note.textContent = done === 'refused' ? refusal || desk.answer() : '';
    show();
    if (done !== 'edited') return;
    pace.textContent = `edited and engraved in ${took.toFixed(took < 1 ? 2 : 1)} ms`;
    player.swap(desk.song());
    if (command === KEY.digit || command === KEY.toggle || command === 'bend') hearNote();
  }

  host.addEventListener('keydown', (event) => {
    const command = commandOf(event);
    if (!command) return;
    event.preventDefault();
    run(command);
  });
  host.addEventListener('pointerdown', (event) => {
    const at = score.place(event);
    if (at && desk.point(at.system, at.x, at.y)) {
      show();
      hearNote();
    }
  });
  root.addEventListener('click', (event) => {
    const button = event.target.closest('[data-command]');
    if (!button) return;
    const { command, value } = button.dataset;
    run(command in KEY ? [KEY[command], Number(value ?? 0)] : command === 'mark' ? [KEY.toggle, TOGGLE[value]] : [command]);
    if (event.detail) host.focus({ preventScroll: true });
  });
  // From the first note, so that every key has something to work on.
  while (desk.page().cursor.string < 5) desk.press(KEY.down);
  onWidth(host, () => {
    desk.setWidth(score.width);
    show();
  });
  show();
}
