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

// An abandoned major can reserve every normal bump. Never infer abandonment from a failed run.
function reservation(remote, after, sha, bump) {
  if (!after) return;
  fresh(remote, after, false);
  const target = remote.tags.get(after);
  if (
    !target ||
    target === sha ||
    after.includes('-') !== (bump === 'beta') ||
    compare(after, remote.latest) <= 0
  )
    throw Error(
      `Expected the highest unpublished tag on the same channel before this fix: ${after}`,
    );
  git('merge-base', '--is-ancestor', target, sha);
  return target;
}

function plan(bump, after) {
  const sha = main();
  if (git('rev-parse', 'HEAD') !== sha || git('status', '--porcelain'))
    throw Error('Use a clean checkout at the remote main SHA: ' + sha);
  version('--check');
  verified(sha);
  const remote = catalog();
  const skipped = reservation(remote, after, sha, bump);
  const tag = nextTag(after ?? remote.stable, after ?? remote.latest, bump);
  fresh(remote, tag, true);
  const text = changelog(remote, tag, sha);
  return { tag, sha, text, skipped };
}

function preview(bump, dryRun, after) {
  const { tag, sha, text, skipped } = plan(bump, after);
  if (after) console.log(`Skipping unpublished ${after} at ${skipped}`);
  console.log(`${repo} main ${sha}\n${tag}\n${published(text, tag.slice(1))}`);
  if (dryRun) {
    if (main() !== sha) throw Error('Main changed during preview');
    return console.log('Dry run: no tag created');
  }
  const current = plan(bump, after);
  if (
    tag !== current.tag ||
    sha !== current.sha ||
    text !== current.text ||
    skipped !== current.skipped ||
    main() !== sha
  )
    throw Error('Release inputs changed during preview');
  createTag(tag, sha);
  console.log(`Created ${tag} at ${sha}`);
}

if (import.meta.main) {
  const [bump, ...options] = process.argv.slice(2);
  const after = ['patch', 'beta'].includes(bump)
    ? options[0]?.match(/^--after=(.+)$/)?.[1]
    : undefined;
  if (after) options.shift();
  const [mode, ...rest] = options;
  try {
    if (
      !['major', 'minor', 'patch', 'beta'].includes(bump) ||
      (mode !== undefined && mode !== '--dry-run') ||
      rest.length
    )
      throw Error(
        'usage: pnpm release patch|minor|major|beta [--dry-run] or patch|beta --after=TAG [--dry-run]',
      );
    preview(bump, mode === '--dry-run', after);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
