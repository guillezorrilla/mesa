import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { tempDir, testEnv, testGit } from '@mesa/core/testing';
import { expect, it } from 'vitest';
import { verifyHotfix } from './hotfix.mjs';

function fixture() {
  const dir = tempDir();
  const git = (...args: string[]) => testGit(dir, ...args);
  const stable = 'v2.3.4';
  const branch = `maintenance/${stable}`;
  git('init', '-q', '-b', 'main');
  for (const path of ['changes', 'scripts/release', 'apps/desktop/src'])
    mkdirSync(join(dir, path), { recursive: true });
  const write = (path: string, content: string) => writeFileSync(join(dir, path), content);
  const commit = (title: string) => {
    git('add', '-A');
    git('commit', '-qm', title);
    return git('rev-parse', 'HEAD');
  };
  write('scripts/release/hotfix.mjs', '// supports hotfixes');
  write('changes/README.md', 'Change files');
  write('CHANGELOG.md', '# Changelog\n\n## 2.3.4 - 2026-01-01\n');
  write('scripts/release/version.sh', 'exit 0');
  const base = commit('stable');
  git('tag', stable);
  write('changes/main-only.md', '---\ntype: added\n---\nUnreleased feature.');
  commit('next feature');
  git('update-ref', 'refs/remotes/origin/main', 'main');
  git('switch', '-qc', branch, stable);
  write('apps/desktop/src/tide.ts', 'fixed');
  write('changes/tide.md', '---\ntype: fixed\n---\nTides work.');
  const sha = commit('fix(app): tides (#7)');
  return { dir, git, stable, branch, base, sha, write, commit };
}

