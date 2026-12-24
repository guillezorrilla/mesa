import type { SkillInventoryRow, WorkspaceFile } from '@mesa/core';
import { useEffect, useEffectEvent, useState } from 'react';
import { warningOf } from '@/components/status/Toast';
import { useUnloadGuard } from '@/features/files/useUnloadGuard';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';

/** The open file of a skill's page: its text, the edits to it, and what saves them. */
export function useSkillFile(props: {
  project: string;
  row: SkillInventoryRow;
  onSaved: () => Promise<void>;
  onSaveCopy?: (file: string, text: string) => Promise<boolean>;
  onDirtyChange: (dirty: boolean) => void;
}) {
  const { row, onSaveCopy } = props;
  const editable = row.writable || onSaveCopy !== undefined;
  const run = useRun();
  const { acting, act } = useAct();
  const [file, setFile] = useState('SKILL.md');
  const [opened, setOpened] = useState<WorkspaceFile>();
  const [draft, setDraft] = useState('');
  const [editing, setEditing] = useState(false);
  const dirty = Boolean(opened && opened.text !== draft);
  const dirtyChanged = useEffectEvent((next: boolean) => props.onDirtyChange(next));
  useEffect(() => dirtyChanged(dirty), [dirty]);
  useUnloadGuard(dirty);
  const open = async (name: string) => {
    const document = await run('skills.read', { id: row.id, project: props.project, file: name });
    if (!document) return;
    setFile(name);
    setOpened(document);
    setDraft(document.text);
  };
  const openFirst = useEffectEvent(() => void open('SKILL.md'));
  // Once: each skill's page is its own, by `key`.
  useEffect(() => openFirst(), []);
  const save = () =>
    act(async () => {
      if (!opened || !editable) return undefined;
      if (onSaveCopy) {
        if (await onSaveCopy(file, draft)) setOpened({ ...opened, text: draft });
        return undefined;
      }
      const result = await run('skills.write', {
        id: row.id,
        project: props.project,
        file,
        text: draft,
        revision: opened.revision,
      });
      if (!result) return undefined;
      setOpened({ ...opened, text: draft, revision: result.revision ?? opened.revision });
      await props.onSaved();
      return warningOf(result);
    });
  return {
    editable,
    acting,
    file,
    opened,
    open,
    draft,
    setDraft,
    dirty,
    discard: () => opened && setDraft(opened.text),
    editing,
    setEditing,
    save,
  };
}
