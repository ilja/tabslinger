// A page with one bar for each group of techniques. A bar plays when it is pressed.
import { Desk } from './engine.js';
import { Score, onWidth } from './score.js';
import { ScorePlayer } from './player.js';
import { barsOf, techniques } from './songs.js';

export function startTechniques(root, engine, sound) {
  const host = root.querySelector('[data-score]');
  const index = root.querySelector('[data-index]');
  const score = new Score(host, { pointsPerSpace: 8, label: 'One bar for each group of techniques' });
  const desk = new Desk(engine, techniques, { width: score.width });
  let sounding = null;
  const player = new ScorePlayer(sound, score, { onStop: () => mark(null) });

  index.innerHTML = techniques.bars.map(({ section }, bar) => `<li><button type="button" data-bar="${bar}">${section}</button></li>`).join('');

  function mark(bar) {
    sounding = bar;
    root.querySelectorAll('[data-bar]').forEach((node) => node.classList.toggle('current', Number(node.dataset.bar) === bar));
  }

  async function play(bar) {
    if (sounding === bar) return player.stop();
    const offset = score.page.times.find((time) => time.bar === bar).at;
    await player.play(barsOf(techniques, bar, bar + 1), { offset });
    mark(bar);
  }

  function show() {
    score.show(desk.page());
    const areas = score.bars().map(({ bar, left, right, y, top, bottom }) => `<rect class="bar-area" data-bar="${bar}" x="${left}" y="${y + top - 5}" width="${right - left}" height="${bottom - top + 7}" rx=".6"/>`);
    score.svg.insertAdjacentHTML('afterbegin', areas.join(''));
    mark(sounding);
  }

  host.addEventListener('click', (event) => {
    const at = score.place(event);
    const span = at && score.bars().find(({ system, left, right }) => system === at.system && at.x >= left && at.x < right);
    if (span) play(span.bar);
  });
  host.addEventListener('pointermove', (event) => {
    const at = score.place(event);
    const span = at && score.bars().find(({ system, left, right }) => system === at.system && at.x >= left && at.x < right);
    host.querySelectorAll('.bar-area').forEach((area) => area.classList.toggle('near', Number(area.dataset.bar) === span?.bar));
  });
  host.addEventListener('pointerleave', () => host.querySelectorAll('.near').forEach((area) => area.classList.remove('near')));
  index.addEventListener('click', (event) => {
    const button = event.target.closest('[data-bar]');
    if (button) play(Number(button.dataset.bar));
  });
  onWidth(host, () => {
    desk.setWidth(score.width);
    show();
  });
  show();
}
