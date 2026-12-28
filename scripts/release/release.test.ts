import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { tempDir, testEnv, testGit } from '@mesa/core/testing';
import { expect, it } from 'vitest';
import { compare, nextTag, parseTag } from './versions.mjs';

it('orders stable and beta tags numerically and rejects ambiguous versions', () => {
  expect(nextTag('v1.9.9', 'v1.9.9', 'patch')).toBe('v1.9.10');
  expect(nextTag('v1.9.9', 'v1.9.9', 'minor')).toBe('v1.10.0');
  expect(nextTag('v1.9.9', 'v1.9.9', 'major')).toBe('v2.0.0');
  expect(nextTag('v1.9.9', 'v1.9.9', 'beta')).toBe('v1.9.10-beta.1');
  expect(nextTag('v1.9.9', 'v1.9.10-beta.9', 'beta')).toBe('v1.9.10-beta.10');
  expect(['v1.10.0', 'v1.9.10', 'v1.9.10-beta.10', 'v1.9.10-beta.9'].sort(compare)).toEqual([
    'v1.9.10-beta.9',
    'v1.9.10-beta.10',
    'v1.9.10',
    'v1.10.0',
  ]);
  for (const bad of ['v1.01.0', '1.2.3', 'v1.2.3-beta', 'v1.2.3-rc.0', 'v1.2.3-beta.01'])
    expect(() => parseTag(bad)).toThrow();
});

function fixture() {
  const root = tempDir('release-');
  const cwd = join(root, 'repo');
  const git = (...args: string[]) => testGit(cwd, ...args);
  const read = (path: string) => readFileSync(join(cwd, path), 'utf8');
  const put = (path: string, text: string) => {
    mkdirSync(dirname(join(cwd, path)), { recursive: true });
    writeFileSync(join(cwd, path), text);
  };
  const merge = (slug: string, pr: number) => {
    put(`changes/${slug}.md`, `---\ntype: fixed\n---\n\n${slug} works.\n`);
    git('add', '-A');
    git('commit', '-qm', `fix(tides): ${slug} (#${pr})`);
    return git('rev-parse', 'HEAD');
  };
  put('CHANGELOG.md', '# Changelog\n\n## 1.0.0 - 2026-01-01\n\n### Fixes\n\n- Old.\n');
  put(
    'package.json',
    '{"name":"tides","version":"1.0.0","scripts":{"release":"node scripts/release/release.mjs"}}',
  );
  put('apps/desktop/package.json', '{"name":"tides-app","version":"1.0.0"}');
  put('apps/mobile/package.json', '{"version":"8.0.0"}');
  put('apps/desktop/src-tauri/tauri.conf.json', '{"version":"../package.json"}');
  put('apps/desktop/src-tauri/Cargo.toml', '[package]\nversion = "1.0.0"\n');
  put(
    'apps/desktop/src-tauri/Cargo.lock',
    '[[package]]\nname = "mesa-desktop"\nversion = "1.0.0"\n',
  );
  put('rust/mesa-core/commands.json', '{"version":"1.0.0"}');
  mkdirSync(join(cwd, 'scripts/release'), { recursive: true });
  for (const name of [
    'release.mjs',
    'hotfix.mjs',
    'prepare.mjs',
    'notes.mjs',
    'remote.mjs',
    'versions.mjs',
    'version.sh',
  ])
    copyFileSync('scripts/release/' + name, join(cwd, 'scripts/release', name));
  git('init', '-q', '-b', 'main');
  const base = merge('reef', 1);
  const beta = merge('kelp', 2);
  const sha = merge('cove', 3);
  git('update-ref', 'refs/remotes/origin/main', sha);
  const tags = (extra = '') =>
    JSON.stringify([
      [
        { name: 'v1.0.0', commit: { sha: base } },
        { name: 'v1.0.1-beta.1', commit: { sha: beta } },
        ...(extra ? [{ name: extra, commit: { sha } }] : []),
      ],
    ]);
  writeFileSync(
    join(root, 'gh'),
    `#!/bin/sh
if [ "$*" = "auth token --hostname github.com --user guillezorrilla" ]; then echo invented; exit; fi
[ "$GH_TOKEN" = invented ] || exit 1
case "$*" in
  'api --hostname github.com user --jq .login') echo "$LOGIN" ;;
  *git/ref/heads/main*) echo '{"ref":"refs/heads/main","object":{"type":"commit","sha":"'$MAIN'"}}' ;;
  *ci.yml/runs*head_sha=${sha}*) echo '{"workflow_runs":[{"id":7,"event":"push","head_branch":"main","head_sha":"${sha}","status":"completed","conclusion":"success"}]}' ;;
  *runs/7/jobs*) echo '{"jobs":[{"name":"verify","head_sha":"${sha}","conclusion":"'$VERIFY'"}]}' ;;
  */tags[?]*) echo "$TAGS" ;;
  */releases[?]*) echo "$RELEASES" ;;
  *git/refs*) echo "$*" >> "$LOG"; echo '{"ref":"refs/tags/v1.0.1","object":{"sha":"${sha}"}}' ;;
  *) exit 1 ;;
esac\n`,
    { mode: 0o755 },
  );
  const log = join(root, 'writes');
  writeFileSync(log, '');
  const releases = (extra: object[] = []) =>
    JSON.stringify([
      [{ tag_name: 'v1.0.0', draft: false, prerelease: false }],
      [{ tag_name: 'v1.0.1-beta.1', draft: false, prerelease: true }, ...extra],
    ]);
  const run = (args: string[], overrides = {}) =>
    spawnSync(process.execPath, args, {
      cwd,
      encoding: 'utf8',
      env: {
        ...testEnv,
        PATH: `${root}:${dirname(process.execPath)}:${testEnv.PATH}`,
        HOME: root,
        MAIN: sha,
        LOGIN: 'guillezorrilla',
        VERIFY: 'success',
        TAGS: tags(),
        RELEASES: releases(),
        LOG: log,
        TAG: 'v1.0.1',
        GITHUB_SHA: sha,
        GITHUB_REF: 'refs/tags/v1.0.1',
        GITHUB_REPOSITORY: 'guillezorrilla/mesa',
        ...overrides,
      },
    });
  return {
    git,
    read,
    run,
    tags,
    releases,
    sha,
    base,
    put,
    writes: () => readFileSync(log, 'utf8'),
  };
}

