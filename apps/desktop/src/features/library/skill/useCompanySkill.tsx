import type { JoinedLibrary } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { OwnCopyDialog } from '../ownCopy/OwnCopyDialog';
import { ProposeDialog } from '../ownCopy/ProposeDialog';
import { HistoryDialog } from './HistoryDialog';

type Shown = 'propose' | 'read' | 'history' | 'drop';

/**
 * What a person does with one company Skill: switches it, reads, uses, proposes or gives up their own
 * copy, and goes back to an older text. `dialog` is the open one of its dialogs.
 */
export function useCompanySkill(props: {
  library: JoinedLibrary;
  skill: string;
  onChanged: () => Promise<unknown>;
}) {
  const { library, skill, onChanged } = props;
  const run = useRun();
  const { acting, act } = useAct();
  const [shown, show] = useState<Shown>();
  const close = () => show(undefined);
  const copy = library.drafts.find((draft) => draft.name === skill);
  const after = async (done: unknown, next?: Shown) => {
    if (done === undefined) return undefined;
    await onChanged();
    show(next);
    return undefined;
  };
  const dialog =
    shown === 'propose' ? (
      <ProposeDialog
        library={library}
        skill={skill}
        onClose={close}
        onSent={() => void onChanged()}
      />
    ) : shown === 'read' ? (
      <OwnCopyDialog
        library={library}
        skill={skill}
        onClose={close}
        onUsed={() => void after(true)}
      />
    ) : shown === 'history' ? (
      <HistoryDialog
        library={library}
        skill={skill}
        busy={acting || copy !== undefined}
        onClose={close}
        onTakeBack={(at) =>
          void act(async () => after(await run('library.change', { skill, at }), 'propose'))
        }
      />
    ) : shown === 'drop' ? (
      <ActionDialog
        testId="library-drop"
        title={`Use ${library.name}'s ${skill} again?`}
        description={`Your own version is deleted from this Mac. A pull request you opened stays open on ${library.host}.`}
        submit={{
          label: 'Delete my version',
          testId: 'library-drop-yes',
          disabled: acting,
          variant: 'destructive',
        }}
        onSubmit={() => void act(async () => after(await run('library.drop', { skill })))}
        onCancel={close}
      />
    ) : null;
  return {
    copy,
    acting,
    show,
    dialog,
    turn: (enabled: boolean) =>
      act(async () => after(await run('library.skill', { name: skill, enabled }))),
    /** Saves `text` as a file of the own copy, which this Mac then uses; whether it did. */
    save: async (file: string, text: string) => {
      const saved = await run('library.change', { skill, file, text });
      if (saved) await onChanged();
      return saved !== undefined;
    },
  };
}
