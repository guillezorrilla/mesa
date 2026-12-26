import { expect, test } from 'vitest';
import { NoteTimeSchema } from './time.js';

// Tests run with TZ=UTC (vitest.config.ts), so local time here is UTC.

test('frontmatter times are read in the new form and the older ISO UTC form', () => {
  expect(NoteTimeSchema.safeParse('2026-09-24T07:05').success).toBe(true);
  expect(NoteTimeSchema.safeParse('2026-09-24T07:05:09').success).toBe(true);
  expect(NoteTimeSchema.safeParse('2026-09-24T07:05:09.123Z').success).toBe(true);
  expect(NoteTimeSchema.safeParse('2026-09-24 07:05').success).toBe(false);
  // A zone-less time parses as local, so file names in UTC still come out right.
  expect(new Date('2026-09-24T07:05:09').toISOString()).toBe('2026-09-24T07:05:09.000Z');
});
