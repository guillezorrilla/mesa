// Title and main-content twin: Defuddle's title and debug contentSelector against the Rust port.
import { readFileSync } from 'node:fs';
const { Defuddle } = await import(process.env.CORE + '/../node_modules/defuddle/dist/node.js');
const { parseHTML } = await import(process.env.CORE + '/../node_modules/linkedom/esm/index.js');
const [corpus, rust] = process.argv.slice(2).map(f => readFileSync(f, 'utf8').trim().split('\n').map(JSON.parse));
const tally = { title: 0, selector: 0, fallback: 0, badTitle: 0, badSelector: 0 };
const reasons = {};
for (let i = 0; i < corpus.length; i++) {
  const p = corpus[i], r = rust[i];
  if (r.fallback) { tally.fallback++; reasons[r.fallback] = (reasons[r.fallback] || 0) + 1; continue; }
  const want = await Defuddle(parseHTML(p.html).document, p.url, { useAsync: false, debug: true });
  if (want.title === r.title) tally.title++; else { tally.badTitle++; if (tally.badTitle <= 3) console.error('title', p.name, JSON.stringify(want.title), JSON.stringify(r.title)); }
  if (want.debug.contentSelector === r.selector) tally.selector++; else { tally.badSelector++; if (tally.badSelector <= 3) console.error('sel', p.name, want.debug.contentSelector, '|', r.selector); }
}
console.log(JSON.stringify(tally), JSON.stringify(reasons));
