import type { ProjectRow } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { useState } from 'react';
import { RetryAlert } from '@/components/status/RetryAlert';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { InstallFailure } from '@/features/automations/scheduler/SchedulerStep';
import { ModelField } from '@/features/models/ModelField';
import type { RunsWith } from '@/features/models/modelItems';
import { useDefaultAgent } from '@/features/models/useDefaultAgent';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { PlaceText } from '@/lib/place/PlaceText';
import { BotDialogFrame } from '../dialogs/BotDialogFrame';
import { TourNote } from '../tour/TourNote';
import { useBotsTourContext } from '../tour/useBotsTour';
import { useAgentBots } from '../useAgentBots';
import type { Bots } from '../useBots';
import { CompanyBotPanel } from './company/CompanyBotPanel';
import { CompanyBotsPanel } from './company/CompanyBotsPanel';
import { MoreProjects } from './MoreProjects';
import { ScratchPanel } from './ScratchPanel';
import { SessionsPanel } from './SessionsPanel';
import { StartList } from './StartList';
import { TemplatePanel } from './TemplatePanel';
import { useCreateBot } from './useCreateBot';
import { useNewBot } from './useNewBot';

/**
 * New bot: where to start from at the left, and the bot that gives at the right, already whole,
 * so there is no second dialog and Create bot is the only step.
 */
export function NewBotDialog(props: {
  bots: Bots;
  projects: readonly ProjectRow[] | undefined;
  /** The project in view, where its chat runs unless another is picked. */
  project?: string;
  /** The template it opens on. */
  template?: string;
}) {
  const { bots } = props;
  const tour = useBotsTourContext();
  const guided = tour?.step === 'make';
  const bot = useNewBot({ ...props, guided: guided ? { connected: tour.connected } : undefined });
  const { choice, template, suggestion, project } = bot;
  const [runsWith, setRunsWith] = useState<RunsWith>({ agent: '', model: '' });
  const defaultAgent = useDefaultAgent(project);
  const noRead = useAgentBots(runsWith.agent || defaultAgent)?.read.why;
  /** A look at the sessions: there is no bot to set up until one it found is opened. */
  const looks = choice?.kind === 'sessions';
  /** The company's: nothing of one is switched on here, and its file says what it runs on. */
  const company = choice?.kind === 'company' || !!bot.item;
  const { scheduler, installs, acting, create, dismiss } = useCreateBot(bots, bot, runsWith);
  const close = () => bots.closeDialog();
  const cancel = () => {
    close();
    if (guided) tour?.end();
  };
  const leave = () => {
    close();
    if (guided) tour?.leave({ template: template?.id, project });
  };
  return (
    <BotDialogFrame
      testId="new-bot-dialog"
      title="New bot"
      dirty={bot.dirty}
      panelKey={choice && ('id' in choice ? choice.id : choice.kind)}
      description="Makes a named agent that keeps one chat and its own memory."
      onCancel={cancel}
      onSubmit={create}
      left={
        <StartList
          bot={bot}
          onTeam={() =>
            bots.openDialog({
              kind: 'team',
              project: project === GENERAL_PROJECT ? undefined : project,
            })
          }
        />
      }
      footer={
        looks ? undefined : (
          <>
            {installs &&
              (scheduler.failed ? (
                <InstallFailure message={scheduler.failed} />
              ) : (
                <Muted size="xs" className="w-full">
                  <PlaceText>
                    To work by itself it needs Mesa's scheduler, one small background job on this
                    Mac, which this also installs.
                  </PlaceText>
                </Muted>
              ))}
            <Muted size="xs" className="w-full">
              {bot.advisor
                ? 'Chat in General or in a project. Choose the projects this bot advises above.'
                : bot.tickets
                  ? 'Choose where to chat with this bot. A saved view works in General too.'
                  : bot.others?.length
                    ? 'Its chat runs in this project.'
                    : project === GENERAL_PROJECT
                      ? 'Its chat runs in General, on no one project. Its workers can start in any project.'
                      : 'Its chat runs in this project. Its workers can start in any project.'}
            </Muted>
            <div className="-mx-2 grid w-[calc(100%+1rem)] min-w-0 gap-x-4 @lg:grid-cols-2">
              <ProjectField
                compact
                label={bot.advisor || bot.tickets ? 'Chat' : 'Project'}
                projects={props.projects}
                general
                value={project}
                onChange={bot.setProject}
              />
              {!company && (
                <ModelField
                  compact
                  label="Agent"
                  agents
                  // An advisor gets another agent than its authors'.
                  {...(bot.advisor
                    ? { unset: 'Mesa picks the agent and the model' }
                    : { defaultAgent })}
                  value={runsWith}
                  onChange={setRunsWith}
                />
              )}
            </div>
          </>
        )
      }
      buttons={
        looks
          ? undefined
          : (cancel) => (
              <>
                <Button type="button" variant="outline" className="ml-auto" onClick={cancel}>
                  Cancel
                </Button>
                <Button type="submit" data-testid="new-bot-create" disabled={acting || !bot.ready}>
                  {installs
                    ? scheduler.failed
                      ? 'Try again'
                      : guided
                        ? 'Install scheduler and continue'
                        : 'Install scheduler and create'
                    : guided
                      ? 'Continue'
                      : 'Create bot'}
                </Button>
              </>
            )
      }
    >
      {guided && !looks && (
        <TourNote step="make" title="Your first bot is filled in" className="mb-5">
          <Muted>
            {bot.later
              ? 'Connect what it needs below, then come back here. Or press Continue: it can chat now, and starts its work once that is connected.'
              : 'Press Continue to make it, or pick another on the left. You can change all of it later.'}
          </Muted>
        </TourNote>
      )}
      {bot.failure && choice?.kind === 'template' ? (
        <RetryAlert
          title="Could not check the template"
          message={bot.failure.message}
          onRetry={bot.retry}
        />
      ) : bot.reading ? (
        <Muted>Checking the template…</Muted>
      ) : template ? (
        <TemplatePanel
          bot={bot}
          bots={bots}
          start={{ template, suggestion }}
          onDismiss={dismiss}
          onLeave={leave}
          projects={(props.projects ?? []).map(({ name }) => name)}
          noRead={noRead}
        />
      ) : choice?.kind === 'scratch' ? (
        <ScratchPanel bot={bot} />
      ) : bot.item ? (
        <CompanyBotPanel bot={bot} />
      ) : company ? (
        <CompanyBotsPanel bot={bot} />
      ) : looks ? (
        <SessionsPanel bot={bot} />
      ) : (
        <Muted>Reading the templates…</Muted>
      )}
      {bot.others && !bot.reading && !bot.failure && (
        <div className="mt-6">
          <MoreProjects
            project={project}
            projects={(props.projects ?? []).map(({ name }) => name)}
            others={bot.others}
            onOthers={bot.setOthers}
          />
        </div>
      )}
    </BotDialogFrame>
  );
}
