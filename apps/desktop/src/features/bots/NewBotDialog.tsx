import type { BotSuggestion, ProjectRow } from '@mesa/core';
import { AGENT_LABELS, GENERAL_PROJECT, startChoices } from '@mesa/core/browser';
import { Bot } from 'lucide-react';
import { useState } from 'react';
import { Muted } from '@/components/Muted';
import { said } from '@/components/Toast';
import { Button } from '@/components/ui/button';
import {
  NativeSelect,
  NativeSelectOptGroup,
  NativeSelectOption,
} from '@/components/ui/native-select';
import { SchedulerStep } from '@/features/automations/SchedulerStep';
import { useScheduler } from '@/features/automations/useScheduler';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { AgentMark } from '@/features/usage/AgentLabel';
import { useAct } from '@/lib/useAct';
import { useRun } from '@/lib/useCommand';
import { BotDialogFrame } from './BotDialogFrame';
import { ScratchPanel } from './new/ScratchPanel';
import { SessionsPanel } from './new/SessionsPanel';
import { StartList } from './new/StartList';
import { ADVISOR, TemplatePanel } from './new/TemplatePanel';
import { useNewBot } from './new/useNewBot';
import { TourNote } from './tour/TourNote';
import { useBotsTourContext } from './tour/useBotsTour';
import type { Bots } from './useBots';

/** The agent and the model a new bot runs with, as one choice, `claude opus`, by agent. */
const RUNS_WITH = (['claude', 'codex'] as const).map((agent) => ({
  label: AGENT_LABELS[agent],
  choices: [
    [agent, `${AGENT_LABELS[agent]} default`] as const,
    ...startChoices(agent).models.map(({ id, label }) => [`${agent} ${id}`, label] as const),
  ],
}));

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
  const [runsWith, setRunsWith] = useState('');
  /** A look at the sessions: there is no bot to set up until one it found is opened. */
  const looks = choice?.kind === 'sessions';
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
      const [agent, model] = runsWith.split(' ');
      const goal = bot.goal.trim();
      const given = {
        name: bot.name,
        avatar: bot.chosenAvatar,
        project: project === GENERAL_PROJECT ? undefined : project,
        agent: agent || undefined,
        model,
      };
      const start = { ...given, goal, enable: bot.on, connectLater: bot.later };
      const made = suggestion
        ? await run('bots.accept', { ...start, id: suggestion.id })
        : template
          ? await run('bots.createFrom', { ...start, template: template.id })
          : await run('bots.create', { ...given, goal });
      if (!made) return undefined;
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
            <div className="grid w-full grid-cols-2 gap-2">
              <ProjectField
                projects={props.projects ? [...props.projects] : undefined}
                general
                aria-label="Project"
                value={project}
                onChange={(event) => bot.setProject(event.target.value)}
              />
              <NativeSelect
                aria-label="Agent and model"
                value={runsWith}
                icon={(value) =>
                  value ? <AgentMark agent={value.split(' ')[0] ?? ''} /> : <Bot />
                }
                onChange={(event) => setRunsWith(event.target.value)}
              >
                <NativeSelectOption value="">Default agent</NativeSelectOption>
                {RUNS_WITH.map(({ label, choices }) => (
                  <NativeSelectOptGroup key={label} label={label}>
                    {choices.map(([value, name]) => (
                      <NativeSelectOption key={value} value={value}>
                        {name}
                      </NativeSelectOption>
                    ))}
                  </NativeSelectOptGroup>
                ))}
              </NativeSelect>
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
      {!looks && <SchedulerStep scheduler={scheduler} className="mb-5" />}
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
      ) : looks ? (
        <SessionsPanel bot={bot} />
      ) : (
        <Muted>Reading the templates...</Muted>
      )}
    </BotDialogFrame>
  );
}
