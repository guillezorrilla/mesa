import type { InstructionRow, WorkspaceFile } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useUnloadGuard } from '@/features/files/useUnloadGuard';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';

/** The project's instruction files, the one that is open, its edits, and what saves them. */
export function useInstructionFiles(props: {
  project: string;
  onDirtyChange: (dirty: boolean) => void;
}) {
  const files = useCommand('instructions.list', { project: props.project });
  const run = useRun();
  const { acting, act } = useAct();
  const [filter, setFilter] = useState<'all' | 'global' | 'project'>('all');
  const [selected, setSelected] = useState<InstructionRow>();
  const [opened, setOpened] = useState<WorkspaceFile>();
  const [draft, setDraft] = useState('');
  const dirty = Boolean(opened && draft !== opened.text);
  const dirtyChanged = useEffectEvent((next: boolean) => props.onDirtyChange(next));
  useEffect(() => dirtyChanged(dirty), [dirty]);
  useUnloadGuard(dirty);
  const visible = (files.data ?? []).filter(
    (row) =>
      filter === 'all' ||
      (filter === 'project' ? row.scope === 'project' : row.scope !== 'project'),
  );
  const open = async (row: InstructionRow) => {
    if (dirty) return;
    const document = await run('instructions.read', { id: row.id, project: props.project });
    if (!document) return;
    setSelected(row);
    setOpened(document);
    setDraft(document.text);
  };
  const save = () =>
    act(async () => {
      if (!selected || !opened || !selected.writable) return undefined;
      const result = await run('instructions.write', {
        id: selected.id,
        project: props.project,
        text: draft,
        revision: opened.revision,
      });
      if (!result) return undefined;
      setOpened({ ...opened, text: draft, revision: result.revision ?? opened.revision });
      await files.refresh();
      return warningOf(result);
    });
  return {
    acting,
    filter,
    setFilter,
    visible,
    selected,
    opened,
    open,
    draft,
    setDraft,
    dirty,
    discard: () => opened && setDraft(opened.text),
    save,
  };
}
