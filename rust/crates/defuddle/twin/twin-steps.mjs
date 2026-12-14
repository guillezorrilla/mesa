// Step twin: Defuddle's removeHiddenElements, removeBySelector and scoreAndRemove on the clone,
const noComments = (s) => { let was; do { was = s; s = s.replace(/<!--[\s\S]*?-->/g, ''); } while (s !== was); return s; };
// called from its dist modules, against the Rust port's same steps.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const dist = process.env.CORE + '/../node_modules/defuddle/dist/';
const { Defuddle } = require(dist + 'defuddle.js');
const { removeHiddenElements } = require(dist + 'removals/hidden.js');
const { removeBySelector } = require(dist + 'removals/selectors.js');
const { ContentScorer } = require(dist + 'removals/scoring.js');
const { findSmallImages, removeSmallImages } = require(dist + 'removals/small-images.js');
const { removeMetadataBlock } = require(dist + 'removals/metadata-block.js');
const { removeEyebrowLabel, removeByContentPattern } = require(dist + 'removals/content-patterns.js');
const { MetadataExtractor } = require(dist + 'metadata.js');
const { parseHTML } = await import(process.env.CORE + '/../node_modules/linkedom/esm/index.js');
const [corpus, rust] = process.argv.slice(2).map(f => readFileSync(f, 'utf8').trim().split('\n').map(JSON.parse));
const t = { same: 0, diff: 0, fallback: 0 };
corpus.forEach((p, i) => {
  const r = rust[i];
  if (r.fallback) { t.fallback++; return; }
  const doc = parseHTML(p.html).document;
  const df = new Defuddle(doc, { url: p.url });
  const clone = doc.cloneNode(true);
  clone.body?.normalize();
  const metadata = MetadataExtractor.extract(doc, df.getSchemaOrgData(), df._collectMetaTags(), p.url);
  const small = findSmallImages(doc, false);
  const main = df.findMainContent(clone);
  if (metadata.published || metadata.author) removeMetadataBlock(main);
  main.querySelectorAll('wbr').forEach(el => el.remove());
  removeSmallImages(clone, small, false);
  removeHiddenElements(clone, false, []);
  removeEyebrowLabel(main, false, []);
  removeBySelector(clone, false, true, true, main, [], false);
  ContentScorer.scoreAndRemove(clone, false, [], main);
  if (!process.env.NO_PATTERNS) removeByContentPattern(main, false, p.url, metadata.title || '', metadata.description || '', []);
  const want = noComments(clone.body.outerHTML);
  if (want === r.body) t.same++;
  else { t.diff++; if (t.diff <= 3) { let k = 0; while (want[k] === r.body[k]) k++; console.error(p.name, JSON.stringify(want.slice(k - 100, k + 100)), '\n  rust', JSON.stringify(r.body.slice(k - 100, k + 100))); } }
});
console.log(JSON.stringify(t));
