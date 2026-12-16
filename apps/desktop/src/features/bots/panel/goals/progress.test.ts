import { expect, test } from 'vitest';
import { progress } from './progress';

const of = (target: string | undefined, ...values: string[]) =>
  progress({
    id: 'm1',
    text: 'x',
    state: 'active',
    measure: 'x',
    target,
    readings: values.map((value) => ({ at: '2026-12-15T09:00:00.000Z', value })),
  });

test('a target to reach is a share of it, one to come down to the other way round', () => {
  expect(of('14 days', '2 days', '7 days').share).toBe(0.5);
  expect(of('8 minutes or less', '6').share).toBe(1);
  expect(of('8', '20', '14 min').share).toBe(0.5);
  expect(of('0', '10', '4').share).toBe(0.6);
  expect(of('2 or less', '3', '3').share).toBe(0);
  expect(of('1,200', '300').share).toBe(0.25);
});

test('words without a number have no share', () => {
  expect(of('green', 'red').share).toBeUndefined();
  expect(of(undefined, '3').share).toBeUndefined();
  expect(of('5').share).toBeUndefined();
  expect(of('5', '3', 'unknown')).toEqual({ counts: [3], goal: 5, share: undefined });
});