it('previews a verified remote SHA and prepares the same stable notes offline', () => {
  const { git, read, run, tags, sha, writes } = fixture();
  const command = ['scripts/release/release.mjs', 'patch'];
  const preview = run([...command, '--dry-run']);
  expect(preview.status, preview.stderr).toBe(0);
  expect(preview.stdout).toContain(
    `main ${sha}\nv1.0.1\n### Fixed\n\n- cove works. (#3)\n- kelp works. (#2)`,
  );
  expect(preview.stdout).not.toContain('reef');
  expect(writes()).toBe('');
  expect(git('status', '--porcelain')).toBe('');
  const beta = run(['scripts/release/release.mjs', 'beta', '--dry-run']);
  expect(beta.stdout).toContain('v1.0.1-beta.2');
  expect(beta.stdout).toContain('cove works.');
  expect(beta.stdout).not.toContain('kelp works.');
  const created = run(command);
  expect(created.status, created.stderr).toBe(0);
  expect(writes().trim().split('\n')).toEqual([
    `api --hostname github.com repos/guillezorrilla/mesa/git/refs -X POST -f ref=refs/tags/v1.0.1 -f sha=${sha}`,
  ]);
  const env = { TAGS: tags('v1.0.1') };
  const prepared = run(['scripts/release/prepare.mjs'], env);
  expect(prepared.status, prepared.stderr).toBe(0);
  const text = read('CHANGELOG.md');
  expect(text).toContain('## 1.0.1 - ');
  expect(text.match(/kelp works/g)).toHaveLength(2);
  expect(text.match(/cove works/g)).toHaveLength(1);
  expect(text).toContain('### Fixes\n\n- Old.');
  expect(text).not.toContain('reef');
  expect(JSON.parse(read('rust/mesa-core/commands.json')).version).toBe('1.0.1');
  expect(git('diff', '--name-only', '--', 'changes', 'apps/mobile', 'site')).toBe('');
  expect(run(['scripts/release/prepare.mjs', '--check'], env).stdout.trim()).toBe('new');
});

