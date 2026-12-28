import { execFileSync } from 'node:child_process';
import { verifyHotfix } from './hotfix.mjs';
import { changelog, git, onMain, published } from './notes.mjs';
import { api, catalog, commit, createTag, main, owner, repo, verified } from './remote.mjs';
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

function carriedBack(tag, sha) {
  const head = `${owner}:forward-port/${tag}`;
  const pulls = api(`pulls?state=closed&base=main&head=${encodeURIComponent(head)}`);
  const port = pulls.find(
    (p) =>
      p.merged_at &&
      p.head.repo?.full_name === repo &&
      p.head.ref === `forward-port/${tag}` &&
      p.base.ref === 'main',
  );
  if (!port || !onMain(commit(port.merge_commit_sha), sha))
    throw Error(`Merge the forward port for ${tag} into main before releasing ${sha}`);
}

export function sourceFor(remote, sha, tag, isolated, local) {
  if (!isolated) {
    verified(sha);
    // Since the last main publication, each isolated fix needs its reviewed port.
    for (const previous of remote.published.toReversed()) {
      if (onMain(remote.tags.get(previous), sha)) break;
      carriedBack(previous, sha);
    }
    return 'main';
  }
  const { stable, tags } = remote;
  if (tag !== nextTag(stable, stable, 'hotfix') || onMain(sha))
    throw Error(`Expected an isolated patch of ${stable}`);
  const pr = verifyHotfix({ api, git, stable, base: tags.get(stable), sha, owner: local });
  return `maintenance/${stable} #${pr}`;
}

function plan(bump) {
  const isolated = bump === 'hotfix';
  const sha = isolated ? commit(git('rev-parse', 'HEAD')) : main();
  if (git('rev-parse', 'HEAD') !== sha || git('status', '--porcelain'))
    throw Error('Use a clean checkout at the remote branch tip: ' + sha);
  version('--check');
  const remote = catalog();
  const tag = nextTag(remote.stable, remote.latest, bump);
  fresh(remote, tag, true);
  if (isolated && git('rev-parse', 'refs/remotes/origin/main') !== main())
    throw Error('Fetch main before previewing a hotfix');
  const source = sourceFor(remote, sha, tag, isolated, true);
  const text = changelog(remote, tag, sha, isolated ? undefined : sha);
  return { tag, sha, text, source };
}

function preview(bump, dryRun) {
  const { tag, sha, text, source } = plan(bump);
  console.log(`${repo} ${source} ${sha}\n${tag}\n${published(text, tag.slice(1))}`);
  if (dryRun) {
    if (bump !== 'hotfix' && main() !== sha) throw Error('Main changed during preview');
    return console.log('Dry run: no tag created');
  }
  const current = plan(bump);
  if (
    tag !== current.tag ||
    sha !== current.sha ||
    text !== current.text ||
    source !== current.source ||
    (bump !== 'hotfix' && main() !== sha)
  )
    throw Error('Release inputs changed during preview');
  createTag(tag, sha);
  console.log(`Created ${tag} at ${sha}`);
}

if (import.meta.main) {
  const [bump, mode, ...rest] = process.argv.slice(2);
  try {
    if (
      !['major', 'minor', 'patch', 'beta', 'hotfix'].includes(bump) ||
      (mode !== undefined && mode !== '--dry-run') ||
      rest.length
    )
      throw Error('usage: pnpm release patch|minor|major|beta|hotfix [--dry-run]');
    preview(bump, mode === '--dry-run');
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
