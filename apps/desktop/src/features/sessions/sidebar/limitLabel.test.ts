import { expect, test } from 'vitest';
import { limitLabel } from './limitLabel';

test("a limited session's badge names when it resumes: the time today, the day too later", () => {
  const now = new Date(2026, 8, 25, 9, 0);
  expect(limitLabel(undefined, now)).toBe('Limit');
  const today = new Date(2026, 8, 25, 14, 10);
  expect(limitLabel(today.toISOString(), now)).toBe(
    `Limit, resumes ${today.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}`,
  );
  const later = limitLabel(new Date(2026, 8, 27, 6, 0).toISOString(), now);
  expect(later).toContain(
    new Date(2026, 8, 27).toLocaleDateString([], { month: 'short', day: 'numeric' }),
  );
});
