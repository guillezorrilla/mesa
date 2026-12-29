import { spawnSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { tempDir, testEnv } from '@mesa/core/testing';
import { expect, it } from 'vitest';

const tag = 'v1.2.3';
const day = new Date().toISOString().slice(0, 10);
const at = (time: string) => `${day}T${time}Z`;
const native = {
  id: 1,
  name: 'native',
  labels: ['macos-latest'],
  runner_id: 12,
  conclusion: 'success',
  created_at: at('02:00:00'),
  started_at: at('02:00:04'),
  steps: [{}],
};
const lost = { ...native, id: 2, runner_id: 0, steps: [], conclusion: 'cancelled' };
const release = {
  name: 'Release',
  head_branch: tag,
  head_sha: 'abc',
  event: 'push',
  created_at: at('02:00:00'),
};
const runs = (...workflow_runs: unknown[]) => [
  { total_count: workflow_runs.length, workflow_runs },
];
const jobs = (...jobs: unknown[]) => [{ total_count: jobs.length, jobs }];
const shortage = [
  [{ message: 'The job was not acquired by Runner of type hosted even after multiple attempts' }],
];

function command(replies: Record<string, unknown>) {
  const dir = tempDir('mac-waits-');
  const paths = Object.entries({
    'actions/workflows/ci.yml/runs': runs(),
    'actions/workflows/codeql.yml/runs': runs(),
    'actions/workflows/release.yml/runs': runs(),
    'releases?': [[]],
    ...replies,
  }).map(([path, body], i) => {
    writeFileSync(join(dir, `${i}.json`), JSON.stringify(body));
    return `  *'/${path}'*) cat '${dir}/${i}.json' ;;`;
  });
  writeFileSync(
    join(dir, 'gh'),
    `#!/bin/sh
[ "$1 $2 $3 $4 $5 $7 $8" = "api --hostname github.com --method GET --paginate --slurp" ] || exit 2
case "$6" in
  */runs/*/jobs*) case "$6" in *'filter=all&per_page=30') ;; *) exit 4 ;; esac ;;
  *workflows/*) case "$6" in *'created=${day}&'*) ;; *) exit 3 ;; esac ;;
esac
case "$6" in
${paths.join('\n')}
  *) exit 1 ;;
esac
`,
    { mode: 0o755 },
  );
  return (...args: string[]) =>
    spawnSync(process.execPath, ['scripts/github/mac-waits.mjs', ...args], {
      encoding: 'utf8',
      env: { ...testEnv, PATH: `${dir}:${testEnv.PATH}` },
    });
}

it('counts real Mac requests by label, job and UTC window, retaining partial results on read errors', () => {
  const run = command({
    'actions/workflows/ci.yml/runs': runs({ id: 1 }, { id: 2 }, { id: 3 }, { id: 4 }),
    'actions/runs/1/jobs?filter=all': jobs(
      native,
      lost,
      { ...native, id: 3, started_at: at('02:00:40'), conclusion: 'failure' },
      { ...native, id: 4, created_at: at('02:30:00') },
      { ...lost, id: 5 },
      { ...lost, steps: [{}] },
      { ...lost, runner_id: 1 },
      { ...native, conclusion: 'skipped' },
      { ...native, labels: ['ubuntu-latest'] },
      {
        ...native,
        id: 6,
        labels: ['macos-26-intel'],
        name: 'desktop',
        created_at: at('03:00:00'),
        started_at: at('03:00:00'),
      },
    ),
    'actions/runs/2/jobs?filter=all': jobs({ ...lost, id: 99 }),
    'actions/runs/4/jobs?filter=all': jobs({
      ...native,
      id: 10,
      conclusion: 'failure',
      started_at: null,
    }),
    'check-runs/2/annotations': shortage,
    'check-runs/5/annotations': [
      [{ message: 'Canceling since a higher priority waiting request exists' }],
    ],
  });
  const result = run(day, '--json');
  expect(result.status, result.stderr).toBe(0);
  const data = JSON.parse(result.stdout);
  expect(data.queues).toEqual([
    {
      label: 'macos-26-intel',
      job: 'desktop',
      utc: '03-06',
      asked: 1,
      lost: 0,
      p50Seconds: 0,
      p90Seconds: 0,
    },
    {
      label: 'macos-latest',
      job: 'native',
      utc: '00-03',
      asked: 3,
      lost: 1,
      p50Seconds: 4,
      p90Seconds: 40,
    },
  ]);
  expect(data.unreadable.map(({ run }: { run: number }) => run)).toEqual([2, 3, 4]);
  const text = run(day).stdout;
  expect(text).toContain('macos-latest\tnative\t00-03\t3\t1\t4\t40');
  expect(text).toContain('unreadable');
  expect(run('2026-02-30').status).toBe(1);
});

it('pairs each signing job with its deployment and counts approvals once across attempts', () => {
  const status = (id: number, state: string, time: string) => ({
    log_url: `https://example.org/actions/runs/4/job/${id}`,
    state,
    created_at: at(time),
  });
  const run = command({
    'actions/workflows/release.yml/runs': runs(
      { ...release, id: 4, event: 'workflow_dispatch', run_attempt: 1 },
      { ...release, id: 5, event: 'workflow_dispatch', run_attempt: 1 },
      { ...release, id: 6, event: 'workflow_dispatch', run_attempt: 1 },
      { ...release, id: 7, head_branch: 'version-update', run_attempt: 1 },
      { ...release, id: 8, head_branch: 'v1.0.0', run_attempt: 1 },
      { ...release, id: 9, run_attempt: 1 },
    ),
    'actions/runs/4/jobs?filter=all': [
      { total_count: 2, jobs: [{ ...lost, name: 'release' }] },
      { total_count: 2, jobs: [{ ...native, name: 'release', id: 7, run_attempt: 2 }] },
    ],
    'actions/runs/5/jobs?filter=all': jobs(
      { name: 'prepare', labels: ['ubuntu-latest'], conclusion: 'success' },
      { ...native, name: 'release', conclusion: 'skipped' },
    ),
    'actions/runs/6/jobs?filter=all': jobs({
      name: 'prepare',
      labels: ['ubuntu-latest'],
      conclusion: 'failure',
    }),
    'actions/runs/7/jobs?filter=all': jobs(),
    'actions/runs/8/jobs?filter=all': jobs(),
    'actions/runs/9/jobs?filter=all': jobs(),
    'check-runs/2/annotations': shortage,
    'deployments?environment=release&sha=abc': [
      [
        { id: 8, ref: tag },
        { id: 9, ref: tag },
      ],
    ],
    'deployments/8/statuses': [
      [
        status(7, 'in_progress', '03:01:07'),
        status(7, 'queued', '03:01:00'),
        status(7, 'queued', '03:01:00'),
        status(7, 'waiting', '02:59:00'),
      ],
    ],
    'deployments/9/statuses': [
      [
        status(2, 'error', '02:18:00'),
        status(2, 'queued', '02:03:00'),
        status(2, 'waiting', '02:02:00'),
      ],
    ],
    'releases?': [
      [
        { tag_name: tag, published_at: at('03:30:00') },
        { tag_name: 'v1.0.0', published_at: at('01:59:59') },
      ],
    ],
  });
  const data = JSON.parse(run('--json', day).stdout);
  expect(data.unreadable).toEqual([]);
  expect(data.releases).toEqual([
    {
      tag,
      attempts: 4,
      approvals: 2,
      approvalSeconds: 180,
      runnerSeconds: 907,
      tagToPublicationSeconds: 5400,
    },
    {
      tag: 'v1.0.0',
      attempts: 1,
      approvals: 0,
      approvalSeconds: 0,
      runnerSeconds: 0,
      tagToPublicationSeconds: null,
    },
  ]);
  expect(data.queues).toMatchObject([
    { job: 'release', utc: '00-03', asked: 1, lost: 1, p50Seconds: null, p90Seconds: null },
    { job: 'release', utc: '03-06', asked: 1, lost: 0, p50Seconds: 7, p90Seconds: 7 },
  ]);
});
