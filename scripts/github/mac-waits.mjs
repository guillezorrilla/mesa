import { parseArgs } from 'node:util';
import { parseTag } from '../release/versions.mjs';
import { macRuns, pages } from './macRuns.mjs';

const seconds = (from, to) => (Date.parse(to) - Date.parse(from)) / 1000;

function byQueue(macs) {
  const groups = new Map();
  for (const { label, job, queued, started } of macs) {
    const hour = Math.floor(new Date(queued).getUTCHours() / 3) * 3;
    const utc = [hour, hour + 3].map((h) => String(h).padStart(2, '0')).join('-');
    const key = JSON.stringify([label, job, utc]);
    if (!groups.has(key)) groups.set(key, { label, job, utc, asked: 0, lost: 0, waits: [] });
    const group = groups.get(key);
    group.asked++;
    if (started) group.waits.push(seconds(queued, started));
    else group.lost++;
  }
  return [...groups.values()]
    .map(({ waits, ...counts }) => {
      waits.sort((a, b) => a - b);
      const percentile = (p) => waits[Math.ceil(waits.length * p) - 1] ?? null;
      return { ...counts, p50Seconds: percentile(0.5), p90Seconds: percentile(0.9) };
    })
    .sort(
      (a, b) =>
        a.label.localeCompare(b.label) || a.job.localeCompare(b.job) || a.utc.localeCompare(b.utc),
    );
}

function byRelease(runs, published) {
  const releases = runs.filter((run) => {
    if (run.name !== 'Release') return false;
    // Older tags predate prepare. Their protected deployment also proves the ref.
    if (run.event === 'workflow_dispatch' && !run.prepared && !run.macs?.some((mac) => mac.waiting))
      return false;
    try {
      parseTag(run.head_branch);
      return true;
    } catch {
      return false;
    }
  });
  return Object.entries(Object.groupBy(releases, (run) => run.head_branch)).map(([tag, group]) => {
    const pushes = group.filter((run) => run.event === 'push').map((run) => run.created_at);
    const pushed = pushes.sort()[0];
    const signing = group.flatMap((run) => run.macs ?? []).filter((mac) => mac.waiting);
    const publication = published.get(tag);
    const incomplete = group.some((run) => run.error);
    return {
      tag,
      attempts: group.reduce((sum, run) => sum + run.run_attempt, 0),
      approvals: incomplete ? null : signing.length,
      approvalSeconds: incomplete
        ? null
        : signing.reduce((sum, mac) => sum + seconds(mac.waiting, mac.queued), 0),
      runnerSeconds: incomplete
        ? null
        : signing.reduce((sum, mac) => sum + seconds(mac.queued, mac.end), 0),
      tagToPublicationSeconds:
        pushed && publication >= pushed ? seconds(pushed, publication) : null,
    };
  });
}

export async function report(args, get = pages) {
  const { values, positionals } = parseArgs({
    args,
    allowPositionals: true,
    options: { json: { type: 'boolean' } },
  });
  const [start] = positionals;
  if (
    positionals.length !== 1 ||
    !/^\d{4}-\d{2}-\d{2}$/.test(start) ||
    !Number.isFinite(Date.parse(start)) ||
    new Date(start).toISOString().slice(0, 10) !== start
  ) {
    throw Error('Usage: node scripts/github/mac-waits.mjs YYYY-MM-DD [--json]');
  }
  const runs = await macRuns(start, get);
  const published = new Map(
    (await get('releases'))
      .flat()
      .filter((r) => !r.draft)
      .map((r) => [r.tag_name, r.published_at]),
  );
  const data = {
    queues: byQueue(runs.flatMap((run) => run.macs ?? [])),
    releases: byRelease(runs, published),
    unreadable: runs.filter((run) => run.error).map((run) => ({ run: run.id, error: run.error })),
  };
  if (values.json) return JSON.stringify(data, null, 2);
  return Object.entries(data)
    .map(([title, rows]) => {
      if (!rows.length) return `${title}: none`;
      return [
        title,
        Object.keys(rows[0]).join('\t'),
        ...rows.map((row) =>
          Object.values(row)
            .map((v) => v ?? '-')
            .join('\t'),
        ),
      ].join('\n');
    })
    .join('\n\n');
}

if (import.meta.main) {
  try {
    console.log(await report(process.argv.slice(2)));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
