import { expect, test } from 'vitest';
import { byUrgency, crewCounts, workerLine, workersText } from './crewWords';

const crew = (...states: string[]) => states.map((state) => ({ state }));

test("a worker's failure and different project are visible and spoken", () => {
  const failed = {
    id: 'w1',
    title: 'Legend',
    project: 'tides',
    state: 'idle',
    since: 't1',
    context: null,
    unread: false,
    report: { kind: 'failed' },
  };
  const working = { ...failed, state: 'working' };
  expect(crewCounts([working, failed, { state: 'idle' }])).toBe('1 failed, 1 working, 1 done');
  expect(byUrgency([working, failed])[0]).toBe(failed);
  expect(workerLine(failed, 'maps')).toMatchObject({
    project: 'tides',
    word: 'Failed',
    label: 'Legend, tides, Failed',
  });
  expect(workerLine(working, 'tides').label).toBe('Legend, Working');
  expect(workerLine({ ...failed, asking: true }, 'maps').word).toBe('Asks');
  expect(failed.state).toBe('idle');
});

test("a crew's states are counted in words, the most urgent first", () => {
  expect(crewCounts(crew('done', 'queued', 'idle', 'working', 'waiting-question'))).toBe(
    '1 asks, 1 working, 1 queued, 2 done',
  );
  expect(crewCounts(crew('waiting-permission', 'waiting-question', 'later', 'failed'))).toBe(
    '2 ask, 1 failed, 1 later',
  );
  expect(byUrgency(crew('done', 'queued', 'waiting-question')).map((w) => w.state)).toEqual([
    'waiting-question',
    'queued',
    'done',
  ]);
  expect([1, 4].map(workersText)).toEqual(['1 worker', '4 workers']);
});
