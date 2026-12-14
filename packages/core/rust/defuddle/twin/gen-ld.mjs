// Answered corpus pages with varied invented JSON-LD in the head. node gen-ld.mjs corpus.jsonl > out.jsonl
import { readFileSync } from 'node:fs';
const pages = readFileSync(process.argv[2], 'utf8').trim().split('\n').map(JSON.parse);
let s = 7; const rnd = () => ((s = (s * 1103515245 + 12345) >>> 0) / 4294967296); const pick = a => a[Math.floor(rnd() * a.length)];
const lds = [
  { '@context': 'https://schema.org', '@type': 'BlogPosting', headline: 'Quartz harbor notes' },
  { '@type': 'Article', headline: 'Ember docs', author: { '@type': 'Person', name: 'Ada Lovelace' }, datePublished: '2024-03-05T10:00:00Z' },
  { '@type': 'NewsArticle', author: [{ name: 'Bo Ray' }, { name: 'Ada Lovelace' }, { name: 'Bo Ray' }], publisher: { '@type': 'Organization', name: 'Harbor Weekly', logo: { url: 'https://cdn.example.com/logo.png' } } },
  { '@graph': [{ '@type': 'WebSite', name: 'Copper Notes', url: 'https://blog.example.com/' }, { '@type': 'WebPage', description: 'A page about cedar.' }] },
  { '@type': 'Article', image: { url: 'https://cdn.example.com/cover.jpg' }, description: 'Lantern river.', isPartOf: { name: 'Quartz Journal' } },
  [{ '@type': 'Thing', name: 'Pebble' }, { '@type': 'Article', headline: 'Signal path', keywords: ['a', 'b'] }],
  { '@type': 'Article', author: 'Plain Author', copyrightHolder: { name: 'Ember Co' } },
  { '@type': 'Article', text: 'short body' },
  { '@type': 'Article', articleBody: Array(900).fill('word').join(' ') },
  { '@type': 'Article', headline: 'Bad & entity' },
  { '@type': 'Article', headline: 'Num', keywords: [1, 2] },
];
for (const p of pages) for (let k = 0; k < 2; k++) {
  const ld = pick(lds);
  const tag = '<script type="application/ld+json">' + JSON.stringify(ld, null, pick([0, 2])) + '</script>';
  console.log(JSON.stringify({ ...p, name: p.name + '-ld' + k, html: p.html.replace('</head>', tag + '</head>') }));
}