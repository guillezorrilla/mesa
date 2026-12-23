import { expect, test } from 'vitest';
import { statusBarFit } from './statusBarFit';

test('wide, the bar is as set; at 1100 px it turns Compact; narrower the bars go, then chips fold', () => {
  const three = [3, 2, 2];
  expect(statusBarFit(1400, three, 'detailed')).toEqual({ style: 'detailed', shown: 3 });
  expect(statusBarFit(1400, three, 'compact')).toEqual({ style: 'compact', shown: 3 });
  // Too many windows for Detailed: Compact even when wide.
  expect(statusBarFit(1100, [3, 3, 3], 'detailed')).toEqual({ style: 'compact', shown: 3 });
  expect(statusBarFit(1099, three, 'detailed')).toEqual({ style: 'compact', shown: 3 });
  expect(statusBarFit(600, three, 'detailed')).toEqual({ style: 'bare', shown: 3 });
  // Two bare chips beside +N; the tightest, first, kept longest.
  expect(statusBarFit(170, three, 'detailed')).toEqual({ style: 'bare', shown: 2 });
  expect(statusBarFit(100, three, 'detailed')).toEqual({ style: 'bare', shown: 0 });
});
