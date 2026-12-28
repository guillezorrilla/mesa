import { execFileSync } from 'node:child_process';
import { appendFileSync, readFileSync, writeFileSync } from 'node:fs';
import { git, published, releaseSection, withSection } from './notes.mjs';
import { verifyHotfix } from './hotfix.mjs';
import { api, catalog, commit, createTag, main, repo, verified } from './remote.mjs';
import { compare, nextTag, parseTag } from './versions.mjs';

function fresh({ tags, releases }, tag, creating) {
  for (const existing of new Set([...tags.keys(), ...releases.keys()])) {
    if (compare(existing, tag) > 0 || (creating && existing === tag))
      throw Error(`${tag} is stale or already reserved by ${existing}`);
  }
}

const onMain = (sha, tip = 'refs/remotes/origin/main') => git('merge-base', sha, tip) === sha;

function carriedBack(tag, sha) {
  const head = `${repo.split('/')[0]}:forward-port/${tag}`;
  const pulls = api(`pulls?state=closed&base=main&head=${encodeURIComponent(head)}`);
  const port = pulls.find((p) => p.merged_at && p.head.repo?.full_name === repo &&
    p.head.ref === `forward-port/${tag}` && p.base.ref === 'main');
  if (!port || !onMain(commit(port.merge_commit_sha), sha))
    throw Error(`Merge the forward port for ${tag} into main before releasing ${sha}`);
}

// The last committed section is the migration boundary. Old tags include abandoned releases.
export function changelog({ tags, published: history }, candidate, sha, tip = 'refs/remotes/origin/main') {
  if (git('rev-parse', '--is-shallow-repository') !== 'false') throw Error('Full history required');
  let text = git('show', 'HEAD:CHANGELOG.md');
  const base = 'v' + text.match(/^## (\S+) - /m)?.[1];
  const start = history.indexOf(base);
  if (start < 0 || base.includes('-')) throw Error(`Missing published baseline: ${base}`);
  let previous = tags.get(base);
  let mainStable = previous;
  let stable = base;
  const pending = [];
  const versions = history.slice(start + 1);
  if (candidate && !versions.includes(candidate)) versions.push(candidate);
  for (const tag of versions) {
    const target = tag === candidate ? sha : tags.get(tag);
    const beta = tag.includes('-');
    // A hotfix consumes no main change files, including those previewed in a beta.
    let from = tags.get(stable);
    if (onMain(target, tip)) {
      git('merge-base', '--is-ancestor', previous, target);
      if (previous === target && (beta || previous === mainStable))
        throw Error(`Already released ${target}`);
      if (tag === candidate) for (const fix of pending) carriedBack(fix, target);
      pending.length = 0;
      from = beta ? previous : mainStable;
      previous = target;
      if (!beta) mainStable = target;
    } else {
      if (tag !== nextTag(stable, stable, 'hotfix') || git('show', '-s', '--format=%P', target) !== from)
        throw Error(`Invalid hotfix history at ${tag}`);
      pending.push(tag);
    }
    text = withSection(text, tag.slice(1), releaseSection(tag, from, target));
    if (!beta) stable = tag;
  }
  return text;
}

function version(...args) {
  execFileSync('sh', ['scripts/release/version.sh', ...args], { stdio: 'inherit' });
}

function hotfix(remote, sha, tag, owner) {
  const { stable, tags } = remote;
  if (tag !== nextTag(stable, stable, 'hotfix') || onMain(sha))
    throw Error(`Expected an isolated patch of ${stable}`);
  return verifyHotfix({ api, git, stable, base: tags.get(stable), sha, owner });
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
  let source = 'main';
  if (isolated) {
    if (git('rev-parse', 'refs/remotes/origin/main') !== main()) throw Error('Fetch main before previewing a hotfix');
    const pr = hotfix(remote, sha, tag, true);
    source = `maintenance/${remote.stable} #${pr}`;
  } else verified(sha);
  const text = changelog(remote, tag, sha, isolated ? undefined : sha);
  return { tag, sha, text, source };
}

function preview(bump, dryRun) {
  if (bump === 'hotfix') {
    const login = execFileSync('gh', ['api', '--hostname', 'github.com', 'user', '--jq', '.login'], { encoding: 'utf8' });
    if (login.trim() !== repo.split('/')[0]) throw Error('Use the repository owner account');
  }
  const { tag, sha, text, source } = plan(bump);
  console.log(`${repo} ${source} ${sha}\n${tag}\n${published(text, tag.slice(1))}`);
  if (dryRun) return console.log('Dry run: no tag created');
  const current = plan(bump);
  if (tag !== current.tag || sha !== current.sha || text !== current.text ||
    source !== current.source || (bump !== 'hotfix' && main() !== sha))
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
  if (process.env.GITHUB_ACTIONS === 'true') {
    if (process.env.GITHUB_REF_PROTECTED !== 'true' || process.env.GITHUB_ACTOR !== repo.split('/')[0])
      throw Error('Expected the owner on a protected release tag');
    const [latest] = api('actions/workflows/release.yml/runs?per_page=1').workflow_runs;
    if (String(latest.id) !== process.env.GITHUB_RUN_ID ||
      String(latest.run_number) !== process.env.GITHUB_RUN_NUMBER)
      throw Error('Superseded Release run. Dispatch a new run from the current tag.');
  }
  const isolated = !onMain(sha);
  if (isolated) hotfix(remote, sha, tag, false);
  else verified(sha);
  const text = changelog(remote, tag, sha);
  if (prepare) {
    if (process.env.GITHUB_OUTPUT)
      appendFileSync(process.env.GITHUB_OUTPUT, `hotfix=${isolated}\n`);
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
