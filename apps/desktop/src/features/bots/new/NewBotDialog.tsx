import type { BotSuggestion, ProjectRow } from '@mesa/core';
import { GENERAL_PROJECT } from '@mesa/core/browser';
import { useState } from 'react';
import { said } from '@/components/status/Toast';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { SchedulerStep } from '@/features/automations/scheduler/SchedulerStep';
import { useScheduler } from '@/features/automations/scheduler/useScheduler';
import { ModelField } from '@/features/models/ModelField';
import type { RunsWith } from '@/features/models/modelItems';
import { useDefaultAgent } from '@/features/models/useDefaultAgent';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { useAct } from '@/lib/calls/useAct';
import { useRun } from '@/lib/calls/useCommand';
import { BotDialogFrame } from '../BotDialogFrame';
import { TourNote } from '../tour/TourNote';
import { useBotsTourContext } from '../tour/useBotsTour';
import type { Bots } from '../useBots';
import { CompanyBotPanel } from './CompanyBotPanel';
import { CompanyBotsPanel } from './CompanyBotsPanel';
import { ScratchPanel } from './ScratchPanel';
import { SessionsPanel } from './SessionsPanel';
import { StartList } from './StartList';
import { ADVISOR, TemplatePanel } from './TemplatePanel';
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
  const run = useRun();
  const { act, acting } = useAct();
  const scheduler = useScheduler();
  const tour = useBotsTourContext();
  const guided = tour?.step === 'make';
  const bot = useNewBot({ ...props, guided: guided ? { connected: tour.connected } : undefined });
  const { choice, template, suggestion, project } = bot;
  const [runsWith, setRunsWith] = useState<RunsWith>({ agent: '', model: '' });
  const defaultAgent = useDefaultAgent(project);
  /** A look at the sessions: there is no bot to set up until one it found is opened. */
  const looks = choice?.kind === 'sessions';
  /** The company's: nothing of one is switched on here, and its file says what it runs on. */
  const company = choice?.kind === 'company' || !!bot.item;
  /** A rule switched on needs the scheduler, which Create installs first. */
  const installs = bot.on.length > 0 && scheduler.missing !== undefined;
  const close = () => bots.closeDialog();
  const cancel = () => {
    close();
    if (guided) tour?.end();
  };
  const leave = () => {
    close();
    if (guided) tour?.leave({ template: template?.id, project });
  };
  const create = () =>
    void act(async () => {
      if (!bot.ready) return undefined;
      if (installs && !(await scheduler.install())) return undefined;
      const goal = bot.goal.trim();
      const given = {
        name: bot.name,
        avatar: bot.chosenAvatar,
        project: project === GENERAL_PROJECT ? undefined : project,
        agent: runsWith.agent || undefined,
        model: runsWith.model || undefined,
      };
      const start = { ...given, goal, enable: bot.on, connectLater: bot.later };
      const { item, name } = bot;
      const seen = bot.company.look?.id;
      const made = item
        ? seen && (await run('library.install', { item, name, project: given.project, seen }))
        : suggestion
          ? await run('bots.accept', { ...start, id: suggestion.id })
          : template
            ? await run('bots.createFrom', { ...start, template: template.id })
            : await run('bots.create', { ...given, goal });
      if (!made) {
        // The library's text may have changed since it was read.
        if (item) bot.company.again();
        return undefined;
      }
      // The template makes an advisor advise its project; another choice is set after.
      if (template?.id === ADVISOR && bot.advises !== 'this')
        await run('bots.set', { name: made.name, change: [['advises', bot.advises]] });
      await bots.refresh();
      close();
      tour?.made(made.name);
      void bots.openChat(made.name);
      return undefined;
    });
  const dismiss = ({ id, template }: BotSuggestion) =>
    void act(async () => {
      if (!(await run('bots.dismiss', { id }))) return undefined;
      bot.choose({ kind: 'sessions' });
      await bot.look.refresh();
      return said(`Dismissed ${template.name}. It stays away for 90 days.`, {});
    });
  return (
    <BotDialogFrame
      testId="new-bot-dialog"
      title="New bot"
      description="Makes a named agent that keeps one chat and its own memory."
      onCancel={cancel}
      onSubmit={create}
      left={<StartList bot={bot} />}
      footer={
        looks ? undefined : (
          <>
            <Muted size="xs" className="w-full">
              Its chat runs in this project. Its workers can start in any project.
            </Muted>
            <div className="-mx-2 w-[calc(100%+1rem)]">
              <ProjectField
                projects={props.projects}
                general
                value={project}
                onChange={bot.setProject}
              />
              {!company && (
                <ModelField
                  label="Agent"
                  agents="bot"
                  // An advisor gets another agent than its authors'.
                  {...(template?.id === ADVISOR
                    ? { unset: 'Mesa picks the agent and the model' }
                    : { defaultAgent })}
                  value={runsWith}
                  onChange={setRunsWith}
                />
              )}
            </div>
            <Button type="button" variant="ghost" className="ml-auto" onClick={cancel}>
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
      {!looks && !company && <SchedulerStep scheduler={scheduler} className="mb-5" />}
      {template ? (
        <TemplatePanel
          bot={bot}
          bots={bots}
          start={{ template, suggestion }}
          onDismiss={dismiss}
          onLeave={leave}
          projects={(props.projects ?? []).map(({ name }) => name)}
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
        <Muted>Reading the templates...</Muted>
      )}
    </BotDialogFrame>
  );
}
