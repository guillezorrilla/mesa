// Use the same repository and GitHub identity for reads and the single create-only write.
import { execFileSync } from 'node:child_process';
import { compare, parseTag } from './versions.mjs';

export const repo = 'guillezorrilla/mesa';

export function api(path, ...args) {
  return JSON.parse(
    execFileSync('gh', ['api', '--hostname', 'github.com', `repos/${repo}/${path}`, ...args], {
      encoding: 'utf8',
      maxBuffer: 32 << 20,
    }),
  );
}

function all(path) {
  return api(`${path}?per_page=100`, '--paginate', '--slurp').flat();
}

export function commit(sha) {
  if (!/^[0-9a-f]{40}$/.test(sha)) throw Error('Missing or invalid commit SHA');
  return sha;
}

export function main() {
  const ref = api('git/ref/heads/main');
  if (ref.ref !== 'refs/heads/main' || ref.object.type !== 'commit') throw Error('Missing main');
  return commit(ref.object.sha);
}

export function verified(sha) {
  const path = `actions/workflows/ci.yml/runs?branch=main&event=push&head_sha=${sha}&per_page=1`;
  const [run] = api(path).workflow_runs;
  if (
    run?.head_sha === sha &&
    run.event === 'push' &&
    run.head_branch === 'main' &&
    run.status === 'completed' &&
    run.conclusion === 'success'
  ) {
    const { jobs } = api(`actions/runs/${run.id}/jobs?per_page=100`);
    const checks = jobs.filter((job) => job.name === 'verify');
    if (checks.length === 1 && checks[0].head_sha === sha && checks[0].conclusion === 'success')
      return;
  }
  throw Error(`No successful CI push and verify job on main for ${sha}`);
}

export function catalog() {
  const tags = new Map();
  for (const { name, commit: target } of all('tags')) {
    if (!name.startsWith('v')) continue;
    parseTag(name);
    if (tags.has(name)) throw Error(`Duplicate tag: ${name}`);
    tags.set(name, commit(target.sha));
  }
  const releases = new Map();
  for (const { tag_name: tag, draft, prerelease } of all('releases')) {
    if (!tag.startsWith('v')) continue;
    parseTag(tag);
    if (
      releases.has(tag) ||
      typeof draft !== 'boolean' ||
      (!draft && (!tags.has(tag) || prerelease !== tag.includes('-')))
    )
      throw Error(`Inconsistent release: ${tag}`);
    releases.set(tag, draft ? 'draft' : 'published');
  }
  const published = [...releases.keys()]
    .filter((t) => releases.get(t) === 'published')
    .sort(compare);
  const latest = published.at(-1);
  const stable = published.findLast((t) => !t.includes('-'));
  if (!stable) throw Error('No published stable release');
  return { tags, releases, published, stable, latest };
}

export function createTag(tag, sha) {
  const ref = `refs/tags/${tag}`;
  const result = api('git/refs', '-X', 'POST', '-f', `ref=${ref}`, '-f', `sha=${sha}`);
  if (result.ref !== ref || result.object?.sha !== sha)
    throw Error(`Check ${ref} on GitHub before retrying`);
}
