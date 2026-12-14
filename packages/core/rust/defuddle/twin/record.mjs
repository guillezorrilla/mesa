// Records core's webPage (sources/web.ts) on each corpus page: {name, title, markdown} or {name, error}.
// Also Defuddle's own content, for debugging. node record.mjs < corpus.jsonl > expected.jsonl
import { createInterface } from 'node:readline';
const CORE = process.env.CORE;
const { webPage } = await import(CORE + '/sources/web.js');
const { Defuddle } = await import(CORE + '/../node_modules/defuddle/dist/node.js');
const { parseHTML } = await import(CORE + '/../node_modules/linkedom/esm/index.js');
const debug = process.env.CONTENT === '1';
for await (const line of createInterface({ input: process.stdin })) {
  if (!line.trim()) continue;
  const { name, url, html } = JSON.parse(line);
  const get = async () => ({ ok: true, status: 200, headers: new Map([['content-type', 'text/html; charset=utf-8']]), text: async () => html });
  const out = { name };
  try {
    const item = await webPage(get, { source: 'web', id: 'x', url });
    out.title = item.title;
    out.markdown = item.markdown;
  } catch (e) { out.error = String(e?.message ?? e); }
  if (debug) {
    const r = await Defuddle(parseHTML(html).document, url, { useAsync: false });
    out.content = r.content; out.dtitle = r.title; out.words = r.wordCount;
  }
  console.log(JSON.stringify(out));
}
