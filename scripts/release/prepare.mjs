import { readFileSync, writeFileSync } from 'node:fs';
import { changelog, git } from './notes.mjs';
import { fresh, version } from './release.mjs';
import { catalog, commit, repo, verified } from './remote.mjs';
import { parseTag } from './versions.mjs';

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

if (process.argv[2] === '--check') console.log(tagged(false));
else if (process.argv.length === 2) tagged(true);
else throw Error('usage: node scripts/release/prepare.mjs [--check]');
