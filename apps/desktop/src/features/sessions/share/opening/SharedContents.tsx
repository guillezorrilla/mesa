import type { ProjectRow, SharedSessionSummary } from '@mesa/core';
import { agentLabel, counted, GENERAL_PROJECT, projectLabel } from '@mesa/core/browser';
import { Bot, CopyPlus, Folder, MessagesSquare, ShieldCheck, Users } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { ErrorLine } from '@/components/status/ErrorLine';
import { useToast, warningOf } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { Switch } from '@/components/ui/switch';
import { HooksUpdateButton } from '@/features/hooks/HooksUpdateButton';
import { codexReviewMessage, useUpdateHooks } from '@/features/hooks/useUpdateHooks';
import { useCall, useCommandWhen } from '@/lib/calls/useCommand';
import { ProjectField } from '../../fields/ProjectField';
import { ShareFact } from '../ShareFact';
import { SharedFiles } from './SharedFiles';
import { SharedWithoutProject, type WithoutProject } from './SharedWithoutProject';

/** Why a shared session does not start while the agent's hooks are not ready. */
const NOT_TOLD = 'The agent would not know that this session is shared.';

/** What another person's session can do here, said in every state that shows one. */
const SHARED_NOTE = (
  <>
    <ShieldCheck aria-hidden className="size-4 shrink-0 self-start text-state-idle" />
    <span>
      Someone else's session.
      <br />
      The agent asks before it acts.
    </span>
  </>
);

/**
 * A share that opened: what it holds, whether its changes go into the person's code, and where the
 * session continues. Its words are another person's, so they show as plain text only.
 */
