// Corpus pages with an invented <base href> in the head. node gen-base.mjs corpus.jsonl > out.jsonl
import { readFileSync } from 'node:fs';
const pages = readFileSync(process.argv[2], 'utf8').trim().split('\n').map(JSON.parse);
const bases = ['https://static.example.net/sub/', '/root/', '../', 'other/dir/page.html', '//cdn.example.com/x/', ''];
pages.forEach((p, i) => console.log(JSON.stringify({ ...p, name: p.name + '-base', html: p.html.replace('</head>', '<base href="' + bases[i % bases.length] + '"></head>') })));
