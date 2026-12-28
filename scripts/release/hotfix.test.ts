import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { tempDir, testEnv, testGit } from '@mesa/core/testing';
import { expect, it } from 'vitest';
import { verifyHotfix } from './hotfix.mjs';
import { hotfixGithub } from './hotfixGithub.js';

function fixture() {
  const dir = tempDir();
  const git = (...args: string[]) => testGit(dir, ...args);
  const stable = 'v2.3.4';
  const branch = `maintenance/${stable}`;
  git('init', '-q', '-b', 'main');
  for (const path of [
    'changes',
    'scripts/release',
    'apps/desktop/src',
    'rust/crates/tide/src',
    'rust/crates/tide/tests',
    'rust/mesa-cli/tests/cases',
  ])
    mkdirSync(join(dir, path), { recursive: true });
  const write = (path: string, content: string) => writeFileSync(join(dir, path), content);
  const commit = (title: string) => {
    git('add', '-A');
    git('commit', '-qm', title);
    return git('rev-parse', 'HEAD');
  };
  const assets = 'scripts/release/assets.sh';
  copyFileSync(assets, join(dir, assets));
  write('scripts/release/hotfix.mjs', '// supports hotfixes');
  write('changes/README.md', 'Change files');
  write('CHANGELOG.md', '# Changelog\n\n## 2.3.4 - 2026-01-01\n');
  write('scripts/release/version.sh', 'exit 0');
  write('apps/desktop/src/tide.ts', 'first\nsecond\n');
  const base = commit('stable');
  git('tag', stable);
  write('changes/main-only.md', '---\ntype: added\n---\nUnreleased feature.');
  commit('next feature');
  git('update-ref', 'refs/remotes/origin/main', 'main');
  git('switch', '-qc', branch, stable);
  write('apps/desktop/src/tide.ts', 'fixed\nsecond\n');
  write('rust/crates/tide/src/lib.rs', '// fix');
  write('rust/crates/tide/tests/tides.rs', '// test');
  write('rust/mesa-cli/tests/cases/tides.stdout', 'Updated tides');
  write('changes/tide.md', '---\ntype: fixed\n---\nTides work.');
  const sha = commit(`fix(app): tides (#7)\n\nProject review passed for ${'a'.repeat(40)}`);
  return { dir, git, stable, branch, base, sha, write, commit };
}

