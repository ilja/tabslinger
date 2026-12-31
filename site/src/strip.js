// The way through the page, drawn as the app draws a song from far away: a block for each section with
// the notes that sound in it.
import { pitchOf } from './songs.js';

function ticks(song) {
  const bars = song.tracks[0].bars;
  const notes = bars.flatMap(({ voices }, bar) => {
    const beats = voices[0].beats;
    return beats.flatMap(({ notes: chord = [] }, i) => chord.filter(({ fret }) => fret !== 'x').map(({ string, fret }) => ({ at: bar + i / beats.length, long: 1 / beats.length, pitch: pitchOf(string, fret) })));
  });
  const pitches = notes.map(({ pitch }) => pitch);
  const [low, high] = [Math.min(...pitches), Math.max(...pitches)];
  return notes.map(({ at, long, pitch }) => {
    const y = 18 - (15 * (pitch - low)) / (high - low || 1);
    return `<path d="M${((100 * at) / bars.length).toFixed(2)} ${y.toFixed(1)}h${((92 * long) / bars.length).toFixed(2)}"/>`;
  }).join('');
}

export function startStrip(strip, songs) {
  const links = [...strip.querySelectorAll('a')];
  const sections = links.map((link) => document.querySelector(link.hash));
  links.forEach((link, i) => link.insertAdjacentHTML('beforeend', `<svg viewBox="0 0 100 20" preserveAspectRatio="none" aria-hidden="true">${ticks(songs[i])}</svg>`));
  const head = strip.querySelector('[data-head]');

  function follow() {
    const middle = innerHeight * 0.45;
    const tops = sections.map((section) => section.getBoundingClientRect().top);
    const index = Math.max(0, tops.findLastIndex((top) => top <= middle));
    const box = sections[index].getBoundingClientRect();
    const share = Math.min(1, Math.max(0, (middle - box.top) / box.height));
    const link = links[index];
    head.style.translate = `${link.offsetLeft + link.offsetWidth * share}px 0`;
    links.forEach((candidate, i) => (i === index ? candidate.setAttribute('aria-current', 'true') : candidate.removeAttribute('aria-current')));
  }

  let waiting = false;
  const soon = () => {
    if (waiting) return;
    waiting = true;
    requestAnimationFrame(() => {
      waiting = false;
      follow();
    });
  };
  addEventListener('scroll', soon, { passive: true });
  addEventListener('resize', soon);
  follow();
}
