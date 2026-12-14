// Splits rust/app-cases across parallel CI jobs and merges them back (rust-app-record.yml and
// rust-app-replay.yml). rust-anything records and replays one case at a time; each job takes the
// cases whose index modulo the job count is its own. Node builtins only: it reads and copies files
// and runs nothing.
//   node rust/app-shard.mjs inputs <job> <jobs> <in.jsonl> <out.jsonl>
//   node rust/app-shard.mjs new <in.jsonl> <cases dir> <out.jsonl>   the inputs no case in the dir has
//   node rust/app-shard.mjs keep <job> <jobs> <cases dir>
//   node rust/app-shard.mjs merge <out dir> <cases dir>...
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

// rust-anything's CASE_FILES: the files and folders one case is made of.
const EXTS = ['toml', 'stdin', 'stdout', 'stderr', 'removed', 'effects', 'body', 'in', 'out'];
const CONFIG = 'rust-anything.json';
const META = 'rust-anything.cases.json';

const read = (path) => JSON.parse(readFileSync(path, 'utf8'));
const write = (path, value) => writeFileSync(path, `${JSON.stringify(value, null, 2)}\n`);
const caseFiles = (dir, name) => EXTS.map((ext) => `${name}.${ext}`).filter((f) => existsSync(join(dir, f)));
const casesIn = (dir) =>
  readdirSync(dir)
    .filter((f) => f.endsWith('.toml'))
    .map((f) => f.slice(0, -5))
    .sort();
const pick = (object, names) =>
  object && Object.fromEntries(Object.entries(object).filter(([name]) => names.has(name)));

const [command, ...rest] = process.argv.slice(2);
if (command === 'inputs') {
  const [job, jobs, from, to] = rest;
  const lines = readFileSync(from, 'utf8').split('\n').filter((line) => line.trim());
  writeFileSync(to, lines.filter((_, i) => i % Number(jobs) === Number(job)).map((l) => `${l}\n`).join(''));
} else if (command === 'new') {
  const [from, dir, to] = rest;
  const have = new Set(Object.keys(read(join(dir, META)).cases));
  const lines = readFileSync(from, 'utf8').split('\n').filter((line) => line.trim());
  writeFileSync(to, lines.filter((l) => !have.has(JSON.parse(l).name)).map((l) => `${l}\n`).join(''));
} else if (command === 'keep') {
  const [job, jobs, dir] = rest;
  const all = casesIn(dir);
  const kept = new Set(all.filter((_, i) => i % Number(jobs) === Number(job)));
  for (const name of all) if (!kept.has(name)) for (const f of caseFiles(dir, name)) rmSync(join(dir, f), { recursive: true });
  const config = read(join(dir, CONFIG));
  config.recorded = config.recorded.filter((name) => kept.has(name));
  for (const key of ['unordered', 'across_lines']) if (config[key]) config[key] = pick(config[key], kept);
  write(join(dir, CONFIG), config);
  const meta = read(join(dir, META));
  meta.cases = pick(meta.cases, kept);
  write(join(dir, META), meta);
} else if (command === 'merge') {
  const [out, ...dirs] = rest;
  mkdirSync(out, { recursive: true });
  const config = read(join(dirs[0], CONFIG));
  const meta = read(join(dirs[0], META));
  Object.assign(config, { recorded: [] });
  meta.cases = {};
  const owned = new Set();
  for (const dir of dirs) {
    const shardConfig = read(join(dir, CONFIG));
    const shardMeta = read(join(dir, META));
    // A case every job records (a documented example) is taken from the first job, files and all.
    for (const name of casesIn(dir)) {
      if (owned.has(name)) continue;
      owned.add(name);
      for (const f of caseFiles(dir, name)) cpSync(join(dir, f), join(out, f), { recursive: true });
      if (shardMeta.cases[name]) meta.cases[name] = shardMeta.cases[name];
      if (shardConfig.recorded.includes(name)) config.recorded.push(name);
      for (const key of ['unordered', 'across_lines']) {
        if (shardConfig[key]?.[name]) config[key] = { ...config[key], [name]: shardConfig[key][name] };
      }
    }
  }
  for (const key of ['unordered', 'across_lines']) {
    if (config[key]) config[key] = Object.fromEntries(Object.entries(config[key]).filter(([n]) => owned.has(n)).sort());
  }
  meta.cases = Object.fromEntries(Object.entries(meta.cases).sort());
  config.recorded.sort();
  write(join(out, CONFIG), config);
  write(join(out, META), meta);
} else {
  console.error('usage: app-shard.mjs inputs|keep|merge ...');
  process.exit(2);
}
