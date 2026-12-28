import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { tempDir } from '@mesa/core/testing';
import { describe, expect, it } from 'vitest';

const workflow = (name: string) =>
  readFileSync(fileURLToPath(new URL(`../.github/workflows/${name}`, import.meta.url)), 'utf8');

/** The lines of the first `<key>: |` block after `job` in a workflow, as YAML gives them. */
function block(text: string, job: string, key: string): string {
  const lines = text.slice(text.indexOf(`\n  ${job}:\n`)).split('\n');
  const start = lines.findIndex((line) => new RegExp(`^[ -]+${key}: \\|-?$`).test(line)) + 1;
  const indent = (lines[start] ?? '').search(/\S/);
  const end = lines.findIndex((line, i) => i > start && line !== '' && line.search(/\S/) < indent);
  return lines
    .slice(start, end === -1 ? undefined : end)
    .map((line) => line.slice(indent))
    .join('\n')
    .trimEnd();
}

/** Runs a workflow step as Actions does, with a `gh` that answers from `replies` (part of a URL to its JSON) and fails on the rest. */
function step(script: string, env: Record<string, string>, replies: Record<string, unknown> = {}) {
  const dir = tempDir('ci-rules-');
  const cases = Object.entries(replies).map(([url, body], i) => {
    writeFileSync(join(dir, `${i}.json`), JSON.stringify(body));
    return `  *'${url}'*) jq -r "$query" '${dir}/${i}.json' ;;`;
  });
  const gh = [
    '#!/bin/sh',
    `echo "$*" >>'${dir}/calls'`,
    'for query; do :; done',
    'case "$*" in',
    ...cases,
    "  *'-X POST'*) ;;",
    '  *) echo "gh: Not Found (HTTP 404)" >&2; exit 1 ;;',
    'esac',
  ];
  writeFileSync(join(dir, 'gh'), `${gh.join('\n')}\n`, { mode: 0o755 });
  writeFileSync(join(dir, 'calls'), '');
  const ran = spawnSync('bash', ['-e', '-c', script], {
    encoding: 'utf8',
    env: {
      PATH: `${dir}:${process.env.PATH}`,
      GITHUB_REPOSITORY: 'o/r',
      GITHUB_OUTPUT: join(dir, 'output'),
      ...env,
    },
  });
  return { ok: ran.status === 0, out: ran.stdout, calls: readFileSync(join(dir, 'calls'), 'utf8') };
}

const ci = workflow('ci.yml');

it('partitions all Linux app tests exactly once and fails closed', () => {
  const dir = tempDir('ci-parts-');
  const names = ['a::one', 'a::one_more', 'b::nested::two', 'b::three', 'common::fake'];
  writeFileSync(
    join(dir, 'cargo'),
    `#!/bin/sh
while [ "$1" != -- ]; do shift; done
shift
case "$1" in
  --list) printf '%s' "$LIST"; exit "$LIST_STATUS" ;;
  --exact) shift; printf '%s\\n' "$@"; exit "$TEST_STATUS" ;;
  *) exit 2 ;;
esac
`,
    { mode: 0o755 },
  );
  const run = (part: string, env = {}) =>
    spawnSync('sh', ['scripts/verify.sh', 'rust-app', part], {
      encoding: 'utf8',
      env: {
        PATH: `${dir}:${process.env.PATH}`,
        LIST: names.map((name) => `${name}: test\n`).join(''),
        LIST_STATUS: '0',
        TEST_STATUS: '0',
        ...env,
      },
    });
  const matrix = ci.match(/stage: \[rust-lint, rust-unit, (.+)\]/)?.[1] ?? '';
  const selected = [...matrix.matchAll(/rust-app (\d+\/\d+)/g)].flatMap(([, part]) => {
    const ran = run(part ?? '');
    expect(ran.status, ran.stderr).toBe(0);
    return ran.stdout.split('\n').filter((line) => line.includes('::'));
  });
  expect(selected.sort()).toEqual(names);
  for (const env of [
    { LIST: '' },
    { LIST: 'unexpected' },
    { LIST_STATUS: '1' },
    { TEST_STATUS: '1' },
  ])
    expect(run('1/4', env).status).not.toBe(0);
  expect(run('5/4').status).not.toBe(0);
});

