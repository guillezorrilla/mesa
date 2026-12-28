import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { changelog, git, onMain } from './notes.mjs';
import { checkPort, fresh, publishedPort, sourceFor, version } from './release.mjs';
import { api, catalog, commit, owner, repo } from './remote.mjs';
import { nextTag, parseTag } from './versions.mjs';

// The candidate can move from absent to draft to published without changing its inputs.
function historyDigest({ published, tags }, tag) {
  const refs = [...published.filter((name) => name !== tag), tag].map((name) => [
    name,
    tags.get(name),
  ]);
  return createHash('sha256')
    .update(JSON.stringify(refs))
    .update(readFileSync('CHANGELOG.md'))
    .digest('hex');
}

// The protected job repeats the remote checks after approval and before making the draft public.
function tagged(prepare) {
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
  if (process.env.GITHUB_ACTIONS === 'true') {
    if (process.env.GITHUB_REF_PROTECTED !== 'true' || process.env.GITHUB_ACTOR !== owner)
      throw Error('Expected the owner on a protected release tag');
    const [latest] = api('actions/workflows/release.yml/runs?per_page=1').workflow_runs;
    if (
      String(latest.id) !== process.env.GITHUB_RUN_ID ||
      String(latest.run_number) !== process.env.GITHUB_RUN_NUMBER
    )
      throw Error('Superseded Release run. Dispatch a new run from the current tag.');
  }
  const isolated = !onMain(sha);
  if (isolated && remote.releases.get(tag) === 'published') {
    // Dispatching a finished hotfix must never sign again or open another port.
    const previous = remote.published.findLast((t) => t !== tag && !t.includes('-'));
    if (
      !previous ||
      tag !== nextTag(previous, previous, 'hotfix') ||
      api('releases/latest').tag_name !== tag ||
      git('show', '-s', '--format=%P', sha) !== remote.tags.get(previous)
    )
      throw Error('Inconsistent published hotfix');
    const port = checkPort(tag, publishedPort(tag));
    mkdirSync('release/public-check', { recursive: true });
    execFileSync('sh', ['-ec', '. scripts/release/assets.sh; check_public'], {
      env: { ...process.env, REPO: repo, tag, version: tag.slice(1), DIST: 'release/public-check' },
    });
    if (process.env.GITHUB_OUTPUT) {
      appendFileSync(process.env.GITHUB_OUTPUT, 'published=true\n');
      if (port.draft) appendFileSync(process.env.GITHUB_OUTPUT, `pending=${port.number}\n`);
    }
    if (prepare && port.draft)
      console.warn(`Published. Mark forward port #${port.number} ready for review.`);
    return 'published';
  }
  sourceFor(remote, sha, tag, isolated, false);
  if (
    isolated &&
    process.env.FORWARD_PORT !== undefined &&
    !checkPort(tag, process.env.FORWARD_PORT).draft
  )
    throw Error('Keep the forward port in draft until publication');
  const digest = 'release/inputs/history.sha256';
  if (prepare) {
    if (process.env.GITHUB_OUTPUT)
      appendFileSync(process.env.GITHUB_OUTPUT, `hotfix=${isolated}\n`);
    version('--check');
    version(tag.slice(1));
    version('--check');
    writeFileSync('CHANGELOG.md', changelog(remote, tag, sha));
    mkdirSync('release/inputs', { recursive: true });
    writeFileSync(digest, historyDigest(remote, tag) + '\n');
  } else if (readFileSync(digest, 'utf8').trim() !== historyDigest(remote, tag)) {
    throw Error('Release history changed since verification');
  }
  return remote.releases.get(tag) ?? 'new';
}

if (process.argv[2] === '--check') console.log(tagged(false));
else if (process.argv.length === 2) tagged(true);
else throw Error('usage: node scripts/release/prepare.mjs [--check]');
