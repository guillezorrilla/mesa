import type { MoveReason, ProjectMove } from '@mesa/core';
import { counted } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/calls/useAct';
import { useCall, useCommand, useOptional } from '@/lib/calls/useCommand';
import { useProfiles } from '../useProfiles';
import { CheckStep } from './CheckStep';
import { ChooseStep } from './ChooseStep';
import { CopiedDialog } from './CopiedDialog';
import type { Copied } from './CopiedStep';
import { MoveStep } from './MoveStep';
import { OpenMoves } from './OpenMoves';
import { ProfileName } from './ProfileName';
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
  const moves = useCommand('moves.list');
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
  // What it asked about, by key: a thing taken along is no question to the next plan.
  const [asked, setAsked] = useState<Record<string, MoveReason>>({});
  const [copied, setCopied] = useState<Copied>();
  const [failed, setFailed] = useState<string>();
  const { acting, act } = useAct();
  const call = useCall();
  // A vault that any move copied whole is never touched again.
  const kept = moves.data?.some((move) => move.wholeVault && move.state !== 'undone') ?? false;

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
  const copy = () =>
    act(async () => {
      if (!draft.choice || !plan || !ready) return undefined;
      setFailed(undefined);
      // The place that was shown, also when it was Mesa's suggestion.
      const vault = plan.to.vaultFor ? plan.to.vault : undefined;
      const result = await call('moves.copy', { ...draft.choice, vault });
      if (!result.ok || !result.data.move) {
        setFailed(result.ok ? 'Nothing was copied.' : result.error.message);
        again();
        void moves.refresh();
        return undefined;
      }
      const { move, from, to, wholeVault, projects: names } = result.data;
      setCopied({ id: move, from, to: to.profile, whole: wholeVault || kept, projects: names });
      return undefined;
    });
  const open = (move: ProjectMove) => {
    if (move.state === 'copied' || move.left)
      setCopied({
        id: move.id,
        from: profiles?.find((profile) => profile.current)?.name ?? 'this profile',
        to: move.to,
        whole: kept,
        projects: move.projects,
        left: move.left?.how,
      });
    else {
      draft.setExisting(move.to);
      draft.setProjects(move.projects);
      draft.setWhole(move.wholeVault);
      draft.setTake(move.take);
    }
  };

  const unread = projects.error ?? unlisted;
  const problem = failed ?? error;
  const alert = <ErrorLine className="break-words">{problem}</ErrorLine>;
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
  if (checking && plan) {
    const known = { ...asked, ...Object.fromEntries(plan.asks.map((unit) => [unit.key, unit])) };
    const open = new Set([...plan.asks.map((unit) => unit.key), ...draft.take]);
    return (
      <ActionDialog
        testId="move-projects"
        size="wide"
        title={
          <span className="leading-6">
            Ready to copy to <ProfileName name={plan.to.profile} />
          </span>
        }
        description="The originals stay here, and your code is not touched."
        submit={{
          label: acting ? 'Copying...' : `Copy ${counted(plan.projects.length, 'project')}`,
          testId: 'move-copy',
          disabled: acting || !ready || plan.projects.length === 0,
        }}
        note={
          <Button
            type="button"
            variant="ghost"
            className="-ml-3"
            disabled={acting}
            onClick={() => {
              setFailed(undefined);
              setChecking(false);
            }}
          >
            Back
          </Button>
        }
        onSubmit={() => void copy()}
        onCancel={close}
      >
        <MoveStep at={2}>
          <CheckStep
            plan={plan}
            asked={Object.values(known).filter((unit) => open.has(unit.key))}
            take={draft.take}
            onTake={(take) => {
              setAsked(known);
              draft.setTake(take);
            }}
          />
          {alert}
        </MoveStep>
      </ActionDialog>
    );
  }
  return (
    <ActionDialog
      testId="move-projects"
      size="wide"
      title="Move projects to another profile"
      description="You get a copy first. Nothing here is removed."
      submit={{ label: 'Next', testId: 'move-next', disabled: !ready }}
      onSubmit={() => {
        if (!ready) return;
        // Read again: what is shown is as it is now, and a second Enter cannot copy it unread.
        again();
        setChecking(true);
      }}
      onCancel={close}
    >
      <MoveStep at={1}>
        <OpenMoves
          moves={moves.data?.filter(({ state }) => state === 'copied' || state === 'copying') ?? []}
          onOpen={open}
        />
        {projects.data && others ? (
          <ChooseStep projects={projects.data} profiles={others} draft={draft} plan={plan} />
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
          <Muted role="status">Reading your projects...</Muted>
        )}
        {alert}
      </MoveStep>
    </ActionDialog>
  );
}