it('checks the prepared beta across draft and public retries without replaying history', () => {
  const { run, tags, releases, base, read, put } = fixture();
  const tag = 'v1.0.1-beta.2';
  const env = { TAG: tag, GITHUB_REF: `refs/tags/${tag}`, TAGS: tags(tag) };
  const prepare = ['scripts/release/prepare.mjs'];
  const prepared = run(prepare, env);
  expect(prepared.status, prepared.stderr).toBe(0);
  const check = (extra: object) =>
    run([...prepare, '--check'], { ...env, GIT_TRACE: '1', ...extra });
  for (const draft of [true, false]) {
    const retry = check({ RELEASES: releases([{ tag_name: tag, draft, prerelease: true }]) });
    expect(retry.status, retry.stderr).toBe(0);
    expect(retry.stdout.trim()).toBe(draft ? 'draft' : 'published');
    expect(retry.stderr).not.toMatch(/git (log|show|diff) /);
  }
  const moved = check({ TAGS: env.TAGS.replace(base, 'a'.repeat(40)) });
  expect(moved.stderr).toContain('Release history changed');
  put('CHANGELOG.md', read('CHANGELOG.md') + 'altered');
  expect(check({}).stderr).toContain('Release history changed');
});

it('requires an explicit abandoned stable tag and a later fix to advance past it', () => {
  const { run, tags, git, sha, writes } = fixture();
  const env = { TAGS: tags('v2.0.0').replace(sha, git('rev-parse', 'HEAD^')) };
  const patch = ['scripts/release/release.mjs', 'patch'];
  const recover = [...patch, '--after=v2.0.0', '--dry-run'];
  expect(run([...patch, '--dry-run'], env).status).not.toBe(0);
  expect(run(recover).status).not.toBe(0);
  expect(run(recover, { TAGS: tags('v2.0.0') }).status).not.toBe(0);
  const preview = run(recover, env);
  expect(preview.status, preview.stderr).toBe(0);
  expect(preview.stdout).toContain('Skipping unpublished v2.0.0');
  expect(preview.stdout).toContain('v2.0.1\n### Fixed\n\n- cove works. (#3)\n- kelp works. (#2)');
  const beta = { TAGS: env.TAGS.replace('v2.0.0', 'v1.0.1-beta.2') };
  const args = ['--after=v1.0.1-beta.2', '--dry-run'];
  expect(run([...patch, ...args], beta).status).not.toBe(0);
  const retry = run(['scripts/release/release.mjs', 'beta', ...args], beta);
  expect(retry.status, retry.stderr).toBe(0);
  expect(retry.stdout).toContain('v1.0.1-beta.3\n### Fixed\n\n- cove works. (#3)');
  expect(retry.stdout).not.toContain('kelp works.');
  expect(writes()).toBe('');
});

it('fails closed on a stale checkout, failed check, reserved tag, moved ref or dirty tree', () => {
  const { run, base, tags, writes, put } = fixture();
  const command = ['scripts/release/release.mjs', 'patch'];
  for (const env of [
    { LOGIN: 'someone-else' },
    { MAIN: base },
    { VERIFY: 'failure' },
    { TAGS: tags('v1.0.1') },
    { TAGS: '[]' },
  ])
    expect(run(command, env).status).not.toBe(0);
  const prepare = ['scripts/release/prepare.mjs'];
  expect(run(prepare, { TAGS: tags('v1.0.1'), GITHUB_SHA: base }).status).not.toBe(0);
  expect(run(prepare, { TAGS: tags('v1.0.2') }).status).not.toBe(0);
  expect(run(prepare, { TAGS: tags('v1.0.1'), GITHUB_REF: 'refs/heads/v1.0.1' }).status).not.toBe(
    0,
  );
  put('changes/draft.md', 'uncommitted');
  expect(run(command).status).not.toBe(0);
  expect(writes()).toBe('');
});