it('requires the reviewed tree, enforced merge and both fix PR checks on the exact stable', () => {
  const { dir, git, stable, branch, base, sha, write, commit } = fixture();
  const {
    api,
    run,
    tags,
    fake,
    responses,
    merger,
    evidence,
    creation,
    parameters,
    review,
    suite,
    jobs,
    tree,
    ref,
  } = hotfixGithub(dir, git, stable, branch, base, sha);
  const check = (owner = true) => verifyHotfix({ git, api, stable, base, sha, owner });
  const preview = run(['release.mjs', 'hotfix', '--dry-run']);
  expect(preview.status, preview.stderr).toBe(0);
  expect(preview.stdout).toContain(
    `maintenance/${stable} #7 ${sha}\nv2.3.5\n### Fixed\n\n- Tides work. (#7)`,
  );
  expect(preview.stdout).not.toContain('Unreleased feature');
  expect(git('status', '--porcelain')).toBe('');
  expect(run(['release.mjs', 'hotfix', 'main']).status).not.toBe(0);
  expect(run(['release.mjs', 'hotfix', '--after=v2.3.4', '--dry-run']).stderr).toContain('usage:');
  const beta = 'v2.3.5-beta.1';
  tags.push({ name: beta, commit: { sha: git('rev-parse', 'main') } });
  const releases = responses['releases?per_page=100'] as unknown[][];
  releases[0].push({ tag_name: beta, draft: false, prerelease: true });
  expect(run(['release.mjs', 'hotfix', '--dry-run']).stderr).toContain('newer beta');
  releases[0].pop();
  tags[1] = { name: 'v2.3.5', commit: { sha } };
  const prepared = run(['prepare.mjs']);
  expect(prepared.status, prepared.stderr).toBe(0);
  expect(run(['prepare.mjs', '--check']).stdout.trim()).toBe('new');
  const original = 'b'.repeat(40);
  const port = {
    number: 42,
    draft: true,
    state: 'open',
    base: { ref: 'main' },
    head: { ref: 'forward-port/v2.3.5', repo: { full_name: 'guillezorrilla/mesa' } },
  };
  responses['pulls/42'] = port;
  responses['pulls/42/commits?per_page=1'] = [{ sha: original }];
  const publish = () => run(['prepare.mjs', '--check'], { FORWARD_PORT: '42 ' + original });
  expect(publish().stdout.trim()).toBe('new');
  port.state = 'closed';
  expect(publish().stderr).toContain('Invalid forward port #42');
  expect(run(['prepare.mjs'], { GITHUB_RUN_NUMBER: '20' }).status).not.toBe(0);
  tags[1].name = 'v2.4.0';
  expect(run(['prepare.mjs'], { TAG: 'v2.4.0', GITHUB_REF: 'refs/tags/v2.4.0' }).stderr).toContain(
    'isolated patch',
  );
  tags[1].name = 'v2.3.5';
  const outputs = join(fake, 'outputs');
  responses['releases?per_page=100'] = [
    tags.map(({ name }) => ({ tag_name: name, draft: false, prerelease: false })),
  ];
  responses['releases/latest'] = { tag_name: 'v2.3.5' };
  port.state = 'open';
  port.draft = false;
  responses['releases/tags/v2.3.5'] = { body: `<!-- mesa-forward-port 42 ${original} -->` };
  expect(run(['prepare.mjs'], { MISSING: 'true' }).stderr).toContain('incomplete assets');
  const dispatch = run(['prepare.mjs'], { GITHUB_OUTPUT: outputs });
  expect(dispatch.status, dispatch.stderr).toBe(0);
  expect(readFileSync(outputs, 'utf8')).toBe('published=true\n');
  port.draft = true;
  const recheck = run(['prepare.mjs', '--check'], { GITHUB_OUTPUT: outputs });
  expect(recheck.stdout.trim(), recheck.stderr).toBe('published');
  expect(readFileSync(outputs, 'utf8')).toContain('pending=42');
  responses['releases/latest'] = { tag_name: stable };
  responses['releases?per_page=100'] = [[{ tag_name: stable, draft: false, prerelease: false }]];
  expect(check()).toBe(7);
  evidence.pull_requests.push({ number: 7, base: { ref: 'main', sha: base } });
  expect(check).toThrow(/successful verify/);
  evidence.pull_requests.pop();
  const title = evidence.display_title;
  evidence.display_title = 'PR 7 - tides';
  expect(check).toThrow(/successful verify/);
  evidence.display_title = title;
  merger.login = 'someone';
  expect(check).toThrow(/owner must squash/);
  merger.login = 'guillezorrilla';
  const missingReview = (...args: string[]) => (args.includes('--format=%b') ? '' : git(...args));
  expect(() => verifyHotfix({ git: missingReview, api, stable, base, sha, owner: false })).toThrow(
    /project review/,
  );
  creation.actor_id = 4;
  expect(check).toThrow(/owner-only/);
  creation.actor_id = 5;
  parameters.required_approving_review_count = 1;
  expect(check).toThrow(/approval/);
  responses['pulls/7/reviews?per_page=100'] = [review];
  parameters.required_approving_review_count = 2;
  expect(check).toThrow(/approval/);
  parameters.required_approving_review_count = 1;
  expect(check(false)).toBe(7);
  expect(run(['prepare.mjs'], { GITHUB_REF_PROTECTED: 'false' }).status).not.toBe(0);
  responses['releases/latest'] = { tag_name: 'v2.4.0' };
  expect(check).toThrow(/stale/);
  responses['releases/latest'] = { tag_name: stable };
  suite.result = 'bypass';
  expect(check).toThrow(/bypass/);
  suite.result = 'pass';
  jobs[0].conclusion = 'skipped';
  expect(check).toThrow(/verify/);
  expect(run(['prepare.mjs', '--check']).stderr).toContain('successful verify');
  jobs[0].conclusion = 'success';
  review.state = 'DISMISSED';
  expect(check).toThrow(/approval/);
  review.state = 'APPROVED';
  const fakeGit = (...args: string[]) =>
    args[0] === 'diff' ? `${git(...args)}\n.github/workflows/release.yml` : git(...args);
  expect(() => verifyHotfix({ api, git: fakeGit, stable, base, sha, owner: false })).toThrow(
    /expected only/,
  );
  tree.sha = base;
  expect(check).toThrow(/reviewed commit/);
  write('extra', 'another commit');
  const extra = commit('something else');
  ref.object.sha = extra;
  expect(check).toThrow(/tip/);
  expect(() => verifyHotfix({ git, api, stable, base, sha: extra, owner: false })).toThrow(
    /single squash/,
  );
});

