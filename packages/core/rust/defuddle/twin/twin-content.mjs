// Content twin: Defuddle's content, wordCount and title through its node entry (STD=1 runs
const noComments = (s) => { let was; do { was = s; s = s.replace(/<!--[\s\S]*?-->/g, ''); } while (s !== was); return s; };
// standardize, as web.ts does; without it, standardize: false) against the Rust port's parse().
import { readFileSync } from 'node:fs';
const { Defuddle } = await import(process.env.CORE + '/../node_modules/defuddle/dist/node.js');
const { parseHTML } = await import(process.env.CORE + '/../node_modules/linkedom/esm/index.js');
const [corpus, rust] = process.argv.slice(2).map(f => readFileSync(f, 'utf8').trim().split('\n').map(JSON.parse));
const t = { same: 0, diff: 0, fallback: 0 };
const reasons = {};
const origError = console.error; console.error = () => {};
for (let i = 0; i < corpus.length; i++) {
  const p = corpus[i], r = rust[i];
  if (r.fallback) { t.fallback++; reasons[r.fallback] = (reasons[r.fallback] || 0) + 1; continue; }
  const opts = process.env.STD ? { useAsync: false } : { useAsync: false, standardize: false };
  const want = await Defuddle(parseHTML(p.html).document, p.url, opts);
  // linkedom keeps comments, the port's parse drops them; standardize removes them (STD=1).
  if (!process.env.STD) want.content = noComments(want.content);
  if (want.content === r.content && want.wordCount === r.words && want.title === r.title) t.same++;
  else {
    t.diff++;
    if (t.diff <= 3) {
      let k = 0; while (want.content[k] === r.content[k]) k++;
      origError(p.name, want.wordCount, r.words, JSON.stringify(want.content.slice(Math.max(0, k - 120), k + 120)), '\n  rust', JSON.stringify(r.content.slice(Math.max(0, k - 120), k + 120)));
    }
  }
}
console.log(JSON.stringify(t), JSON.stringify(reasons));
