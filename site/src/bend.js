// The bend lens: a curve over one note, in twelfths of its length and quarter tones.
import { Desk } from './engine.js';
import { Score, onWidth } from './score.js';
import { ScorePlayer } from './player.js';
import { lead, pitchOf } from './songs.js';

const TIMES = 12;
const MOST = 6;
const [LEFT, TOP, WIDTH, HEIGHT] = [64, 26, 700, 300];
const STRING = 2;
const FRET = 10;
const NAMES = ['0', '¼', '½', '¾', 'Full', '1¼', '1½'];
const PRESETS = {
  full: [[0, 0], [6, 4], [12, 4]],
  half: [[0, 0], [6, 2], [12, 2]],
  release: [[0, 0], [4, 4], [8, 4], [12, 0]],
  pre: [[0, 4], [12, 4]],
  prerelease: [[0, 4], [4, 4], [8, 0], [12, 0]],
};

const x = (time) => LEFT + (WIDTH * time) / TIMES;
const y = (quarters) => TOP + HEIGHT - (HEIGHT * quarters) / MOST;

function curvePath(points) {
  return points.map(([time, tone], i) => {
    if (i === 0) return `M${x(time)} ${y(tone)}`;
    const [before, toneBefore] = points[i - 1];
    if (tone === toneBefore) return `L${x(time)} ${y(tone)}`;
    const corner = tone > toneBefore ? [x(time), y(toneBefore)] : [x(before), y(tone)];
    return `Q${corner.join(' ')} ${x(time)} ${y(tone)}`;
  }).join('');
}

export function startBend(root, engine, sound) {
  const plot = root.querySelector('[data-curve]');
  const host = root.querySelector('[data-score]');
  const name = root.querySelector('[data-tone]');
  const score = new Score(host, { pointsPerSpace: 9.5, label: 'The bent note in its bar' });
  const desk = new Desk(engine, lead, { width: score.width });
  const player = new ScorePlayer(sound, score, { button: root.querySelector('[data-play]') });
  let points = PRESETS.release.map((point) => [...point]);
  let dragged = null;

  const grid = Array.from({ length: TIMES + 1 }, (_, i) => `<path class="grid${i % 6 === 0 ? ' strong' : ''}" d="M${x(i)} ${TOP}V${TOP + HEIGHT}"/>`)
    .concat(NAMES.map((label, i) => `<path class="grid${i % 4 === 0 ? ' strong' : ''}" d="M${LEFT} ${y(i)}H${LEFT + WIDTH}"/><text class="scale${label === 'Full' ? ' strong' : ''}" x="${LEFT - 14}" y="${y(i) + 5}" text-anchor="end">${label}</text>`)).join('');
  plot.setAttribute('viewBox', `0 0 ${LEFT + WIDTH + 26} ${TOP + HEIGHT + 26}`);
  plot.innerHTML = `${grid}<path class="under"/><path class="curve"/><g data-points=""></g>`;
  const [under, curve, handles] = ['.under', '.curve', '[data-points]'].map((query) => plot.querySelector(query));

  function write() {
    const { document, revision } = desk.call('get_outline', {});
    desk.call('set_technique', {
      document, expected_revision: revision, bar: 1, pos: '1/4', string: STRING,
      technique: { type: 'bend', points: points.map(([time, quarter_tones]) => ({ time, quarter_tones })) },
    });
    score.show(desk.page());
    player.swap(desk.song());
  }

  function show() {
    const path = curvePath(points);
    curve.setAttribute('d', path);
    under.setAttribute('d', `${path}L${x(TIMES)} ${y(0)}L${x(0)} ${y(0)}Z`);
    [...handles.children].forEach((handle, i) => {
      const [time, tone] = points[i];
      handle.setAttribute('transform', `translate(${x(time)} ${y(tone)})`);
      handle.setAttribute('aria-valuenow', tone);
      handle.setAttribute('aria-valuetext', `${NAMES[tone]} tone, ${time} twelfths into the note`);
    });
    const most = Math.max(...points.map(([, tone]) => tone));
    name.textContent = most === 0 ? 'No bend' : most === 4 ? 'A full tone' : `${NAMES[most]} tone`;
  }

  function build() {
    handles.innerHTML = points.map((_, i) => `<g class="handle" tabindex="0" role="slider" aria-label="Point ${i + 1} of the bend" aria-valuemin="0" aria-valuemax="${MOST}" data-point="${i}"><circle r="26" class="reach"/><circle r="10" class="dot"/></g>`).join('');
    show();
    write();
  }

  function move(index, time, tone) {
    const first = index === 0;
    const last = index === points.length - 1;
    const least = first ? 0 : points[index - 1][0] + (last ? 0 : 1);
    const most = last ? TIMES : points[index + 1][0] - 1;
    const next = [first ? 0 : last ? TIMES : Math.min(most, Math.max(least, time)), Math.min(MOST, Math.max(0, tone))];
    if (next.join() === points[index].join()) return false;
    points[index] = next;
    show();
    write();
    return true;
  }

  plot.addEventListener('pointerdown', (event) => {
    const handle = event.target.closest('[data-point]');
    if (!handle) return;
    event.preventDefault();
    handle.focus({ preventScroll: true });
    plot.setPointerCapture(event.pointerId);
    dragged = Number(handle.dataset.point);
    if (player.playing) return;
    sound.pick(STRING, pitchOf(STRING, FRET), 0.85);
    sound.bend(STRING, points[dragged][1] / 2);
  });
  plot.addEventListener('pointermove', (event) => {
    if (dragged === null) return;
    const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(plot.getScreenCTM().inverse());
    const exact = Math.min(MOST, Math.max(0, ((TOP + HEIGHT - at.y) / HEIGHT) * MOST));
    if (!player.playing) sound.bend(STRING, exact / 2);
    move(dragged, Math.round(((at.x - LEFT) / WIDTH) * TIMES), Math.round(exact));
  });
  const letGo = () => {
    if (dragged === null) return;
    dragged = null;
    if (sound.on && !player.playing) player.play(desk.song());
  };
  plot.addEventListener('pointerup', letGo);
  plot.addEventListener('pointercancel', letGo);
  plot.addEventListener('keydown', (event) => {
    const step = { ArrowUp: [0, 1], ArrowDown: [0, -1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] }[event.key];
    const handle = event.target.closest('[data-point]');
    if (!step || !handle) return;
    event.preventDefault();
    const index = Number(handle.dataset.point);
    move(index, points[index][0] + step[0], points[index][1] + step[1]);
  });

  root.querySelectorAll('[data-preset]').forEach((button) => button.addEventListener('click', () => {
    points = PRESETS[button.dataset.preset].map((point) => [...point]);
    build();
    if (sound.on) player.play(desk.song());
  }));
  root.querySelector('[data-play]').addEventListener('click', () => (player.playing ? player.stop() : player.play(desk.song())));
  onWidth(host, () => {
    desk.setWidth(score.width);
    score.show(desk.page());
  });
  build();
}