it('requires the reviewed tree, enforced merge and both fix PR checks on the exact stable', () => {
  const { dir, git, stable, branch, base, sha, write, commit } = fixture();
  const pr = {
    number: 7,
    title: 'fix(app): tides',
    created_at: '2025-12-31',
    merged_at: '2026-01-02',
    merge_commit_sha: sha,
    base: { ref: branch },
    head: { sha: 'a'.repeat(40), ref: 'fix/tides', repo: { full_name: 'o/r' } },
    user: { id: 1 },
  };
  const review = {
    user: { id: 2 },
    commit_id: pr.head.sha,
    state: 'APPROVED',
    submitted_at: '2026-01-01',
    author_association: 'OWNER',
  };
  const tree = { sha: git('rev-parse', 'HEAD^{tree}') };
  const suite = {
    id: 9,
    ref: `refs/heads/${branch}`,
    before_sha: base,
    after_sha: sha,
    result: 'pass',
  };
  const checks = ['verify', 'pr-title'];
  const rules = [
    ...['creation', 'deletion', 'non_fast_forward', 'required_linear_history'].map((type) => ({
      type,
    })),
    {
      type: 'pull_request',
      ruleset_id: 1,
      parameters: {
        required_approving_review_count: 1,
        dismiss_stale_reviews_on_push: true,
      },
    },
    {
      type: 'required_status_checks',
      parameters: {
        strict_required_status_checks_policy: true,
        required_status_checks: checks.map((context) => ({ context, integration_id: 15368 })),
      },
    },
  ];
  const jobs = checks.map((name) => ({
    name,
    conclusion: 'success',
    completed_at: '2026-01-01',
    head_sha: pr.head.sha,
  }));
  const ref = { ref: suite.ref, object: { type: 'commit', sha } };
  const responses: Record<string, unknown> = {
    'releases/latest': { tag_name: stable },
    [`git/ref/heads/${branch}`]: ref,
    [`rules/branches/${encodeURIComponent(branch)}`]: rules,
    'rulesets?per_page=100': [{ name: 'release tags', id: 2, target: 'tag' }],
    'rulesets/2': {
      enforcement: 'active',
      conditions: { ref_name: { include: ['refs/tags/v*'], exclude: [] } },
      bypass_actors: [{ actor_type: 'RepositoryRole', actor_id: 5, bypass_mode: 'always' }],
      rules: ['creation', 'update', 'deletion'].map((type) => ({ type })),
    },
    'rulesets/1': { enforcement: 'active', bypass_actors: [] },
    [`rulesets/rule-suites?ref=${encodeURIComponent(suite.ref)}&time_period=month`]: [suite],
    'rulesets/rule-suites/9': {
      rule_evaluations: ['pull_request', 'required_status_checks'].map((rule_type) => ({
        rule_source: { id: 1 },
        rule_type,
        enforcement: 'active',
        result: 'pass',
      })),
    },
    [`pulls?state=closed&base=${encodeURIComponent(branch)}`]: [pr],
    [`git/commits/${pr.head.sha}`]: { tree, parents: [{ sha: base }] },
    'pulls/7/reviews?per_page=100': [review],
  };
  for (const [index, workflow] of ['ci.yml', 'pr-title.yml'].entries()) {
    responses[`actions/workflows/${workflow}/runs?event=pull_request&head_sha=${pr.head.sha}`] = {
      workflow_runs: [
        {
          id: index,
          head_sha: pr.head.sha,
          pull_requests: [],
          created_at: '2026-01-01',
          head_branch: pr.head.ref,
          head_repository: pr.head.repo,
          event: 'pull_request',
          status: 'completed',
          conclusion: 'success',
        },
      ],
    };
    responses[`actions/runs/${index}/jobs?per_page=100`] = { jobs: [jobs[index]] };
  }
  const api = (path: string) => responses[path];
  const check = (owner = true) => verifyHotfix({ git, api, stable, base, sha, owner });
  const fake = tempDir();
  writeFileSync(
    join(fake, 'gh'),
    `#!/bin/sh
if [ "$1" = auth ]; then echo invented; exit; fi
case "$4" in
  user) echo guillezorrilla ;;
  repos/guillezorrilla/mesa/*) jq -e --arg key "\${4#repos/guillezorrilla/mesa/}" '.[$key]' "$HOME/api.json" ;;
  *) exit 1 ;;
esac`,
    { mode: 0o755 },
  );
  const main = git('rev-parse', 'main');
  const tags = [{ name: stable, commit: { sha: base } }];
  Object.assign(responses, {
    'git/ref/heads/main': { ref: 'refs/heads/main', object: { type: 'commit', sha: main } },
    'tags?per_page=100': [tags],
    'releases?per_page=100': [[{ tag_name: stable, draft: false, prerelease: false }]],
    'actions/workflows/release.yml/runs?per_page=1': { workflow_runs: [{ id: 8, run_number: 21 }] },
  });
  const run = (args: string[], env = {}) => {
    writeFileSync(join(fake, 'api.json'), JSON.stringify(responses));
    return spawnSync(process.execPath, [resolve('scripts/release/' + args[0]), ...args.slice(1)], {
      cwd: dir,
      encoding: 'utf8',
      env: {
        ...testEnv,
        HOME: fake,
        PATH: `${fake}:${dirname(process.execPath)}:${testEnv.PATH}`,
        TAG: 'v2.3.5',
        GITHUB_SHA: sha,
        GITHUB_REF: 'refs/tags/v2.3.5',
        GITHUB_REPOSITORY: 'guillezorrilla/mesa',
        GITHUB_ACTIONS: args[0] === 'prepare.mjs' ? 'true' : 'false',
        GITHUB_ACTOR: 'guillezorrilla',
        GITHUB_REF_PROTECTED: 'true',
        GITHUB_RUN_NUMBER: '21',
        GITHUB_RUN_ID: '8',
        ...env,
      },
    });
  };
  const preview = run(['release.mjs', 'hotfix', '--dry-run']);
  expect(preview.status, preview.stderr).toBe(0);
  expect(preview.stdout).toContain(
    `maintenance/${stable} #7 ${sha}\nv2.3.5\n### Fixed\n\n- Tides work. (#7)`,
  );
  expect(preview.stdout).not.toContain('Unreleased feature');
  expect(git('status', '--porcelain')).toBe('');
  expect(run(['release.mjs', 'hotfix', 'main']).status).not.toBe(0);
  tags.push({ name: 'v2.3.5', commit: { sha } });
  const prepared = run(['prepare.mjs']);
  expect(prepared.status, prepared.stderr).toBe(0);
  expect(run(['prepare.mjs', '--check']).stdout.trim()).toBe('new');
  expect(run(['prepare.mjs'], { GITHUB_RUN_NUMBER: '20' }).status).not.toBe(0);
  tags[1].name = 'v2.4.0';
  expect(run(['prepare.mjs'], { TAG: 'v2.4.0', GITHUB_REF: 'refs/tags/v2.4.0' }).stderr).toContain(
    'isolated patch',
  );
  tags[1].name = 'v2.3.5';
  expect(check()).toBe(7);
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
  */pulls*) echo "$EXISTING" ;;
  */commits/*) echo "$METADATA" ;;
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
  const result = port('v2.3.5');
  expect(result.status, result.stderr).toBe(0);
  expect(readFileSync(join(tools, 'calls'), 'utf8')).toContain(
    'pr create -R o/r --base main --head forward-port/v2.3.5',
  );
  expect(git('diff', '--name-only', 'main', 'origin/forward-port/v2.3.5')).toBe(
    'apps/desktop/src/tide.ts',
  );
  expect(git('rev-parse', 'HEAD')).toBe(sha);
  expect(git('diff', '--cached')).toBe('');
  const target = git('rev-parse', 'origin/forward-port/v2.3.5');
  git('update-ref', 'refs/remotes/origin/main', target);
  const retry = port('v2.3.5', {
    EXISTING: `open ${target} link`,
    METADATA: `${git('rev-parse', 'main')} ${git('rev-parse', target + '^{tree}')}`,
  });
  expect(retry.stdout.trim(), retry.stderr).toBe('link');
  expect(readFileSync(join(tools, 'calls'), 'utf8').match(/pr create/g)).toHaveLength(1);
  write('apps/desktop/src/tide.ts', 'fixed again');
  write('changes/again.md', '---\ntype: fixed\n---\nAnother fix.');
  commit('fix(app): another fix (#8)');
  git('tag', 'v2.3.6');
  git('update-ref', 'refs/remotes/origin/main', 'main');
  const conflict = port('v2.3.6');
  expect(conflict.status, conflict.stderr).toBe(0);
  expect(git('diff', '--name-only', 'main...origin/forward-port/v2.3.6')).toBe(
    'apps/desktop/src/tide.ts',
  );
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