describe('mac-changed', () => {
  const rule = block(ci, 'mac-changed', 'run');
  const mac = 'desktop swift rust-mac';
  const listed = (names: readonly string[]) => names.map((filename) => ({ filename }));
  const pull = (files?: unknown[]) =>
    step(
      rule,
      { PR: '7', GITHUB_EVENT_NAME: 'pull_request', GITHUB_REF: 'refs/pull/7/merge' },
      files && { 'pulls/7/files': files },
    ).out.trim();
  const push = (files?: unknown[], green: unknown[] = [{ head_sha: 'aaa' }]) =>
    step(
      rule,
      {
        PR: '',
        GITHUB_EVENT_NAME: 'push',
        GITHUB_REF: 'refs/heads/main',
        GITHUB_SHA: 'bbb',
      },
      {
        'status=success': { workflow_runs: green },
        ...(files && { 'compare/aaa...bbb': { files } }),
      },
    ).out.trim();

  it.each([
    ['docs only', ['README.md'], 'none'],
    ['TypeScript only', ['apps/desktop/src/main.tsx'], 'none'],
    ['plain Rust', ['rust/mesa-core/src/vault/daily.rs'], 'none'],
    ['the Keychain', ['README.md', 'rust/mesa-core/src/shared/keychain/mac.rs'], 'rust-mac'],
    ['Mac compilation', ['rust/Cargo.lock', 'rust/mesa-core/Cargo.toml'], 'rust-mac'],
    ['Apple embeddings', ['rust/mesa-core/src/decisions/related.rs'], 'rust-mac'],
    ['Mac preview cleanup', ['rust/mesa-core/src/sessions/preview/checkout.rs'], 'rust-mac'],
    ['the Tauri crate', ['apps/desktop/src-tauri/src/updater.rs'], 'desktop'],
    ['the push extension', ['apps/mobile/targets/notifications/Package.swift'], 'swift'],
    ['the vectors', ['packages/core/src/phone/protocol/vectors.json'], 'swift'],
    [
      'combined changes',
      ['rust/Cargo.lock', 'apps/desktop/src-tauri/src/lib.rs'],
      'desktop rust-mac',
    ],
    ['CI itself', ['.github/workflows/ci.yml'], mac],
  ] as const)('%s', (_, names, expected) => {
    expect(pull(listed(names))).toBe(`scope=${expected}`);
    expect(push(listed(names))).toBe(`scope=${expected}`);
  });

  it('routes every Rust file with a platform condition to a Mac', () => {
    const files = spawnSync(
      'git',
      ['grep', '-lE', 'target_(os|vendor)[[:space:]]*=', '--', 'rust/*.rs'],
      {
        encoding: 'utf8',
      },
    );
    expect(files.status, files.stderr).toBe(0);
    for (const file of files.stdout.trim().split('\n'))
      expect(pull(listed([file])), file).toBe('scope=rust-mac');
  });

  it('counts the old name of a moved file', () => {
    const moved = [{ filename: 'docs/a.md', previous_filename: 'rust/mesa-core/src/signin/a.rs' }];
    expect(pull(moved)).toBe('scope=rust-mac');
  });

  it('runs all native checks when the list cannot be read or may be cut', () => {
    expect(pull()).toBe(`scope=${mac}`);
    expect(push()).toBe(`scope=${mac}`);
    expect(push(listed(['README.md']), [])).toBe(`scope=${mac}`);
    expect(push(listed(Array.from({ length: 300 }, (_, i) => `docs/${i}.md`)))).toBe(
      `scope=${mac}`,
    );
  });

  it.each([
    ['push', 'refs/tags/v1.0.0', mac],
    ['workflow_dispatch', 'refs/tags/v1.0.0', mac],
    ['workflow_dispatch', 'refs/heads/main', 'desktop swift rust-test'],
    ['schedule', 'refs/heads/main', 'desktop swift rust-test'],
  ])('%s on %s', (event, ref, stages) => {
    const env = { PR: '', GITHUB_EVENT_NAME: event, GITHUB_REF: ref };
    expect(step(rule, env).out.trim()).toBe(`scope=${stages}`);
  });

  it('schedules a full repeat and uses one Mac without a matrix', () => {
    expect(ci).toMatch(/schedule:\s+- cron: ['"]\d+ \d+ \* \* \*['"]/);
    const native = ci.slice(ci.indexOf('\n  native:'), ci.indexOf('\n  verify:'));
    expect(native).toContain('runs-on: macos-latest');
    expect(native).not.toContain('matrix');
  });
});

it('runs all selected Mac checks and propagates an earlier failure', () => {
  const rule = block(ci, 'native', 'run');
  const run = (scope: string) =>
    step(`sh() { echo "$2"; [ "$2" != swift ]; }\n${rule}`, { SCOPE: scope });
  expect(run('desktop rust-mac').ok).toBe(true);
  const failure = run('desktop swift rust-test');
  expect(failure.out.trim().split('\n')).toEqual(['desktop', 'swift', 'rust-test']);
  expect(failure.ok).toBe(false);
  expect(run('').ok).toBe(false);
});

describe('verify', () => {
  const rule = block(ci, 'verify', 'run');
  const passes = (NATIVE: string, SCOPE: string, others = 'success success') =>
    step(rule, { NATIVE, SCOPE, RESULTS: `${others} ${NATIVE}` }).ok;

  it('passes when native passed, or was not needed', () => {
    expect(passes('success', 'desktop swift rust-mac')).toBe(true);
    expect(passes('skipped', 'none')).toBe(true);
  });

  it('fails when native was needed and did not pass, or what it needed is unknown', () => {
    for (const result of ['failure', 'cancelled', 'skipped']) {
      expect(passes(result, 'rust-mac')).toBe(false);
      expect(passes(result, 'desktop swift rust-test')).toBe(false);
    }
    expect(passes('skipped', '', 'success failure')).toBe(false);
    expect(passes('skipped', '')).toBe(false);
  });

  it('fails when any other stage did not pass', () => {
    for (const result of ['failure', 'cancelled', 'skipped'])
      expect(passes('skipped', 'none', `success ${result}`)).toBe(false);
  });
});

describe('native-retry', () => {
  const rule = block(workflow('native-retry.yml'), 'retry', 'run');
  // As GitHub answered for runs 51212975995 (no runner) and 51179755453 (a failed test).
  const noRunner = {
    id: 158184070116,
    name: 'native',
    conclusion: 'cancelled',
    runner_id: 0,
    runner_name: '',
    steps: [],
  };
  const failed = {
    id: 158070980882,
    name: 'native',
    conclusion: 'failure',
    runner_id: 1000019027,
    runner_name: 'GitHub Actions 1000019027',
    steps: [{ name: 'Run pnpm verify rust-test', conclusion: 'failure' }],
  };
  const verify = { id: 1, name: 'verify', conclusion: 'failure', runner_id: 5, steps: [{}] };
  const retry = (job: unknown, newest = 9) =>
    step(
      rule,
      { RUN: '9' },
      {
        'event=push': { workflow_runs: [{ id: newest }] },
        'runs/9/jobs': { jobs: [verify, job] },
      },
    );

  it('runs a native job that got no runner again', () => {
    const ran = retry(noRunner);
    expect(ran.ok).toBe(true);
    expect(ran.calls).toContain('-X POST repos/o/r/actions/jobs/158184070116/rerun');
  });

  it('leaves a real failure, a cancelled job that had a Mac, and a run with a newer one behind it', () => {
    const stopped = { ...failed, conclusion: 'cancelled' };
    for (const ran of [
      retry(failed),
      retry(stopped),
      retry(noRunner, 10),
      retry({ ...noRunner, name: 'rust' }),
    ]) {
      expect(ran.ok).toBe(true);
      expect(ran.calls).not.toContain('POST');
    }
  });
});

describe('release', () => {
  const rule = block(workflow('release.yml'), 'published', 'run');
  const dispatch = (ref: string) =>
    step(rule, { GITHUB_EVENT_NAME: 'workflow_dispatch', GITHUB_REF: ref, TAG: 'v1.2.3' });

  it('only accepts a dispatch from the tag being built', () => {
    expect(dispatch('refs/tags/v1.2.3').ok).toBe(true);
    expect(dispatch('refs/tags/v1.2.2').ok).toBe(false);
    expect(dispatch('refs/heads/v1.2.3').ok).toBe(false);
  });
});
