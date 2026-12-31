import { Desk, instantiate } from './engine.js';
import { Score, onWidth } from './score.js';
import { ScorePlayer } from './player.js';
import { Sound } from './sound.js';
import { startAgent } from './agent.js';
import { startBend } from './bend.js';
import { startEditor } from './editor.js';
import { startAmp, startOpening } from './stages.js';
import { startStrip } from './strip.js';
import { startTechniques } from './techniques.js';
import { barsOf, cleanToRiff, duet, lastChord, lead, nightSignal, nightSignalInFull, opening, techniques } from './songs.js';

const find = (query) => document.querySelector(query);

/** The build puts the engine into the page, packed and as text. */
async function unpack(id) {
  const packed = await fetch(`data:application/octet-stream;base64,${find(id).textContent.trim()}`);
  return new Uint8Array(await new Response(packed.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer());
}

function startSwitches(sound, stage) {
  const switches = document.querySelectorAll('[data-plug]');
  const show = () => switches.forEach((button) => {
    button.setAttribute('aria-pressed', sound.on);
    const label = sound.on ? 'Mute' : 'Turn sound on';
    if (button.hasAttribute('aria-label')) button.setAttribute('aria-label', label);
    if (button.hasAttribute('title')) button.setAttribute('title', label);
    const word = button.querySelector('[data-word]');
    if (word) word.textContent = sound.on ? 'Mute' : 'Sound on';
  });
  sound.addEventListener('turn', show);
  switches.forEach((button) => button.addEventListener('click', () => (sound.on ? sound.unplug() : stage.play())));
}

function startVolume(sound) {
  const slider = find('#volume');
  const follow = () => {
    slider.style.setProperty('--share', slider.value / slider.max);
    sound.setVolume(slider.valueAsNumber);
  };
  slider.addEventListener('input', follow);
  follow();
}

function startCopy() {
  document.querySelectorAll('[data-copy]').forEach((button) => {
    let reset;
    button.addEventListener('click', async () => {
      const text = button.closest('.brew-cmd')?.querySelector('[data-copy-text]')?.textContent?.trim();
      if (!text) return;
      try {
        await navigator.clipboard.writeText(text);
        button.textContent = 'Copied';
        clearTimeout(reset);
        reset = setTimeout(() => { button.textContent = 'Copy'; }, 1800);
      } catch {}
    });
  });
}

function startPaper(engine) {
  const host = find('#paper-score');
  const score = new Score(host, { pointsPerSpace: 5.6, label: 'Night Signal, as it is printed' });
  const desk = new Desk(engine, nightSignalInFull, { width: score.width });
  const show = () => score.show(desk.page());
  onWidth(host, () => {
    desk.setWidth(score.width);
    show();
  });
  show();
}

function startLastChord(engine, sound) {
  const host = find('#last-chord');
  const score = new Score(host, { pointsPerSpace: 12, label: 'The last chord, held' });
  const desk = new Desk(engine, lastChord, { width: 40 });
  const player = new ScorePlayer(sound, score);
  score.show(desk.page());
  host.addEventListener('click', () => player.play(lastChord));
}

async function start() {
  const wasm = await unpack('#engine');
  const engine = instantiate(new WebAssembly.Module(wasm));
  // Not a blob: a page opened from the disk may not load a worklet from one.
  const workletUrl = `data:text/javascript;charset=utf-8,${encodeURIComponent(find('#worklet').textContent)}`;
  const sound = new Sound(wasm, workletUrl);
  await document.fonts.ready;

  startSwitches(sound, startOpening(find('#strings'), engine, sound));
  startVolume(sound);
  startStrip(find('.strip'), [opening, barsOf(nightSignal, 0, 4), duet, cleanToRiff, techniques, nightSignal, lastChord]);
  startEditor(find('#write'), engine, sound);
  startBend(find('#bend'), engine, sound);
  startTechniques(find('#techniques'), engine, sound);
  startAmp(find('#sound'), engine, sound);
  startAgent(find('#agent'), engine, sound);
  startPaper(engine);
  startCopy();
  startLastChord(engine, sound);
  document.documentElement.dataset.ready = '';
}

start();
