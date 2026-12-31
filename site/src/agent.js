// An agent's session on the page. The requests run through the tools of the app, and the replies are theirs.
import { Desk, KEY } from './engine.js';
import { Score, onWidth } from './score.js';
import { ScorePlayer } from './player.js';
import { duet } from './songs.js';

const write = (bar, pos, length, note, extra) => {
  const [string, fret] = note.split(':').map(Number);
  return { tool: 'write_beat', bar, pos, length, notes: [{ string, fret }], ...extra };
};
const technique = (bar, pos, string, marks) => ({ tool: 'set_technique', bar, pos, string, technique: marks });

const ANSWER = [
  write(3, '0', '1/8', '3:9'), write(3, '1/8', '1/8', '2:8'), write(3, '1/4', '1/4', '2:10'),
  write(3, '1/2', '1/8', '1:7', { tuplet: '3:2' }), write(3, '7/12', '1/8', '2:10', { tuplet: '3:2' }), write(3, '2/3', '1/8', '2:8', { tuplet: '3:2' }),
  write(3, '3/4', '1/4', '3:9'),
  write(4, '0', '1/8', '3:7'), write(4, '1/8', '1/8', '3:9'), write(4, '1/4', '1/2', '4:9', { dots: 1 }),
  technique(3, '1/4', 2, { type: 'bend', points: [{ time: 0, quarter_tones: 0 }, { time: 6, quarter_tones: 4 }, { time: 12, quarter_tones: 4 }] }),
  technique(3, '3/4', 3, { type: 'vibrato' }),
  technique(4, '0', 3, { type: 'legato' }),
  technique(4, '1/4', 4, { type: 'vibrato', width: 'wide' }),
];

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const plural = (count, word) => `${count} ${word}${count === 1 ? '' : 's'}`;

export function startAgent(root, engine, sound) {
  const host = root.querySelector('[data-score]');
  const log = root.querySelector('[data-log]');
  const again = root.querySelector('[data-again]');
  const score = new Score(host, { pointsPerSpace: 8.4, label: 'The song the agent and you both edit' });
  const player = new ScorePlayer(sound, score, { button: root.querySelector('[data-play]') });
  let desk = new Desk(engine, duet, { width: score.width });
  let session = 0;

  const show = () => score.show(desk.page(), { cursor: true });

  function say(who, title, detail = '') {
    const row = document.createElement('li');
    row.dataset.who = who;
    row.innerHTML = '<b></b><span></span><code></code>';
    row.children[0].textContent = who;
    row.children[1].textContent = title;
    row.children[2].textContent = detail;
    if (!detail) row.children[2].remove();
    log.append(row);
    log.scrollTop = log.scrollHeight;
  }

  function call(tool, args) {
    const { document, revision } = desk.call('get_outline', {});
    const reply = desk.call(tool, { document, expected_revision: revision, ...args });
    const bars = (reply.touched ?? []).flatMap((touched) => touched.bars);
    show();
    score.flash(bars.map((bar) => bar - 1));
    return reply;
  }

  async function run() {
    const mine = ++session;
    const isOver = () => mine !== session;
    player.stop();
    desk.close();
    desk = new Desk(engine, duet, { width: score.width });
    show();
    log.replaceChildren();
    say('You', 'Answer my two bars. Bend into it, and end on a long B.');
    await pause(1100);
    if (isOver()) return;
    const outline = desk.call('get_outline', {});
    say('Agent', 'get_outline', `${plural(outline.bar_count, 'bar')}, ${outline.key_changes[0].key}, ${outline.tempo_changes[0].bpm} bpm, revision ${outline.revision}`);
    await pause(900);
    if (isOver()) return;
    const written = call('batch', { label: 'Answer in bars 3 and 4', steps: ANSWER });
    say('Agent', `batch “${written.label}”`, `${plural(ANSWER.length, 'step')}, one undo, revision ${written.revision}`);
    await pause(1300);
    if (isOver()) return;
    const checked = desk.call('validate', {});
    say('Agent', 'validate', `${plural(checked.errors.length, 'error')}, ${plural(checked.playability.length, 'playability note')}`);
    await pause(1500);
    if (isOver()) return;
    for (let string = 1; string < 5; string++) desk.press(KEY.down);
    desk.press(KEY.digit, 1);
    desk.press(KEY.digit, 0);
    show();
    say('You', 'Changed the first note to fret 10.');
    await pause(1500);
    if (isOver()) return;
    const undone = call('undo', { revision: written.revision });
    say('Agent', 'undo', `took back revision ${undone.undid}. Your fret 10 stays.`);
    await pause(1700);
    if (isOver()) return;
    const redone = call('redo', { revision: written.revision });
    say('Agent', 'redo', `bars 3 and 4 are back, revision ${redone.revision}`);
  }

  again.addEventListener('click', run);
  root.querySelector('[data-play]').addEventListener('click', () => (player.playing ? player.stop() : player.play(desk.song())));
  onWidth(host, () => {
    desk.setWidth(score.width);
    show();
  });
  show();
  const once = new IntersectionObserver(([entry]) => {
    if (!entry.isIntersecting) return;
    once.disconnect();
    run();
  }, { threshold: 0.35 });
  once.observe(root);
}
