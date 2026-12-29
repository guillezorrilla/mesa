import { execFile } from 'node:child_process';
import { promisify } from 'node:util';
import { repo } from '../release/remote.mjs';

const execute = promisify(execFile);

export async function pages(path) {
  // A 100-job page timed out on the nine-attempt v1.6.5 run.
  const size = path.startsWith('actions/runs/') ? 30 : 100;
  const query = `repos/${repo}/${path}${path.includes('?') ? '&' : '?'}per_page=${size}`;
  const { stdout } = await execute(
    'gh',
    ['api', '--hostname', 'github.com', '--method', 'GET', query, '--paginate', '--slurp'],
    { maxBuffer: 32 << 20 },
  );
  return JSON.parse(stdout);
}

async function list(get, path, key) {
  const responses = await get(path);
  const items = responses.flatMap((page) => page[key]);
  if (items.length !== responses[0].total_count) throw Error(`Incomplete ${key} list for ${path}`);
  return items;
}

async function signingTimes(run, get) {
  const times = new Map();
  const deployments = await get(`deployments?environment=release&sha=${run.head_sha}`);
  for (const deployment of deployments.flat()) {
    if (deployment.ref !== run.head_branch) continue;
    const statuses = (await get(`deployments/${deployment.id}/statuses`)).flat().reverse();
    const first = (state) => statuses.find((s) => s.state === state)?.created_at;
    const job = statuses.find((s) => s.log_url?.includes(`/runs/${run.id}/job/`));
    if (job)
      times.set(Number(job.log_url.split('/').at(-1)), {
        waiting: first('waiting'),
        queued: first('queued'),
        started: first('in_progress'),
        failed: first('error'),
      });
  }
  return times;
}

// Match native-retry.yml. A cancellation alone can also mean a newer push won.
async function lost(job, get) {
  if (job.runner_id !== 0 || job.steps.length !== 0) return false;
  const annotations = await get(`check-runs/${job.id}/annotations`);
  return annotations
    .flat()
    .some((a) => a.message.includes('The job was not acquired by Runner of type hosted'));
}

async function readRun(run, get) {
  const jobs = await list(get, `actions/runs/${run.id}/jobs?filter=all`, 'jobs');
  if (run.name === 'Release') {
    // A retry can start between listing the runs and reading their jobs.
    for (const job of jobs) {
      if (job.run_attempt > run.run_attempt) run.run_attempt = job.run_attempt;
    }
    run.prepared = jobs.some((job) => job.name === 'prepare' && job.conclusion === 'success');
  }
  const macs = [];
  let signing;
  for (const job of jobs) {
    const label = job.labels.find((label) => /^macos-/i.test(label));
    // Copied jobs have fresh IDs but start before their new attempt creates them.
    if (
      !label ||
      !job.conclusion ||
      job.conclusion === 'skipped' ||
      job.started_at < job.created_at
    )
      continue;
    const cancelled = job.conclusion === 'cancelled';
    if (cancelled && !(await lost(job, get))) continue;
    if (!cancelled && !job.runner_id) continue;
    if (job.name !== 'release') {
      if (!job.created_at || (!cancelled && !job.started_at))
        throw Error(`Missing runner times for job ${job.id}`);
      macs.push({
        label,
        job: job.name,
        queued: job.created_at,
        started: cancelled ? null : job.started_at,
      });
      continue;
    }
    signing ??= await signingTimes(run, get);
    const { waiting, queued, started, failed } = signing.get(job.id) ?? {};
    const end = cancelled ? failed : started;
    if (!waiting || !queued || !end || waiting > queued || queued > end)
      throw Error(`Missing or inconsistent deployment times for job ${job.id}`);
    macs.push({ label, job: job.name, waiting, queued, end, started: cancelled ? null : started });
  }
  return macs;
}

// GitHub limits filtered searches to 1,000 results. Read one UTC day per workflow.
export async function macRuns(start, get = pages) {
  const runs = [];
  const end = new Date().toISOString().slice(0, 10);
  for (
    let day = start;
    day <= end;
    day = new Date(Date.parse(day) + 86400000).toISOString().slice(0, 10)
  ) {
    for (const workflow of ['release', 'ci', 'codeql']) {
      const path = `actions/workflows/${workflow}.yml/runs?created=${day}`;
      runs.push(...(await list(get, path, 'workflow_runs')));
    }
  }
  const pending = runs.values();
  async function readJobs() {
    for (const run of pending) {
      try {
        run.macs = await readRun(run, get);
      } catch (error) {
        run.error = error.message;
      }
    }
  }
  await Promise.all(Array.from({ length: 5 }, readJobs));
  return runs;
}
