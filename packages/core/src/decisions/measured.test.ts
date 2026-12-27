import { expect, test } from 'vitest';
import { measuredText, PAIRED_PASSED, siteMeasure } from './measured.js';

test('the paired verdicts only include workflows run on the current model', () => {
  expect(PAIRED_PASSED).toEqual({ jev: [], clef: ['supervision', 'relevance'] });
  expect(siteMeasure('clef', 'supervision').paired).toEqual({
    on: { runs: 12, successes: 8, wallMs: 1504694, msPerSuccess: 1504694 / 8 },
    off: { runs: 12, successes: 6, wallMs: 2017195, msPerSuccess: 2017195 / 6 },
    pass: true,
  });
  expect(siteMeasure('jev', 'supervision').paired).toBeUndefined();
  expect(siteMeasure('jev', 'relevance')).toEqual({ quality: { n: 30, accepted: 27, right: 27 } });
  expect(siteMeasure('clef', 'next-step').paired).toBeUndefined();
});

test('each measure reads as one line, "not measured" before a paired run', () => {
  expect(measuredText(siteMeasure('clef', 'evidence'))).toBe(
    'Quality: 96% right where it answered, on 87% of 30 held-out cases. Paired workflows: not measured.',
  );
  const on = { runs: 12, successes: 10, wallMs: 190_800, msPerSuccess: 19_080 };
  const off = { runs: 12, successes: 0, wallMs: 127_200, msPerSuccess: null };
  expect(
    measuredText({ quality: { n: 30, accepted: 28, right: 28 }, paired: { on, off, pass: true } }),
  ).toBe(
    'Quality: 100% right where it answered, on 93% of 30 held-out cases. Paired workflows: 10 of 12 tasks solved against 0 of 12 without, 19 s against unbounded per solved task (passed).',
  );
});
