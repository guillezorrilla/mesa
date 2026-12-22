import type { ProjectRow } from '@mesa/core';
import { useState } from 'react';
import { ActionDialog } from '@/components/ActionDialog';
import { Muted } from '@/components/Muted';
import { useToast, warningOf } from '@/components/Toast';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useCall } from '@/lib/useCommand';
import { ProjectField } from '../fields/ProjectField';
import { SharedSummaryView } from './SharedSummaryView';
import { useSharedSummary } from './useSharedSummary';

/**
 * A new session that reads a shared one (`mesa open --from-share`): its link, pasted or from a
 * `mesa://share` link, what the share holds, and the session's own project and goal. A link comes
 * from anywhere, so nothing starts before the person presses Start session.
 */
export function SharedSessionDialog(props: {
  link: string;
  projects: ProjectRow[] | undefined;
  /** The project in view, when it is listed. */
  current?: string;
  onOpened: (id: string) => void;
  onCancel: () => void;
}) {
  const call = useCall();
  const toast = useToast();
  const [pasted, setPasted] = useState(props.link);
  const [picked, setPicked] = useState<string>();
  const [goal, setGoal] = useState('');
  const [applyDiff, setApplyDiff] = useState(false);
  /** The project the person agreed to start on, though the share is of another one. */
  const [agreed, setAgreed] = useState<string>();
  const [starting, setStarting] = useState(false);
  const [refused, setRefused] = useState<string>();
  const link = pasted.trim();
  const { shared, error, reading, asks, host, agree } = useSharedSummary(link);
  const usable = props.projects?.filter((entry) => entry.exists) ?? [];
  const project =
    picked ??
    [shared?.project, props.current].find((name) => usable.some((entry) => entry.name === name)) ??
    usable[0]?.name;
  const other = !!shared && !!project && shared.project !== project;
  const ready = !!shared && !!project && (!other || agreed === project) && !starting;
  const start = async () => {
    if (!ready || !project) return;
    setStarting(true);
    setRefused(undefined);
    const opened = await call('sessions.openShared', {
      project,
      link,
      host,
      goal,
      applyDiff: applyDiff && shared.patch,
      otherProject: other,
    });
    setStarting(false);
    if (!opened.ok) return setRefused(opened.error.message);
    const warning = warningOf(opened.data);
    if (warning) toast(warning.text, warning.tone);
    props.onOpened(opened.data.id);
  };
  return (
    <ActionDialog
      testId="shared-session-dialog"
      title="New session from a share"
      description="The new session reads another person's session. It asks before it acts, even where this project skips permissions."
      size="wide"
      submit={{
        label: starting ? 'Starting...' : 'Start session',
        testId: 'shared-session-start',
        disabled: !ready,
      }}
      onCancel={() => !starting && props.onCancel()}
      onSubmit={() => void start()}
    >
      <div className="grid gap-2">
        <Label htmlFor="shared-link">Share link</Label>
        <Input
          id="shared-link"
          data-testid="shared-link"
          placeholder="https://mesa-hq.pages.dev/s/..."
          autoComplete="off"
          spellCheck={false}
          value={pasted}
          disabled={starting}
          onChange={(event) => {
            setPasted(event.target.value);
            // Another share: what was agreed for the last one does not carry over.
            setAgreed(undefined);
            setApplyDiff(false);
            setRefused(undefined);
          }}
        />
        {reading && <Muted size="xs">Reading the share...</Muted>}
        {asks && (
          <div data-testid="shared-host" className="grid justify-items-start gap-2 text-sm">
            <p>
              This share is not in Mesa's store but in someone's own, at{' '}
              <span className="break-all font-mono text-xs">{asks}</span>. Mesa has asked nothing
              there yet. Read it only if you know whose it is.
            </p>
            <Button type="button" size="sm" variant="outline" onClick={agree}>
              Read it from there
            </Button>
          </div>
        )}
        {link && !reading && !shared && !asks && (
          <p role="alert" data-testid="shared-link-error" className="text-xs text-destructive">
            {error ?? 'That is not a whole Mesa share link.'}
          </p>
        )}
      </div>
      {shared && <SharedSummaryView shared={shared} />}
      <div className="grid gap-2">
        <Label htmlFor="shared-project">Project</Label>
        <ProjectField
          id="shared-project"
          projects={props.projects}
          value={project ?? ''}
          disabled={starting}
          onChange={(event) => {
            setPicked(event.target.value);
            setRefused(undefined);
          }}
        />
        {other && (
          <Label className="items-start font-normal">
            <Checkbox
              data-testid="shared-other-project"
              checked={agreed === project}
              disabled={starting}
              onCheckedChange={(on) => setAgreed(on === true ? project : undefined)}
            />
            This share is of a session on {shared.project ?? 'an unnamed project'}. Start on{' '}
            {project} anyway.
          </Label>
        )}
      </div>
      <div className="grid gap-2">
        <Label htmlFor="shared-goal">Goal</Label>
        <Textarea
          id="shared-goal"
          rows={3}
          placeholder="What this session does with it. Empty: it sums up the shared session and waits."
          value={goal}
          disabled={starting}
          onChange={(event) => setGoal(event.target.value)}
        />
      </div>
      {shared?.patch && (
        <Label className="items-start font-normal">
          <Checkbox
            data-testid="shared-apply-diff"
            checked={applyDiff}
            disabled={starting}
            onCheckedChange={(on) => setApplyDiff(on === true)}
          />
          Apply its changes in a new worktree, not committed
        </Label>
      )}
      {refused && (
        <p
          role="alert"
          data-testid="shared-refused"
          className="whitespace-pre-wrap break-words text-sm text-destructive"
        >
          {refused}
        </p>
      )}
    </ActionDialog>
  );
}
