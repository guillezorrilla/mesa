// Page twin: core's webPage (record.mjs output) against the Rust port's readable_page (twin page).
// node twin-page.mjs corpus.jsonl expected.jsonl rust.jsonl
import { readFileSync } from 'node:fs';
const [corpus, want, rust] = process.argv.slice(2).map(f => readFileSync(f, 'utf8').trim().split('\n').map(JSON.parse));
const t = { same: 0, diff: 0, fallback: 0 };
const reasons = {};
for (let i = 0; i < corpus.length; i++) {
  const w = want[i], r = rust[i];
  if (r.fallback) { t.fallback++; reasons[r.fallback] = (reasons[r.fallback] || 0) + 1; continue; }
  if (!w.error && w.title === (r.title || corpus[i].url) && w.markdown === r.markdown) t.same++;
  else {
    t.diff++;
    if (t.diff <= 3) {
      const a = w.markdown || w.error || '', b = r.markdown;
      let k = 0; while (a[k] === b[k]) k++;
      console.error(corpus[i].name, JSON.stringify(w.title), JSON.stringify(r.title), JSON.stringify(a.slice(Math.max(0, k - 100), k + 100)), '\n  rust', JSON.stringify(b.slice(Math.max(0, k - 100), k + 100)));
    }
  }
}
console.log(JSON.stringify(t), JSON.stringify(reasons));