export function SharedContents(props: {
  shared: SharedSessionSummary;
  link: string;
  host?: string;
  projects: ProjectRow[] | undefined;
  /** Its repository, to clone once the person confirms it. */
  onGet: (url: string) => void;
  onOpened: (id: string) => void;
  onCancel: () => void;
}) {
  const { shared, projects } = props;
  const call = useCall();
  const toast = useToast();
  const own = shared.matches[0];
  const url = shared.repository ? `https://${shared.repository}` : undefined;
  const [changing, setChanging] = useState(false);
  const [picked, setPicked] = useState<string>();
  const [choice, setChoice] = useState<WithoutProject>(url ? 'get' : 'none');
  const [applyDiff, setApplyDiff] = useState(false);
  const [starting, setStarting] = useState(false);
  const [refused, setRefused] = useState<string>();
  const [hooksOff, setHooksOff] = useState(false);
  const hooks = useCommandWhen(hooksOff, 'hooks.status');
  const updateHooks = useUpdateHooks();
  const project = own ? (picked ?? own) : choice === 'none' ? GENERAL_PROJECT : picked;
  const here = !!project && shared.matches.includes(project);
  const misfits = here && project === own ? shared.misfits : [];
  const unfit = here && project === own ? shared.unfit : null;
  const fits = here && !misfits.length && !unfit;
  const name = shared.project ?? 'The shared project';
  const getting = !own && choice === 'get';
  const start = async () => {
    if (starting) return;
    if (getting) return url && props.onGet(url);
    if (!project) return;
    setStarting(true);
    setRefused(undefined);
    setHooksOff(false);
    const opened = await call('sessions.openShared', {
      project,
      link: props.link,
      host: props.host,
      applyDiff: applyDiff && fits,
      withoutCode: !here,
    });
    setStarting(false);
    if (!opened.ok) {
      // What refused may be the changes: the next press goes on without them.
      setApplyDiff(false);
      const { reason, why } = (opened.error.details ?? {}) as Record<string, unknown>;
      setHooksOff(reason === 'hooks_install');
      if (reason === 'hooks_install') return setRefused(`${NOT_TOLD} Install Mesa's hooks first.`);
      return setRefused(reason === 'hooks' ? `${NOT_TOLD} ${why}.` : opened.error.message);
    }
    const warning = warningOf(opened.data);
    if (warning) toast(warning.text, warning.tone);
    props.onOpened(opened.data.id);
  };
  const installHooks = async () => {
    setStarting(true);
    const updated = await updateHooks();
    setStarting(false);
    if (!updated) return;
    setHooksOff(false);
    setRefused(updated.codexReview && codexReviewMessage(updated.codexReview).text);
  };
  const changes = (): ReactNode => {
    if (!here) return `They go only into ${name}, where they were made.`;
    if (misfits.length)
      return (
        <span className="text-state-waiting">
          They do not fit: {counted(misfits.length, 'file')} {misfits.length === 1 ? 'is' : 'are'}{' '}
          different in your {project}. Continue without them; the agent can still read them.
        </span>
      );
    if (unfit)
      return (
        <span className="text-state-waiting">
          They cannot be added: {unfit}. Continue without them; the agent can still read them.
        </span>
      );
    return `In a separate copy of ${project}, not committed. Your own files stay as they are.`;
  };
  return (
    <ActionDialog
      testId="shared-session-dialog"
      title={
        <span className="line-clamp-2 break-words pr-4 leading-snug">
          {shared.title ?? 'A shared session'}
        </span>
      }
      description={
        <>
          Another person shared this session with you.
          <span className="mt-2 flex flex-wrap gap-x-4 gap-y-1" data-testid="shared-meta">
            <Meta icon={Folder}>{shared.project ?? 'No project named'}</Meta>
            <Meta icon={Bot}>{shared.agent ? agentLabel(shared.agent) : 'Unknown agent'}</Meta>
            <Meta icon={MessagesSquare}>
              {counted(shared.turns, 'turn')}
              {shared.older && ', older ones not shared'}
            </Meta>
          </span>
        </>
      }
      size="medium"
      note={SHARED_NOTE}
      submit={{
        label: starting ? 'Opening...' : getting ? 'Get the project' : 'Continue',
        testId: 'shared-session-start',
        disabled: starting || (!getting && !project),
      }}
      onCancel={() => !starting && props.onCancel()}
      onSubmit={() => void start()}
    >
      <ul className="min-w-0 divide-y rounded-lg border bg-card" data-testid="shared-holds">
        {shared.crewCount ? (
          <ShareFact
            icon={Users}
            title={counted(shared.crewCount, 'crew session')}
            detail="Crew conversations and reports come along as context. Only the coordinator's changes can be applied."
          />
        ) : null}
        <SharedFiles files={shared.files} misfits={misfits} />
        {own && shared.patch && (
          <ShareFact
            top
            icon={CopyPlus}
            tone={applyDiff && fits ? 'good' : undefined}
            title="Add these changes to my code"
            detail={changes()}
            control={
              <Switch
                aria-label="Add these changes to my code"
                data-testid="shared-apply-diff"
                checked={applyDiff && fits}
                disabled={starting || !fits}
                onCheckedChange={setApplyDiff}
              />
            }
          />
        )}
        {own && project && (
          <ShareFact
            top
            icon={Folder}
            title={`Continue in ${projectLabel(project)}`}
            detail={
              here || !shared.files.length ? (
                'This session comes along as context. Nothing is sent: you type first.'
              ) : (
                <span className="text-state-waiting">
                  The {counted(shared.files.length, 'file')} are not in it, so the agent cannot
                  open, run or change them. Nothing is sent: you type first.
                </span>
              )
            }
            control={
              changing ? undefined : (
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  data-testid="shared-change"
                  disabled={starting}
                  onClick={() => setChanging(true)}
                >
                  Change
                </Button>
              )
            }
          >
            {changing && (
              <div className="mt-2">
                <ProjectField
                  id="shared-project"
                  label="Project to continue in"
                  framed
                  general
                  projects={projects}
                  value={project}
                  disabled={starting}
                  onChange={(name) => {
                    setPicked(name);
                    setRefused(undefined);
                  }}
                />
              </div>
            )}
          </ShareFact>
        )}
      </ul>
      {!own && (
        <SharedWithoutProject
          name={name}
          url={url}
          files={shared.files.length}
          projects={projects}
          choice={choice}
          picked={picked}
          disabled={starting}
          onChoose={(next) => {
            setChoice(next);
            setRefused(undefined);
          }}
          onPick={setPicked}
        />
      )}
      {refused && (
        <ErrorLine data-testid="shared-refused" className="whitespace-pre-wrap">
          {refused}
        </ErrorLine>
      )}
      {refused && hooksOff && (
        <HooksUpdateButton needed={hooks.data?.needsUpdate} onUpdated={() => setRefused(undefined)}>
          <Button
            type="button"
            size="sm"
            variant="outline"
            className="justify-self-start"
            data-testid="shared-install-hooks"
            disabled={starting || hooks.busy || !!hooks.error || !hooks.data}
            onClick={() => void installHooks()}
          >
            Install hooks
          </Button>
        </HooksUpdateButton>
      )}
    </ActionDialog>
  );
}

function Meta(props: { icon: typeof Folder; children: ReactNode }) {
  const Icon = props.icon;
  return (
    <span className="flex min-w-0 items-center gap-1.5">
      <Icon aria-hidden className="size-3.5 shrink-0" />
      <span className="min-w-0 break-words">{props.children}</span>
    </span>
  );
}
