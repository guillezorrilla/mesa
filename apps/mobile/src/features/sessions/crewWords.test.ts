import { expect, test } from 'vitest';
import { byUrgency, crewCounts, workersText } from './crewWords';

const crew = (...states: string[]) => states.map((state) => ({ state }));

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
