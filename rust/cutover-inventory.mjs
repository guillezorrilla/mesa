// The cutover's sweep list (rust/CUTOVER.md): every place the Rust mesa hands a call to the original
// Node CLI, grouped by command. A static read of rust/app/src, Node builtins only, nothing run:
//   node rust/cutover-inventory.mjs   rewrites the block between the inventory markers in CUTOVER.md
// A site is a call into crate::original, or a give-up inside a function whose None the front door turns
// into a fallback (Option<ExitCode>, Option<Result<_, ExitCode>>, Option<Step>): return None, => None,
// a bare None, or ? on a missing value.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const here = new URL('.', import.meta.url).pathname;
const src = join(here, 'app/src');
const doc = join(here, 'CUTOVER.md');
const [START, END] = ['<!-- inventory:start -->', '<!-- inventory:end -->'];

const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? walk(join(dir, e.name)).map((f) => join(e.name, f)) : e.name.endsWith('.rs') ? [e.name] : [],
  );

// Strings, chars and comments blanked (line breaks kept), so braces and ? count only in code.
const CHAR = /^'(\\u\{[0-9a-fA-F]+\}|\\.|[^\\'\n])'/;
function blank(text) {
  let out = '';
  const comments = {};
  let line = 1;
  let i = 0;
  const skip = (to) => {
    for (; i < to; i++) {
      out += text[i] === '\n' ? '\n' : ' ';
      if (text[i] === '\n') line++;
    }
  };
  while (i < text.length) {
    const c = text[i];
    const rest = text.slice(i, i + 12);
    if (rest.startsWith('//')) {
      const end = text.indexOf('\n', i) < 0 ? text.length : text.indexOf('\n', i);
      (comments[line] ||= []).push(text.slice(i, end));
      skip(end);
    } else if (rest.startsWith('/*')) {
      skip(text.indexOf('*/', i) + 2);
    } else if (/^b?r#*"/.test(rest) && !/\w/.test(text[i - 1] ?? '')) {
      const open = rest.match(/^b?r(#*)"/);
      skip(text.indexOf('"' + open[1], i + open[0].length) + 1 + open[1].length);
    } else if (c === '"') {
      let j = i + 1;
      while (text[j] !== '"') j += text[j] === '\\' ? 2 : 1;
      skip(j + 1);
    } else if (c === "'" && CHAR.test(rest)) {
      skip(i + rest.match(CHAR)[0].length);
    } else {
      out += c;
      if (c === '\n') line++;
      i++;
    }
  }
  return { code: out, comments };
}

const close = (code, from) => {
  let depth = 1;
  let k = from;
  for (; depth && k < code.length; k++) depth += code[k] === '{' ? 1 : code[k] === '}' ? -1 : 0;
  return k;
};
const lineAt = (code, at) => code.slice(0, at).split('\n').length;

// Each function's name, return type and line span.
function functions(code) {
  const found = [];
  const re = /\bfn\s+(\w+)\s*(<[^{;]*?>)?\s*\(/g;
  for (let m; (m = re.exec(code)); ) {
    let i = m.index + m[0].length;
    for (let depth = 1; depth; i++) depth += code[i] === '(' ? 1 : code[i] === ')' ? -1 : 0;
    let j = i;
    while (j < code.length && code[j] !== '{' && code[j] !== ';') j++;
    if (code[j] === ';') continue;
    const ret = (code.slice(i, j).replace(/\s+/g, ' ').match(/->\s*(.*?)(\swhere\s.*)?$/) ?? [])[1] ?? '';
    found.push({ name: m[1], ret, start: lineAt(code, m.index), end: lineAt(code, close(code, j + 1)) });
  }
  return found;
}
const tests = (code) =>
  [...code.matchAll(/#\[cfg\(test\)\]\s*mod\s+\w+\s*\{/g)].map((m) => [
    lineAt(code, m.index),
    lineAt(code, close(code, m.index + m[0].length)),
  ]);
const fallsBack = (ret) => /^Option<(Step|.*ExitCode)/.test(ret.replace(/std::process::|crate::dispatch::/g, ''));

const files = walk(src).sort();
const parsed = Object.fromEntries(
  files.map((f) => {
    const text = readFileSync(join(src, f), 'utf8');
    return [f, { text, lines: text.split('\n'), ...blank(text) }];
  }),
);
const moduleFile = (name) => files.find((f) => f === name + '.rs' || f === 'units/' + name + '.rs');

// Which module each command enters by: the match arms of each unit's answer, by command name.
const table = JSON.parse(readFileSync(join(here, 'app/commands.json'), 'utf8'));
const names = table.commands.map((c) => c.name);
const entries = new Map();
const armOf = {};
const enter = (command, f) => entries.set(command, [...new Set([...(entries.get(command) ?? []), f])]);
function arms(unit) {
  const { code, lines } = parsed[unit];
  const answer = functions(code).find((f) => f.name === 'answer');
  const codeLines = code.split('\n');
  const routed = new Set();
  let heads = [];
  let mods = new Set();
  let inBody = false;
  let from = 0;
  const flush = () => {
    for (let l = from; l && l < at; l++) (armOf[unit] ||= {})[l] = heads.filter((h) => h !== '_');
    for (const h of heads) {
      routed.add(h);
      for (const m of mods.size ? mods : [null]) enter(h, (m && moduleFile(m)) || unit);
    }
    heads = [];
    mods = new Set();
  };
  let at = 0;
  for (let l = answer.start; l < answer.end; l++) {
    at = l;
    const raw = lines[l - 1];
    const head = /^ {8}(\| )?"/.test(raw) || /^ {8}_ =>/.test(raw);
    if (head && inBody) {
      flush();
      inBody = false;
    }
    if (head && !heads.length) from = l;
    if (head) for (const s of raw.split(/ if |=>/)[0].matchAll(/"([^"]+)"/g)) heads.push(s[1]);
    if (/^ {8}_ =>/.test(raw)) heads.push('_');
    if (heads.length && raw.includes('=>')) inBody = true;
    if (inBody) for (const m of codeLines[l - 1].matchAll(/crate::(\w+)::/g)) mods.add(m[1]);
  }
  at = answer.end;
  flush();
  return routed;
}
const unitWords = {};
for (const m of parsed['units/mod.rs'].text.matchAll(/((?:"[\w-]+"[\s|]*)+)if !sent_to_original\("(\w+)"\)/g)) {
  unitWords[m[2]] = [...m[1].matchAll(/"([\w-]+)"/g)].map((x) => x[1]);
}
const byUnit = { PROFILE_PATHS: 'units/profile_paths.rs', FORMAT: 'units/format.rs', RELEASE_NOTES: 'units/release_notes.rs' };
for (const [unit, f] of Object.entries(byUnit)) {
  entries.delete('_');
  const routed = arms(f);
  // The catch-all arm takes every command of the unit no other arm names.
  const rest = entries.get('_') ?? [f];
  for (const n of names.filter((n) => unitWords[unit].includes(n.split(' ')[0]))) if (!routed.has(n)) for (const r of rest) enter(n, r);
  entries.delete('_');
}
for (const n of names.filter((n) => n.split(' ')[0] === 'git')) enter(n, 'units/git_path.rs');
enter('help', 'help.rs');
for (const n of names.filter((n) => n.split(' ')[0] === 'hook')) enter(n, 'hook.rs');
const routedWords = new Set(Object.values(unitWords).flat());

// Modules each file reaches, so a helper's sites go to the commands that can reach it.
const uses = Object.fromEntries(
  files.map((f) => [f, new Set([...parsed[f].code.matchAll(/crate::(\w+)/g)].map((m) => moduleFile(m[1])).filter(Boolean))]),
);
const reach = new Map();
for (const [command, starts] of entries) {
  const seen = new Set(starts);
  const queue = [...starts];
  while (queue.length) for (const next of uses[queue.shift()] ?? []) if (!seen.has(next)) seen.add(next), queue.push(next);
  for (const f of seen) reach.set(f, [...(reach.get(f) ?? []), command]);
}
const label = (f, l, fn) => {
  const arm = armOf[f]?.[l];
  if (arm) return arm.length ? arm.join(', ') : 'every other command of ' + f;
  if (f.startsWith('units/') && ['run', 'dispatch', 'answer'].includes(fn)) return 'every command of ' + f;
  const direct = [...entries].filter(([, starts]) => starts.includes(f)).map(([c]) => c);
  const via = reach.get(f) ?? [];
  if (direct.length && direct.length <= 6) return direct.join(', ');
  if (direct.length) return direct.slice(0, 5).join(', ') + ' and ' + (direct.length - 5) + ' more';
  if (via.length && via.length <= 4) return via.join(', ');
  return via.length ? 'shared (' + via.length + ' commands)' : 'not reached from a command';
};

const cell = (s) => s.replace(/\\/g, '\\\\').replace(/\|/g, '\\|').replace(/\s+/g, ' ').trim();
const cut = (s, n = 160) => (s.length > n ? s.slice(0, n - 3) + '...' : s);
const said = (f, l) => {
  const { lines, comments } = parsed[f];
  const notes = [];
  for (let k = l - 1; k >= Math.max(1, l - 4) && /^\s*\/\//.test(lines[k - 1]); k--) notes.unshift(...comments[k]);
  notes.push(...(comments[l] ?? []));
  return notes.map((c) => c.replace(/^\/\/[!/]?\s*/, '')).join(' ');
};
const rows = [];
for (const f of files) {
  const { code, lines } = parsed[f];
  const codeLines = code.split('\n');
  const skipped = tests(code);
  const owner = [];
  for (const fn of functions(code)) for (let l = fn.start; l <= fn.end; l++) if (!owner[l] || owner[l].start < fn.start) owner[l] = fn;
  const asked = new Map();
  for (let l = 1; l <= codeLines.length; l++) {
    if (skipped.some(([a, b]) => l >= a && l <= b)) continue;
    const at = f + ':' + l;
    const line = codeLines[l - 1];
    const text = lines[l - 1].trim();
    if (/\boriginal::(run|run_with_stdin)\(/.test(line)) {
      const who = f === 'main.rs' ? '(any command clap or no unit takes)' : label(f, l, owner[l]?.name);
      rows.push({ command: who, at, why: cut(said(f, l) || 'runs the original: ' + text), kind: 'hand-off' });
      continue;
    }
    if (/\boriginal::(script|self_words|me|ROOT)\b/.test(line)) {
      const why = 'reads the original install (' + line.match(/original::(\w+)/)[1] + '): ' + text;
      rows.push({ command: label(f, l, owner[l]?.name), at, why: cut(why), kind: 'needs-original' });
      continue;
    }
    const fn = owner[l];
    if (!fn || !fallsBack(fn.ret) || l === fn.start) continue;
    if (/\breturn None\b|=>\s*None\b|^\s*None\s*[,;]?\s*$/.test(line)) {
      rows.push({ command: label(f, l, fn.name), at, why: cut(said(f, l) || fn.name + ': ' + text), kind: 'None' });
    } else if (/\?/.test(line.replace(/\?\s*Sized/g, ''))) {
      const key = fn.name + ':' + fn.start + ':' + label(f, l, fn.name);
      if (!asked.has(key)) asked.set(key, { fn, at: [] });
      asked.get(key).at.push(l);
      asked.get(key).command = label(f, l, fn.name);
    }
  }
  for (const { fn, at, command } of asked.values()) {
    rows.push({
      command,
      at: f + ':' + at.join(','),
      why: fn.name + ': ? on a missing value (' + at.length + (at.length === 1 ? ' site)' : ' sites)'),
      kind: '?',
    });
  }
}
for (const word of [...new Set(names.map((n) => n.split(' ')[0]))].filter((w) => !routedWords.has(w)).sort()) {
  rows.push({ command: word, at: 'units/mod.rs', why: 'no unit routes this command, so main.rs runs the original', kind: 'unrouted' });
}
const shared = (c) => /^(shared|\(|every)/.test(c);
rows.sort((a, b) => shared(a.command) - shared(b.command) || a.command.localeCompare(b.command) || a.at.localeCompare(b.at, 'en', { numeric: true }));

const counts = rows.reduce((n, r) => ({ ...n, [r.kind]: (n[r.kind] ?? 0) + 1 }), {});
const block = [
  START,
  '',
  'Generated by `node rust/cutover-inventory.mjs` (' +
    Object.entries(counts).map(([k, v]) => v + ' ' + k).join(', ') +
    '). Paths are under rust/app/src. `hand-off` runs the original; `needs-original` answers in Rust but reads where the original is installed (its mesa.js, node, the repo root), which the cutover must repoint at the Rust binary; `None` and `?` give up inside a function whose None becomes a fallback (one `?` row per function, its lines listed); `unrouted` is a first word no unit takes. Command is the arm that enters the file, else every command that reaches it, else `shared (N commands)`.',
  '',
  '| Command | File:line | Kind | Reason |',
  '| --- | --- | --- | --- |',
  ...rows.map((r) => '| ' + [r.command, r.at, r.kind, r.why].map(cell).join(' | ') + ' |'),
  '',
  END,
].join('\n');
const current = readFileSync(doc, 'utf8');
if (!current.includes(START) || !current.includes(END)) throw new Error('CUTOVER.md has no inventory markers');
writeFileSync(doc, current.slice(0, current.indexOf(START)) + block + current.slice(current.indexOf(END) + END.length));
console.log(JSON.stringify(counts));
