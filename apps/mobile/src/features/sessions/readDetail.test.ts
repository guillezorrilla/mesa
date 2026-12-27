import type { PhoneDetail, PhoneRow } from '@mesa/core/phone';
import { expect, test, vi } from 'vitest';
import { readDetail } from './readDetail';

const row: PhoneRow = {
  id: 'tide1234',
  title: 'Tides',
  agent: 'codex',
  project: null,
  state: 'working',
  since: '',
  unread: true,
  context: null,
};
const oversized = new Error('a phone message of 2520632 bytes is over 600 KB');

test('an oversized session retries just one reply, then keeps the right board row or cached chat', async () => {
  const detail: PhoneDetail = {
    row,
    goal: null,
    replies: [],
    tail: [],
    queued: [],
    archived: false,
    more: true,
  };
  const read = vi.fn().mockRejectedValueOnce(oversized).mockResolvedValueOnce(detail);
  const link = { read, lastHeard: async () => undefined };
  expect((await readDetail(link, row.id, 10)).detail).toBe(detail);
  expect(read.mock.calls[1]?.[0]).toEqual({ method: 'session', id: row.id, replies: 1 });
  read
    .mockRejectedValueOnce(oversized)
    .mockRejectedValueOnce(oversized)
    .mockResolvedValueOnce({ rows: [{ ...row, id: 'other' }, row] });
  const limited = await readDetail(link, row.id, 10);
  expect(limited.row).toBe(row);
  expect(limited.detail).toBeUndefined();
  expect(limited.error).not.toContain('600 KB');
  read.mockRejectedValueOnce(oversized).mockRejectedValueOnce(oversized);
  const saved = await readDetail(link, row.id, 20, Promise.resolve({ detail, keptAt: 42 }));
  expect(saved).toMatchObject({ detail, keptAt: 42 });
  const fresh = { ...detail, goal: 'New reply' };
  read.mockRejectedValueOnce(oversized).mockResolvedValueOnce(fresh);
  expect(await readDetail(link, row.id, 10, Promise.resolve(saved))).toEqual({ detail: fresh });
  expect(read).toHaveBeenCalledTimes(9);
});

test('a different Mac error never retries or reads the board', async () => {
  const read = vi.fn().mockRejectedValue(new Error('missing session'));
  expect(await readDetail({ read, lastHeard: async () => undefined }, row.id, 10)).toEqual({
    error: 'missing session',
  });
  expect(read).toHaveBeenCalledTimes(1);
});
