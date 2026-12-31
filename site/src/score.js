// Paints what the app's engraver lays out. Lengths in the drawing are staff spaces.
const NARROWEST = 40;

const escape = (text) => text.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const CENTRED = new Set(['Fret', 'SectionLetter', 'Label']);

function paintItem(item) {
  const at = item.address && item.address !== '-' ? ` data-at="${item.address}"` : '';
  switch (item.kind) {
    case 'line':
      return `<path class="line ${item.role}"${at} d="M${item.x1} ${item.y1}L${item.x2} ${item.y2}" stroke-width="${item.w}"/>`;
    case 'rect':
      return `<rect class="gap" x="${item.x}" y="${item.y}" width="${item.w}" height="${item.h}"/>`;
    case 'polygon':
      return `<polygon class="ink"${at} points="${item.points.join(' ')}"/>`;
    case 'glyph':
      return `<text class="glyph${item.ghost ? ' faint' : ''}"${at} x="${item.x}" y="${item.y}" font-size="${item.em}">${String.fromCodePoint(item.code)}</text>`;
    case 'text':
      return `<text class="ink ${item.role}"${at} x="${item.x}" y="${item.y}" font-size="${item.size}"${CENTRED.has(item.role) ? ' text-anchor="middle"' : ''}>${escape(item.value)}</text>`;
    case 'stroke':
      return `<path class="stroke"${at} d="${item.path}" stroke-width="${item.w}"${item.dash ? ` stroke-dasharray="${item.dash.join(' ')}"` : ''}/>`;
    case 'section':
      return `<rect class="section" x="${item.x}" y="${item.y}" width="${item.w}" height="${item.h}" rx=".35"/>`;
    case 'ghost':
      return [item.staff, item.tab].filter(Boolean).map(([x, y, w, h]) => `<rect class="missing" x="${x}" y="${y}" width="${w}" height="${h}" rx=".5"/>`).join('')
        + `<text class="glyph missing-rest" x="${item.x}" y="${item.y}" font-size="${item.em}">${String.fromCodePoint(item.code)}</text>`;
    case 'pill':
      return `<g class="pill ${item.tone}"><rect x="${item.x}" y="${item.y}" width="${item.w}" height="2.25" rx="1.125"/><text x="${item.x + 0.9}" y="${item.y + 1.55}" font-size="1.25">${escape(item.value)}  ⇧Space: pad</text></g>`;
    default:
      return '';
  }
}

function paintCursorColumn({ cursor }) {
  const [x, y, w, h] = cursor.column;
  return `<rect class="cursor-column" x="${x}" y="${y}" width="${w}" height="${h}" rx=".6"/>`;
}

function paintCursorFret({ cursor, systems }) {
  const system = systems[cursor.system];
  const [fx, fy, fw, fh] = cursor.fret;
  const fret = system.items.find((item) => item.role === 'Fret' && item.address === `0/${cursor.bar}/0/${cursor.beat}/${cursor.string}`);
  return `<rect class="cursor-fret${fret ? ' full' : ''}" x="${fx}" y="${fy}" width="${fw}" height="${fh}" rx=".56"/>`
    + (fret ? `<text class="cursor-text Fret" x="${fret.x}" y="${fret.y}" font-size="${fret.size}" text-anchor="middle">${escape(fret.value)}</text>` : '');
}

/** The left and right end of every bar of a system. */
function barSpans(system) {
  const lines = [...new Set(system.items.filter((item) => item.role === 'Barline').map((item) => item.x1))].sort((a, b) => a - b);
  const ends = [];
  for (const x of lines) if (!ends.length || x - ends.at(-1) > 2) ends.push(x);
  return Array.from({ length: system.to - system.from }, (_, i) => ({ bar: system.from + i, left: ends[i], right: ends[i + 1] ?? system.width }));
}

