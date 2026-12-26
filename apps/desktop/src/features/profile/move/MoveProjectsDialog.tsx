import type { MoveReason } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Working } from '@/components/status/Working';
import { StepStack } from '@/components/steps/StepStack';
import { Button } from '@/components/ui/button';
import { useCall, useCommand, useOptional } from '@/lib/calls/useCommand';
import { useProfiles } from '../useProfiles';
import { CheckStep } from './CheckStep';
import { ChooseStep } from './ChooseStep';
import { CopiedDialog } from './CopiedDialog';
import { MOVE_PARTS } from './moveWords';
import { OpenMoves } from './OpenMoves';
import { useMoveCopy } from './useMoveCopy';
import { useMoveDraft } from './useMoveDraft';
import { useMovePlan } from './useMovePlan';

/**
 * Moves projects to another profile in three steps (ADR-0047): choose, check what goes, and, once it
 * is copied, keep both or remove the original on a yes of its own.
 */
export function MoveProjectsDialog(props: {
  /** The project it was opened on. */
  chosen?: string;
  /** That project's original was removed. */
  onRemoved?: () => void;
  onClose: () => void;
}) {
  const projects = useCommand('projects.list');
  // The sidebar counts them.
  const archived = useOptional('sessions.archived');
  const { profiles, error: unlisted, refresh: relist, switchTo } = useProfiles();
  const others = profiles?.filter((profile) => !profile.current);
  const draft = useMoveDraft(
    props.chosen,
    others?.map((profile) => profile.name),
  );
  const { plan, error, ready, again } = useMovePlan(draft.choice);
  const [checking, setChecking] = useState(false);
  /** It was checked once: the person can go back and forth while what they chose is whole. */
  const [checked, setChecked] = useState(false);
  // What it asked about, by key: a thing taken along is no question to the next plan.
  const [asked, setAsked] = useState<Record<string, MoveReason>>({});
  const { moves, copied, failed, acting, copy, open, forget } = useMoveCopy(
    draft,
    { plan, ready, again },
    profiles?.find((profile) => profile.current)?.name,
  );
  const call = useCall();

  const close = () => {
    if (!acting) props.onClose();
  };
  const done = async (removed: boolean) => {
    if (removed) {
      const left = await call('projects.list');
      if (left.ok && !left.data.some((project) => project.name === props.chosen))
        props.onRemoved?.();
      await Promise.all([projects.refreshEverywhere(), archived.refreshEverywhere()]);
    }
    props.onClose();
  };
  const unread = projects.error ?? unlisted;
  const problem = failed ?? error;
  if (copied)
    return (
      <CopiedDialog
        copied={copied}
        onClose={done}
        onOpen={async () => {
          if (await switchTo(copied.to)) props.onClose();
        }}
      />
    );
  const check = () => {
    if (!ready) return;
    // Read again: what is shown is as it is now, and a second Enter cannot copy it unread.
    again();
    setChecking(true);
    setChecked(true);
  };
  const back = () => {
    forget();
    setChecking(false);
  };
  const known = {
    ...asked,
    ...Object.fromEntries(plan?.asks.map((unit) => [unit.key, unit]) ?? []),
  };
  const asks = new Set([...(plan?.asks.map((unit) => unit.key) ?? []), ...draft.take]);
  return (
    <ActionDialog
      testId="move-projects"
      size="medium"
      setup
      dirty={checked}
      title="Move projects to another profile"
      description="You get a copy first. Nothing here is removed."
      error={problem}
      aside={
        checking && (
          <Button type="button" variant="outline" disabled={acting} onClick={back}>
            Back
          </Button>
        )
      }
      submit={
        checking && plan
          ? {
              label: acting ? 'Copying...' : `Copy ${counted(plan.projects.length, 'project')}`,
              testId: 'move-copy',
              disabled: acting || !ready || plan.projects.length === 0,
            }
          : { label: 'Next', testId: 'move-next', disabled: !ready }
      }
      onSubmit={() => (checking ? void copy() : check())}
      onCancel={close}
    >
      <StepStack
        className="min-h-[27rem]"
        at={checking ? 1 : 0}
        onOpen={(index) => (index === 0 ? back() : check())}
        parts={[
          {
            ...MOVE_PARTS[0],
            done: checking,
            opens: !acting,
            body: (
              <>
                <OpenMoves
                  moves={
                    moves.data?.filter(({ state }) => state === 'copied' || state === 'copying') ??
                    []
                  }
                  onOpen={open}
                />
                {projects.data && others ? (
                  <ChooseStep
                    projects={projects.data}
                    profiles={others}
                    draft={draft}
                    plan={plan}
                  />
                ) : unread ? (
                  <RetryAlert
                    title="Your projects could not be read"
                    message={unread.message}
                    onRetry={() => {
                      void projects.refresh();
                      void relist();
                    }}
                  />
                ) : (
                  <Working>Reading your projects.</Working>
                )}
              </>
            ),
          },
          {
            ...MOVE_PARTS[1],
            done: false,
            opens: checked && ready,
            body: plan && (
              <CheckStep
                plan={plan}
                asked={Object.values(known).filter((unit) => asks.has(unit.key))}
                take={draft.take}
                onTake={(take) => {
                  setAsked(known);
                  draft.setTake(take);
                }}
              />
            ),
          },
          { ...MOVE_PARTS[2], done: false, opens: false, body: null },
        ]}
      />
    </ActionDialog>
  );
}
