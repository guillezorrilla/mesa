import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test } from 'vitest';

test('only isolated relay calls inform hop timings, and socket loss needs a tap marker', () => {
  const dir = mkdtempSync(join(tmpdir(), 'mesa-latency-'));
  try {
    const frame = (way: string, t: number, id?: number) => ({
      way,
      frame: way === 'in' ? 'msg' : 'send',
      relay: true,
      t,
      id,
      at: new Date(t).toISOString(),
      size: 100,
    });
    writeFileSync(
      join(dir, 'mac.jsonl'),
      [frame('in', 10, 1), frame('out', 20)].map((f) => JSON.stringify(f)).join('\n'),
    );
    const sample = [{ from: 0, to: 30, ms: 30 }];
    const report = (frames: unknown[], rpcId?: string) => {
      writeFileSync(
        join(dir, 'run.json'),
        JSON.stringify({
          frames,
          results: { sessions: [{ ...sample[0], rpcId }], 'after a dead socket': sample },
        }),
      );
      return execFileSync(
        process.execPath,
        [join(import.meta.dirname, 'latency-report.mjs'), 'run.json'],
        { env: { MEASURE_DIR: dir }, encoding: 'utf8' },
      );
    };
    const sent = frame('out', 1);
    const received = frame('in', 29, 2);
    expect(report([sent, received])).toContain('| sessions | 1 |');
    const other = [
      { ...sent, rpcId: 'discovery' },
      { ...received, rpcId: 'discovery' },
    ];
    expect(report(other, 'list')).not.toContain('| sessions |');
    const mixed = report([sent, received, frame('in', 30, 3)]);
    expect(mixed).not.toContain('| sessions |');
    expect(mixed).toContain('Unverified dead socket');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
