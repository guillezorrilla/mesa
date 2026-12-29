import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { armTotals, armsVerdict, PAIRED_GATE } from '../../../packages/core/src/decisions/evaluation/paired.ts';
import { tasks } from './tasks.mjs';

const rows = readFileSync(0, 'utf8').trim().split('\n').map(JSON.parse);
for (const row of rows) {
  assert(row.calls === 0 ? row.status === 'skipped' && row.packet === 0 :
    row.calls === 1 && ['accepted', 'abstained'].includes(row.status), 'Incomplete ranking evidence');
  assert(Number.isFinite(row.wall) && typeof row.success === 'boolean');
  assert(!row.failedTurn || (!row.success && !row.action));
}
assert.equal(tasks.length, PAIRED_GATE.tasks);
assert.equal(rows.length, 4 * tasks.length * PAIRED_GATE.repetitions);

function summarize(agent, arm) {
  const runs = rows.filter(r => r.agent === agent && r.arm === arm);
  for (const task of tasks) {
    for (let rep = 1; rep <= PAIRED_GATE.repetitions; rep++) {
      assert.equal(runs.filter(r => r.task === task.id && r.rep === rep).length, 1);
    }
  }
  const sum = key => runs.reduce((n, r) => n + Number(r[key]), 0);
  const maximum = key => Math.max(...runs.map(r => r[key]));
  const latency = runs.map(r => r.ms).sort((a, b) => a - b);
  const totals = armTotals({ runs: runs.length, successes: sum('success'), wallMs: sum('wall') });
  const suggestions = runs.filter(r => r.advice).length;
  const measured = key => runs.every(r => Number.isFinite(r[key])) ? sum(key) : null;
  console.log(agent, arm, {
    ...totals, actions: sum('action'), suggestions, right: suggestions - sum('wrong'),
    irrelevant: sum('wrong'), missed: sum('missed'), unexpectedPackets: sum('unexpectedPacket'),
    p95: latency[Math.ceil(latency.length * 0.95) - 1], maxPacket: maximum('packet'),
    maxAdvice: maximum('advice'), input: measured('input'), cached: measured('cached'),
    output: measured('output'), agentUsd: measured('usd'), calls: sum('calls'),
    rankTokens: measured('tokens'), rankUsd: measured('rankUsd'),
  });
  return totals;
}

for (const agent of ['codex', 'claude']) {
  const current = summarize(agent, 'current');
  const related = summarize(agent, 'related');
  console.log(agent, armsVerdict(related, current));
}
