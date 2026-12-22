import type { MoveReason, ProjectMove } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { NamedSteps } from '@/components/NamedSteps';
import { Button } from '@/components/ui/button';
import { useAct } from '@/lib/useAct';
import { useCall, useCommand } from '@/lib/useCommand';
import { useProfiles } from '../useProfiles';
import { CheckStep } from './CheckStep';
import { ChooseStep } from './ChooseStep';
import { CopiedDialog } from './CopiedDialog';
import type { Copied } from './CopiedStep';
import { MOVE_STEPS } from './moveWords';
import { OpenMoves } from './OpenMoves';
import { ProfileName } from './ProfileName';
import { useMoveDraft } from './useMoveDraft';
import { useMovePlan } from './useMovePlan';

/**
 * Moves projects to another profile in three steps (ADR-0046): choose, check what goes, and, once it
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
  const { profiles } = useProfiles();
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
      await projects.refreshEverywhere();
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
      const { move, from, to, wholeVault } = result.data;
      setCopied({ id: move, from, to: to.profile, whole: wholeVault || kept });
      return undefined;
    });
  const open = (move: ProjectMove) => {
    if (move.state === 'copied')
      setCopied({
        id: move.id,
        from: profiles?.find((profile) => profile.current)?.name ?? 'this profile',
        to: move.to,
        whole: kept,
      });
    else {
      draft.setExisting(move.to);
      draft.setProjects(move.projects);
      draft.setWhole(move.wholeVault);
      draft.setTake(move.take);
    }
  };

  const problem = failed ?? error;
  const alert = problem && (
    <p role="alert" className="break-words text-sm text-destructive">
      {problem}
    </p>
  );
  if (copied) return <CopiedDialog copied={copied} onClose={done} />;
  if (checking && plan) {
    const known = { ...asked, ...Object.fromEntries(plan.asks.map((unit) => [unit.key, unit])) };
    const open = new Set([...plan.asks.map((unit) => unit.key), ...draft.take]);
    return (
      <ActionDialog
        testId="move-projects"
        size="wide"
        title={
          <span className="leading-6">
            Check what goes to <ProfileName name={plan.to.profile} />
          </span>
        }
        description="Nothing is copied yet."
        submit={{
          label: acting ? 'Copying...' : `Copy to ${plan.to.profile}`,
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
        <NamedSteps steps={MOVE_STEPS} current={1} />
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
      </ActionDialog>
    );
  }
  return (
    <ActionDialog
      testId="move-projects"
      size="wide"
      title="Move projects to another profile"
      description="They are copied first. Nothing leaves this profile until you say so."
      submit={{ label: 'Next', testId: 'move-next', disabled: !ready }}
      onSubmit={() => {
        if (!ready) return;
        // Read again: what is shown is as it is now, and a second Enter cannot copy it unread.
        again();
        setChecking(true);
      }}
      onCancel={close}
    >
      <NamedSteps steps={MOVE_STEPS} current={0} />
      <OpenMoves
        moves={moves.data?.filter(({ state }) => state === 'copied' || state === 'copying') ?? []}
        onOpen={open}
      />
      {projects.data && others && (
        <ChooseStep projects={projects.data} profiles={others} draft={draft} plan={plan} />
      )}
      {alert}
    </ActionDialog>
  );
}
