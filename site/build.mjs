// Puts the page into one file, site/dist/index.html, which needs no server. Run build-engine.sh first.
import { gzipSync } from 'node:zlib';
import { readFileSync, writeFileSync } from 'node:fs';

const REPO = 'https://github.com/ilja/tabslinger';
const DOWNLOAD = `${REPO}/releases/latest/download/TabSlinger-mac-arm64.dmg`;
const FACES = [
  ['Edwin', 400, 'normal', 'edwin-Roman'], ['Edwin', 700, 'normal', 'edwin-Bold'], ['Edwin', 400, 'italic', 'edwin-Italic'], ['Edwin', 700, 'italic', 'edwin-BdIta'],
  ['Inter', 400, 'normal', 'inter-Regular'], ['Inter', 600, 'normal', 'inter-SemiBold'], ['Plex Mono', 400, 'normal', 'plexmono'], ['Bravura', 400, 'normal', 'bravura'],
];

const here = (path) => new URL(path, import.meta.url).pathname;
const dataUrl = (path, type) => `data:${type};base64,${readFileSync(here(path)).toString('base64')}`;

async function bundle(entry) {
  const result = await Bun.build({ entrypoints: [here(entry)], minify: true, target: 'browser' });
  if (!result.success) throw new AggregateError(result.logs);
  return (await result.outputs[0].text()).replaceAll('</script', '<\\/script');
}

const parts = {
  logo: dataUrl('src/logo.svg', 'image/svg+xml'),
  app: dataUrl('src/app.webp', 'image/webp'),
  fonts: FACES.map(([family, weight, style, file]) => `@font-face{font-family:"${family}";font-weight:${weight};font-style:${style};font-display:block;src:url(${dataUrl(`src/fonts/${file}.woff2`, 'font/woff2')}) format("woff2")}`).join(''),
  css: readFileSync(here('src/style.css'), 'utf8'),
  download: DOWNLOAD,
  repo: REPO,
  worklet: await bundle('src/worklet.js'),
  engine: gzipSync(readFileSync(here('dist/engine.wasm')), { level: 9 }).toString('base64'),
  script: await bundle('src/main.js'),
};
const html = readFileSync(here('src/index.html'), 'utf8').replace(/\{\{(\w+)\}\}/g, (_, name) => parts[name]);
writeFileSync(here('dist/index.html'), html);
console.log(`site/dist/index.html: ${(html.length / 1e6).toFixed(2)} MB`);
