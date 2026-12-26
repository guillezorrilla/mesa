// Writes the app's own third-party attributions (#478) to one JSON file: [{ name, version,
// license, source, text }] for the production npm packages bundled into the app's frontend and
// the Rust crates of the macOS app shell (apps/desktop/src-tauri). build.sh hands the file to
// rust/mesa-core's build.rs as MESA_APP_ATTRIBUTIONS, which embeds it in the mesa binary beside the
// crates mesa links and the skills it ships, so `mesa about` lists everything a release ships.
//
//   node scripts/release/licenses.mjs <out.json>
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const out = process.argv[2];
if (!out) {
  console.error('usage: node scripts/release/licenses.mjs <out.json>');
  process.exit(2);
}
const root = join(import.meta.dirname, '..', '..');
const run = (file, args, cwd) =>
  JSON.parse(execFileSync(file, args, { cwd, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 }));

/** The license and notice files in a package's folder, joined; empty when it ships none. */
function licenseText(dir) {
  return readdirSync(dir)
    .filter((name) => /^(licen[cs]e|copying|notice)/i.test(name))
    .sort()
    .map((name) => join(dir, name))
    .filter((file) => statSync(file).isFile())
    .map((file) => readFileSync(file, 'utf8').trim())
    .join('\n\n');
}

/** The app's frontend. */
function npm() {
  const args = ['licenses', 'list', '--prod', '--json', '--filter', '@mesa/desktop'];
  const listed = run('pnpm', args, root);
  return Object.values(listed)
    .flat()
    .filter((p) => !p.name.startsWith('@mesa/'))
    .flatMap((p) =>
      p.versions.map((version, i) => ({
        name: p.name,
        version,
        license: p.license,
        source: 'npm',
        text: licenseText(p.paths[i]) || p.license,
      })),
    );
}

/** The crates the macOS app links: its normal dependencies, transitively, for both Mac targets. */
function crates() {
  const filters = ['aarch64-apple-darwin', 'x86_64-apple-darwin'].flatMap((t) => [
    '--filter-platform',
    t,
  ]);
  const meta = run(
    'cargo',
    ['metadata', '--format-version', '1', ...filters],
    join(root, 'apps/desktop/src-tauri'),
  );
  const packages = new Map(meta.packages.map((p) => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const reached = new Set();
  const next = [meta.resolve.root];
  while (next.length) {
    const id = next.pop();
    if (reached.has(id)) continue;
    reached.add(id);
    for (const dep of nodes.get(id).deps) {
      if (dep.dep_kinds.some((k) => k.kind === null)) next.push(dep.pkg);
    }
  }
  reached.delete(meta.resolve.root);
  return [...reached].map((id) => {
    const p = packages.get(id);
    const license = p.license ?? (p.license_file ? 'LicenseRef-file' : '');
    return {
      name: p.name,
      version: p.version,
      license,
      source: 'crate',
      text: licenseText(dirname(p.manifest_path)) || license,
    };
  });
}


const attributions = [...npm(), ...crates()];
const unlicensed = attributions.filter((a) => !a.license);
if (unlicensed.length) {
  throw new Error(`no license for ${unlicensed.map((a) => `${a.source} ${a.name}`).join(', ')}`);
}
attributions.sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
writeFileSync(out, JSON.stringify(attributions));
const count = (source) => attributions.filter((a) => a.source === source).length;
console.log(
  `licenses: ${count('npm')} npm, ${count('crate')} crate into ${out}`,
);
