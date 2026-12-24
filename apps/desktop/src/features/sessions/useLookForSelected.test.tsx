// @vitest-environment happy-dom
import type { TreeRow } from '@mesa/core';
import { act, useState } from 'react';
import { expect, test } from 'vitest';
import { deferred, fakeBridge, renderWithMesa } from '@/lib/testing';
import { SessionRecovery } from './selected/SessionRecovery';
import { useLookForSelected } from './useLookForSelected';

test('a session with no row yet is loading until it was looked for, and then unavailable', async () => {
  const answered = deferred();
  let answers: (rows: TreeRow[]) => void = () => {};
  const look = async () => {
    await answered.promise;
  };
  function Screen() {
    const [rows, setRows] = useState<TreeRow[]>([]);
    answers = setRows;
    const loaded = useLookForSelected('newnewnew', rows, look);
    const none = () => {};
    return (
      <SessionRecovery
        loaded={loaded}
        acting={false}
        onResume={none}
        onWake={none}
        onDialog={none}
      />
    );
  }
  await renderWithMesa(<Screen />, fakeBridge({}).bridge);
  expect(document.body.textContent).toContain('Loading session...');
  // A look that fails brings no rows.
  await act(async () => answered.resolve(undefined));
  expect(document.body.textContent).toContain('Loading session...');
  await act(async () => answers([]));
  expect(document.body.textContent).toContain('Session unavailable');
});