export class Score {
  constructor(host, { pointsPerSpace = 8, label }) {
    this.host = host;
    this.pointsPerSpace = pointsPerSpace;
    host.innerHTML = `<svg class="score" role="img" aria-label="${escape(label)}"></svg>`;
    this.svg = host.firstElementChild;
    this.lit = [];
  }

  /** How many staff spaces fit the host. */
  get width() {
    return Math.max(NARROWEST, this.host.clientWidth / this.pointsPerSpace);
  }

  show(page, { cursor = false } = {}) {
    this.page = page;
    // A single row fills the host; more rows keep the size they were laid out for.
    const widest = Math.max(...page.systems.map((system) => system.width + 2));
    const width = page.systems.length === 1 ? widest : Math.max(this.width, widest);
    this.svg.setAttribute('viewBox', `0 0 ${width.toFixed(2)} ${page.height}`);
    this.svg.innerHTML = page.systems.map((system, i) => {
      const here = cursor && page.cursor?.system === i;
      return `<g transform="translate(0 ${system.y})">${here ? paintCursorColumn(page) : ''}${system.items.map(paintItem).join('')}${here ? paintCursorFret(page) : ''}</g>`;
    }).join('') + '<path class="playhead"/>';
    this.head = this.svg.lastElementChild;
    this.head.style.display = 'none';
    this.lit = [];
  }

  /** Shows where the song is; null takes the playhead away. */
  follow(seconds) {
    const { times, systems, length } = this.page;
    let index = seconds === null ? -1 : times.findLastIndex((time) => time.at <= seconds + 0.005);
    if (seconds !== null && seconds > length + 0.05) index = -1;
    this.light(index);
    if (index < 0) {
      this.head.style.display = 'none';
      return;
    }
    const now = times[index];
    const next = times[index + 1];
    const system = systems[now.system];
    const onSameRow = next && next.system === now.system && next.x > now.x;
    const end = onSameRow ? next.x : Math.max(now.x, system.width);
    const share = Math.min(1, (seconds - now.at) / ((next?.at ?? length) - now.at || 1));
    const x = now.x + (end - now.x) * share;
    this.head.style.display = '';
    this.head.setAttribute('d', `M${x} ${system.y + system.staffTop - 2.5}V${system.y + system.tabBottom + 1}`);
  }

  light(index) {
    if (index === this.litIndex && this.lit.length) return;
    this.lit.forEach((node) => node.classList.remove('sounding'));
    this.litIndex = index;
    const time = this.page.times[index];
    this.lit = time ? [...this.svg.querySelectorAll(`[data-at^="0/${time.bar}/0/${time.beat}/"]:not(.Barline, .BarNumber)`)] : [];
    this.lit.forEach((node) => node.classList.add('sounding'));
  }

  bars() {
    return this.page.systems.flatMap((system, i) => barSpans(system).map((span) => ({ ...span, system: i, y: system.y, top: system.staffTop, bottom: system.tabBottom })));
  }

  flash(bars) {
    for (const span of this.bars().filter(({ bar }) => bars.includes(bar))) {
      const node = document.createElementNS('http://www.w3.org/2000/svg', 'rect');
      node.setAttribute('class', 'flash');
      Object.entries({ x: span.left, y: span.y + span.top - 3, width: span.right - span.left, height: span.bottom - span.top + 4.5, rx: 0.6 })
        .forEach(([name, value]) => node.setAttribute(name, value));
      this.svg.append(node);
      node.addEventListener('animationend', () => node.remove());
    }
  }

  /** The system and the place on it under the pointer, in staff spaces. */
  place(event) {
    const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(this.svg.getScreenCTM().inverse());
    const system = this.page.systems.findIndex(({ y, height }) => point.y >= y && point.y < y + height);
    return system < 0 ? null : { system, x: point.x, y: point.y - this.page.systems[system].y };
  }
}

/** Calls `resized` when the width of `element` changes. */
export function onWidth(element, resized) {
  let width = element.clientWidth;
  new ResizeObserver(() => {
    if (element.clientWidth === width) return;
    width = element.clientWidth;
    resized();
  }).observe(element);
}
