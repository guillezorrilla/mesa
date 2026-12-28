import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { git, published, releaseSection, withSection } from './notes.mjs';
import { catalog, commit, createTag, main, repo, verified } from './remote.mjs';
import { compare, nextTag, parseTag } from './versions.mjs';

function fresh({ tags, releases }, tag, creating) {
  for (const existing of new Set([...tags.keys(), ...releases.keys()])) {
    if (compare(existing, tag) > 0 || (creating && existing === tag))
      throw Error(`${tag} is stale or already reserved by ${existing}`);
  }
}

// The last committed section is the migration boundary. Old tags include abandoned releases.
export function changelog({ tags, published: history }, candidate, sha) {
  if (git('rev-parse', '--is-shallow-repository') !== 'false') throw Error('Full history required');
  let text = git('show', 'HEAD:CHANGELOG.md');
  const base = 'v' + text.match(/^## (\S+) - /m)?.[1];
  const start = history.indexOf(base);
  if (start < 0 || base.includes('-')) throw Error(`Missing published baseline: ${base}`);
  let previous = tags.get(base);
  let stable = previous;
  const versions = history.slice(start + 1);
  if (candidate && !versions.includes(candidate)) versions.push(candidate);
  for (const tag of versions) {
    const target = tag === candidate ? sha : tags.get(tag);
    git('merge-base', '--is-ancestor', previous, target);
    const beta = tag.includes('-');
    if (previous === target && (beta || previous === stable))
      throw Error(`Already released ${target}`);
    const notes = releaseSection(tag, beta ? previous : stable, target);
    text = withSection(text, tag.slice(1), notes);
    previous = target;
    if (!beta) stable = target;
  }
  return text;
}

function version(...args) {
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
  if (dryRun) return console.log('Dry run: no tag created');
  const current = plan(bump);
  if (tag !== current.tag || sha !== current.sha || text !== current.text || main() !== sha)
    throw Error('Release inputs changed during preview');
  createTag(tag, sha);
  console.log(`Created ${tag} at ${sha}`);
}

// The protected job repeats the remote checks after approval and before making the draft public.
export function tagged(prepare) {
  const { TAG: tag, GITHUB_SHA, GITHUB_REF, GITHUB_REPOSITORY } = process.env;
  parseTag(tag);
  const sha = commit(GITHUB_SHA);
  if (
    GITHUB_REPOSITORY !== repo ||
    GITHUB_REF !== `refs/tags/${tag}` ||
    git('rev-parse', 'HEAD') !== sha
  )
    throw Error('Wrong release repository, ref or checkout');
  const remote = catalog();
  fresh(remote, tag, false);
  if (remote.tags.get(tag) !== sha) throw Error('Missing or moved release tag');
  git('merge-base', '--is-ancestor', sha, 'refs/remotes/origin/main');
  const text = changelog(remote, tag, sha);
  if (prepare) {
    verified(sha);
    version('--check');
    version(tag.slice(1));
    version('--check');
    writeFileSync('CHANGELOG.md', text);
  } else if (readFileSync('CHANGELOG.md', 'utf8') !== text) {
    throw Error('Release history changed since verification');
  }
  return remote.releases.get(tag) ?? 'new';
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
