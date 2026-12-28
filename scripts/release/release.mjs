import { execFileSync } from 'node:child_process';
import { changelog, git, published } from './notes.mjs';
import { catalog, createTag, main, repo, verified } from './remote.mjs';
import { compare, nextTag } from './versions.mjs';

export function fresh({ tags, releases }, tag, creating) {
  for (const existing of new Set([...tags.keys(), ...releases.keys()])) {
    if (compare(existing, tag) > 0 || (creating && existing === tag))
      throw Error(`${tag} is stale or already reserved by ${existing}`);
  }
}

export function version(...args) {
  execFileSync('sh', ['scripts/release/version.sh', ...args], { stdio: 'inherit' });
}

function plan(bump) {
  const sha = main();
  if (git('rev-parse', 'HEAD') !== sha || git('status', '--porcelain'))
    throw Error('Use a clean checkout at the remote main SHA: ' + sha);
  version('--check');
  verified(sha);
  const remote = catalog();
  const tag = nextTag(remote.stable, remote.latest, bump);
  fresh(remote, tag, true);
  const text = changelog(remote, tag, sha);
  return { tag, sha, text };
}

function preview(bump, dryRun) {
  const { tag, sha, text } = plan(bump);
  console.log(`${repo} main ${sha}\n${tag}\n${published(text, tag.slice(1))}`);
  if (dryRun) {
    if (main() !== sha) throw Error('Main changed during preview');
    return console.log('Dry run: no tag created');
  }
  const current = plan(bump);
  if (tag !== current.tag || sha !== current.sha || text !== current.text || main() !== sha)
    throw Error('Release inputs changed during preview');
  createTag(tag, sha);
  console.log(`Created ${tag} at ${sha}`);
}

if (import.meta.main) {
  const [bump, mode, ...rest] = process.argv.slice(2);
  try {
    if (
      !['major', 'minor', 'patch', 'beta'].includes(bump) ||
      (mode !== undefined && mode !== '--dry-run') ||
      rest.length
    )
      throw Error('usage: pnpm release patch|minor|major|beta [--dry-run]');
    preview(bump, mode === '--dry-run');
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
