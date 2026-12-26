// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import { envelope, fakeBridge, managedRow, renderWithMesa } from '@/lib/testing';
import { usePastSession } from './usePastSession';

function Past({ id }: { id?: string }) {
  const past = usePastSession(id);
  return <p>{past ? (past.row?.id ?? 'none left') : 'looking'}</p>;
}

test('a session the board left out is found by its record, and one with none is not', async () => {
  const { bridge } = fakeBridge({
    sessions: () => envelope([managedRow('past0001', { endedAt: '2026-01-01T10:00:00.000Z' })]),
  });
  await renderWithMesa(
    <>
      <Past id="past0001" />
      <Past id="gone0001" />
      <Past />
    </>,
    bridge,
  );
  const said = [...document.querySelectorAll('p')].map((p) => p.textContent);
  expect(said).toEqual(['past0001', 'none left', 'looking']);
});
