// Parser twin: linkedom's body.outerHTML against the Rust parse + serialize, over a corpus.
const noComments = (s) => { let was; do { was = s; s = s.replace(/<!--[\s\S]*?-->/g, ''); } while (s !== was); return s; };
import { readFileSync } from 'node:fs';
const { parseHTML } = await import(process.env.CORE + '/../node_modules/linkedom/esm/index.js');
const [corpus, rust] = process.argv.slice(2).map(f => readFileSync(f, 'utf8').trim().split('\n').map(JSON.parse));
let same = 0, refused = 0, diff = 0;
corpus.forEach((p, i) => {
  const r = rust[i];
  if (r.body === null) { refused++; return; }
  const want = noComments(parseHTML(p.html).document.body.outerHTML);
  if (want === r.body) same++;
  else { diff++; if (diff <= 3) { let k = 0; while (want[k] === r.body[k]) k++; console.error(p.name, JSON.stringify(want.slice(k - 80, k + 80)), '\n  rust', JSON.stringify(r.body.slice(k - 80, k + 80))); } }
});
console.log(JSON.stringify({ same, refused, diff }));