it('opens a main PR on a fake remote with the fix alone and leaves the tagged checkout intact', () => {
  const { dir, git, sha, stable, base, write, commit } = fixture();
  const origin = tempDir();
  const tools = tempDir();
  testGit(origin, 'init', '--bare', '-q');
  git('remote', 'add', 'origin', origin);
  git('tag', 'v2.3.5');
  writeFileSync(
    join(tools, 'gh'),
    `#!/bin/sh
echo "$*" >> "$TMPDIR/calls"
case "$2" in
  user) echo guillezorrilla ;;
  */commits*) echo "$FIRST" ;;
  */pulls*) echo "$EXISTING" ;;
  create) echo https://github.com/o/r/pull/42; exit "\${FAIL_CREATE:-0}" ;;
esac`,
    { mode: 0o755 },
  );
  const port = (tag: string, env = {}) =>
    spawnSync('bash', [resolve('scripts/release/forward-port.sh')], {
      cwd: dir,
      encoding: 'utf8',
      env: {
        ...testEnv,
        PATH: `${tools}:${testEnv.PATH}`,
        TMPDIR: tools,
        GITHUB_OUTPUT: join(tools, 'outputs'),
        TAG: tag,
        GITHUB_REF: 'refs/tags/' + tag,
        GITHUB_SHA: git('rev-parse', 'HEAD'),
        GITHUB_REPOSITORY: 'o/r',
        GITHUB_ACTIONS: 'true',
        GITHUB_REF_PROTECTED: 'true',
        GH_TOKEN: 'invented',
        ...env,
      },
    });
  expect(port('v2.3.5', { FAIL_CREATE: '1' }).status).not.toBe(0);
  const target = git('rev-parse', 'origin/forward-port/v2.3.5');
  const moved = git('commit-tree', 'main^{tree}', '-p', 'main', '-m', 'main moved');
  git('update-ref', 'refs/remotes/origin/main', moved);
  const result = port('v2.3.5');
  expect(git('rev-parse', 'origin/forward-port/v2.3.5')).toBe(target);
  expect(result.status, result.stderr).toBe(0);
  expect(readFileSync(join(tools, 'calls'), 'utf8')).toContain(
    'pr create -R o/r --base main --head forward-port/v2.3.5 --draft',
  );
  expect(git('diff', '--name-only', 'main', 'origin/forward-port/v2.3.5')).toBe(
    'apps/desktop/src/tide.ts\nrust/crates/tide/src/lib.rs\nrust/crates/tide/tests/tides.rs\nrust/mesa-cli/tests/cases/tides.stdout',
  );
  expect(git('rev-parse', 'HEAD')).toBe(sha);
  expect(git('diff', '--cached')).toBe('');
  expect(readFileSync(join(tools, 'outputs'), 'utf8').trim()).toBe(
    'identity=42 ' + target + '\nnumber=42',
  );
  const resolution = git(
    'commit-tree',
    target + '^{tree}',
    '-p',
    target,
    '-p',
    moved,
    '-m',
    'resolved',
  );
  git('push', 'origin', resolution + ':refs/heads/forward-port/v2.3.5');
  const retry = port('v2.3.5', {
    EXISTING: 'true 42 link',
    FIRST: `${target} ${git('rev-parse', 'main')}`,
  });
  expect(retry.stdout.trim(), retry.stderr).toBe('link');
  expect(readFileSync(join(tools, 'calls'), 'utf8').match(/pr create/g)).toHaveLength(2);
  write('apps/desktop/src/tide.ts', 'fixed\nfixed again\n');
  write('changes/again.md', '---\ntype: fixed\n---\nAnother fix.');
  commit('fix(app): another fix (#8)');
  git('tag', 'v2.3.6');
  git('switch', '-q', 'main');
  write('apps/desktop/src/tide.ts', 'main change\nconflict\n');
  const newer = commit('main edits both lines');
  git('update-ref', 'refs/remotes/origin/main', newer);
  git('switch', '-q', '--detach', 'v2.3.6');
  const conflict = port('v2.3.6');
  expect(conflict.status, conflict.stderr).toBe(0);
  expect(git('diff', '--name-only', 'main...origin/forward-port/v2.3.6')).toBe(
    'apps/desktop/src/tide.ts',
  );
  expect(git('show', 'origin/forward-port/v2.3.6:apps/desktop/src/tide.ts')).toBe(
    'first\nfixed again',
  );
  write('apps/desktop/src/tide.ts', 'fixed\ninserted\nfixed again\n');
  commit('an earlier insertion');
  write('apps/desktop/src/tide.ts', 'fixed\ninserted\nnew line\nfixed again\n');
  commit('an ambiguous insertion');
  git('tag', 'v2.3.7');
  expect(port('v2.3.7').status).not.toBe(0);
  const wrong = git('commit-tree', target + '^{tree}', '-p', resolution, '-m', 'unrelated commit');
  git('push', 'origin', wrong + ':refs/heads/forward-port/v2.3.5');
  git('switch', '-q', '--detach', 'v2.3.5');
  expect(port('v2.3.5').status).not.toBe(0);
  const history = spawnSync(
    process.execPath,
    [
      '--input-type=module',
      '-e',
      `
    import { changelog } from '${resolve('scripts/release/notes.mjs')}';
    const tags = new Map([['${stable}', '${base}'], ['v2.3.5', '${sha}']]);
    console.log(changelog({tags, published:[...tags.keys()]},'v2.3.6','${target}','${target}'));
  `,
    ],
    { cwd: dir, encoding: 'utf8', env: testEnv },
  );
  expect(history.status, history.stderr).toBe(0);
  expect(history.stdout.match(/Tides work/g)).toHaveLength(1);
  expect(history.stdout).toMatch(/## 2.3.6 [^#]*### Added\n\n- Unreleased feature\.\n\n## 2.3.5 /);
  const number = (run: string) =>
    spawnSync('sh', [resolve('scripts/release/build-number.sh')], {
      cwd: dir,
      encoding: 'utf8',
      env: { ...testEnv, GITHUB_REF: 'refs/tags/v2.3.5', GITHUB_RUN_NUMBER: run },
    }).stdout.trim();
  expect([number('9'), number('10')]).toEqual(['100009', '100010']);
});
