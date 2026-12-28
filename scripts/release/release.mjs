import { execFileSync } from 'node:child_process';
import { verifyHotfix } from './hotfix.mjs';
import { changelog, git, onMain, published } from './notes.mjs';
import { api, catalog, commit, createTag, main, repo, verified } from './remote.mjs';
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

export function publishedPort(tag) {
  const { body } = api(`releases/tags/${tag}`);
  return body?.trimEnd().match(/<!-- mesa-forward-port (.+) -->$/)?.[1];
}

// Bind the release to the original PR and first commit. A branch name can be reused.
export function checkPort(tag, identity, mainSha) {
  const [, number, original] = /^(\d+) ([0-9a-f]{40})$/.exec(identity) ?? [];
  if (!number) throw Error(`Missing forward port identity for ${tag}`);
  const port = api(`pulls/${number}`);
  if (
    port.head.repo?.full_name !== repo ||
    port.head.ref !== `forward-port/${tag}` ||
    port.base.ref !== 'main' ||
    (!port.merged_at && port.state !== 'open') ||
    api(`pulls/${number}/commits?per_page=1`)[0]?.sha !== original
  )
    throw Error(`Invalid forward port #${number} for ${tag}`);
  if (mainSha && (!port.merged_at || !onMain(commit(port.merge_commit_sha), mainSha)))
    throw Error(`Merge forward port #${number} for ${tag} before releasing ${mainSha}`);
  return port;
}

export function sourceFor(remote, sha, tag, isolated, local) {
  if (!isolated) {
    verified(sha);
    // Since the last main publication, each isolated fix needs its reviewed port.
    for (const previous of remote.published.toReversed()) {
      if (onMain(remote.tags.get(previous), sha)) break;
      checkPort(previous, publishedPort(previous), sha);
    }
    return 'main';
  }
  const { stable, tags } = remote;
  if (remote.latest !== stable)
    throw Error('A newer beta is active. Release a stable from main before isolating a hotfix.');
  if (tag !== nextTag(stable, stable, 'hotfix') || onMain(sha))
    throw Error(`Expected an isolated patch of ${stable}`);
  const pr = verifyHotfix({ api, git, stable, base: tags.get(stable), sha, owner: local });
  return `maintenance/${stable} #${pr}`;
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
  const isolated = bump === 'hotfix';
  const sha = isolated ? commit(git('rev-parse', 'HEAD')) : main();
  if (git('rev-parse', 'HEAD') !== sha || git('status', '--porcelain'))
    throw Error('Use a clean checkout at the remote branch tip: ' + sha);
  version('--check');
  const remote = catalog();
  const skipped = reservation(remote, after, sha, bump);
  const tag = nextTag(after ?? remote.stable, after ?? remote.latest, bump);
  fresh(remote, tag, true);
  if (isolated && git('rev-parse', 'refs/remotes/origin/main') !== main())
    throw Error('Fetch main before previewing a hotfix');
  const source = sourceFor(remote, sha, tag, isolated, true);
  const text = changelog(remote, tag, sha, isolated ? undefined : sha);
  return { tag, sha, text, source, skipped };
}

function preview(bump, dryRun, after) {
  const { tag, sha, text, source, skipped } = plan(bump, after);
  if (after) console.log(`Skipping unpublished ${after} at ${skipped}`);
  console.log(`${repo} ${source} ${sha}\n${tag}\n${published(text, tag.slice(1))}`);
  if (dryRun) {
    if (bump !== 'hotfix' && main() !== sha) throw Error('Main changed during preview');
    return console.log('Dry run: no tag created');
  }
  const current = plan(bump, after);
  if (
    tag !== current.tag ||
    sha !== current.sha ||
    text !== current.text ||
    source !== current.source ||
    skipped !== current.skipped ||
    (bump !== 'hotfix' && main() !== sha)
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
      !['major', 'minor', 'patch', 'beta', 'hotfix'].includes(bump) ||
      (mode !== undefined && mode !== '--dry-run') ||
      rest.length
    )
      throw Error(
        'usage: pnpm release patch|minor|major|beta|hotfix [--dry-run] or patch|beta --after=TAG [--dry-run]',
      );
    preview(bump, mode === '--dry-run', after);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
