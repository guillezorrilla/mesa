import { spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { tempDir, testEnv } from '@mesa/core/testing';

// A merged maintenance PR and the GitHub API responses for the release subprocess.
export function hotfixGithub(
  dir: string,
  git: (...args: string[]) => string,
  stable: string,
  branch: string,
  base: string,
  sha: string,
) {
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
  const parameters = { required_approving_review_count: 0, dismiss_stale_reviews_on_push: true };
  const creation = { actor_type: 'RepositoryRole', actor_id: 5, bypass_mode: 'always' };
  const merger = { login: 'guillezorrilla' };
  const rules = [
    ...['creation', 'deletion', 'non_fast_forward', 'required_linear_history'].map((type) => ({
      type,
      ruleset_id: type === 'creation' ? 3 : 1,
    })),
    { type: 'pull_request', ruleset_id: 1, parameters },
    {
      type: 'required_status_checks',
      ruleset_id: 1,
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
    'rulesets/3': {
      target: 'branch',
      enforcement: 'active',
      conditions: { ref_name: { include: ['refs/heads/maintenance/*'], exclude: [] } },
      bypass_actors: [creation],
      rules: [{ type: 'creation' }],
    },
    'rulesets/2': {
      target: 'tag',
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
    'pulls?state=all&head=o%3Afix%2Ftides&per_page=100': [pr],
    [`pulls?state=closed&base=${encodeURIComponent(branch)}`]: [pr],
    [`git/commits/${pr.head.sha}`]: { tree, parents: [{ sha: base }] },
    'pulls/7': { ...pr, merged_by: merger },
    'pulls/7/reviews?per_page=100': [],
  };
  for (const [index, workflow] of ['ci.yml', 'pr-title.yml'].entries()) {
    responses[`actions/workflows/${workflow}/runs?event=pull_request&head_sha=${pr.head.sha}`] = {
      workflow_runs: [
        {
          id: 500,
          head_sha: pr.head.sha,
          pull_requests: [],
          created_at: '2026-01-03',
          head_branch: pr.head.ref,
          head_repository: pr.head.repo,
          event: 'pull_request',
          status: 'completed',
          conclusion: 'failure',
        },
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
  const fake = tempDir();
  writeFileSync(
    join(fake, 'gh'),
    `#!/bin/sh
if [ "$1" = auth ]; then echo invented; exit; fi
if [ "$1" = release ]; then
  . scripts/release/assets.sh
  digest=${"a".repeat(64)}
  if [ "$2" = view ]; then
    if [ "$MISSING" = true ]; then assets=""; fi
    jq -n --arg digest "sha256:$digest" --arg names "$assets SHA256SUMS" '{isDraft:false,assets:($names|split(" ")|map({name:.,state:"uploaded",size:3,digest:$digest}))}'
  elif [ "$2" = download ]; then
    mkdir -p "$DIST/public"
    for f in Mesa.app.tar.gz.sig "$linux_x86_64.sig" "$linux_aarch64.sig"; do echo abc > "$DIST/public/$f"; done
    for name in $assets; do echo "$digest  $name"; done > "$DIST/public/SHA256SUMS"
    manifest "$DIST/public" > "$DIST/public/latest.json"
  else exit 1; fi
  exit
fi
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
  return {
    api,
    run,
    tags,
    fake,
    responses,
    merger,
    creation,
    parameters,
    review,
    suite,
    jobs,
    tree,
    ref,
  };
}
