import type { ApiLibrary, ApiWorkspace } from '@mesa/core/browser';
import { expect, test } from 'vitest';
import { applyImport, restoreImport } from './migration';
import { checkpoint, reopen } from './recovery';

test('migration roundtrip reopens one revision and guards every destination against edits', () => {
  const original = { id: 'local', name: 'Unsaved draft', variables: [] };
  const other = { id: 'other', name: 'Unrelated', variables: [] };
  const workspaces: ApiWorkspace[] = [
    {
      id: 'north',
      name: 'North',
      collections: [],
      environments: [original, other],
      view: { current: 'other' },
    },
    { id: 'south', name: 'South', collections: [], environments: [] },
  ];
  const entries = workspaces.map((workspace, index) => ({
    workspace,
    draft: {
      collections: [],
      environments: [{ ...original, id: index ? 'copy' : 'local', name: 'Imported' }],
      warnings: [],
    },
    report: { counts: '1 copied, 1 replaced', details: ['private path'], entries: [] },
  }));
  const applied = applyImport(workspaces, entries);
  if (!applied) throw new Error('Missing batch');
  const importUndo = checkpoint(1, applied.batch, applied.workspaces);
  // A request saved alone leaves the import out, so there is nothing to undo in that save.
  expect(checkpoint(1, applied.batch, workspaces)).toBeUndefined();
  if (!importUndo) throw new Error('Missing checkpoint');
  expect(JSON.stringify(importUndo)).not.toMatch(/private path|Unrelated/);
  const saved: ApiLibrary = JSON.parse(
    JSON.stringify({
      revision: 2,
      workspaces: applied.workspaces,
      importUndo: { ...importUndo, revision: 2 },
    }),
  );
  expect(reopen({ ...saved, revision: 3 })).toEqual([]);
  const [batch] = reopen(saved);
  if (!batch) throw new Error('Missing saved import');
  expect(batch.size).toBe(2);
  expect(restoreImport(saved.workspaces, batch)).toEqual(workspaces);
  const edited = saved.workspaces.map((w) =>
    w.id === 'south' ? { ...w, environments: [{ ...original, id: 'copy', name: 'New edits' }] } : w,
  );
  expect(restoreImport(edited, batch)).toBeUndefined();
});
