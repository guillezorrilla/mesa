import type { BotMode, ProjectRow } from '@mesa/core';
import { AGENT_LABELS, GENERAL_PROJECT } from '@mesa/core/browser';
import { Minus, Plus } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/IconButton';
import { SegmentedControl } from '@/components/SegmentedControl';
import { Input } from '@/components/ui/input';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { AdvisesField } from '../advisor/AdvisesField';
import { AdvisorField } from '../advisor/AdvisorField';
import { botLabel, botName } from '../botName';
import { ModelFields } from './ModelFields';
import { MODES } from './modes';
import { SettingLine, WidenWarning } from './SettingLine';
import { SkillsField } from './SkillsField';
import type { BotDraft } from './useBotChange';

const Group = (props: { title: string; children: ReactNode }) => (
  <section aria-label={props.title} className="space-y-4">
    <h3 className="font-semibold text-sm">{props.title}</h3>
    {props.children}
  </section>
);

/** What a wider mode lets `bot` do: the warning's title and text. */
const widened = (bot: string, mode: BotMode): [string, string] => {
  switch (mode) {
    case 'read':
      return [
        `${bot} will answer without asking you`,
        'It reads your projects and answers whoever you let ask it, in Slack too, without your yes to each answer. It cannot change files or run programs.',
      ];
    case 'edits':
      return [
        `${bot} and its workers will edit files without asking you`,
        'They still ask before they run a command.',
      ];
    default:
      return [
        `${bot} and its workers will stop asking you`,
        "They can edit files, run commands and push to their own branches in any of your projects. The agent's own review can still stop a step.",
      ];
  }
};

/** Edit bot's settings, each with what it waits for and, when it widens the bot, its warning. */
export function BotSettings(props: {
  draft: BotDraft;
  projects: readonly ProjectRow[] | undefined;
  /** The bots that can advise this one, by name. */
  advisors: readonly string[];
  /** It is an advisor, which advises projects by itself. */
  advisor: boolean;
  agreed: boolean;
  onAgree: (agreed: boolean) => void;
}) {
  const { draft } = props;
  const { words, edit } = draft;
  const agent = words.agent === 'codex' ? 'codex' : 'claude';
  const label = botLabel(botName(words.name));
  const waits = (...keys: string[]) =>
    draft.checked?.changes.some(
      ({ key, applies }) => keys.includes(key) && applies === 'next-session',
    );
  const widens = (key: string) => draft.checked?.widens.includes(key);
  /** Two warnings share one yes. */
  const warning = (title: string, text: string) => (
    <WidenWarning bot={label} title={title} agreed={props.agreed} onAgree={props.onAgree}>
      {text}
    </WidenWarning>
  );
  const atOnce = Number(words.maxWorkers);
  return (
    <div className="space-y-7">
      <Group title="Runs with">
        <SettingLine
          label="Project"
          htmlFor="bot-project"
          hint="Where its chat runs. Its workers can start in any project."
          waits={waits('project')}
          control={
            <div className="w-70">
              <ProjectField
                id="bot-project"
                projects={props.projects ? [...props.projects] : undefined}
                general
                value={words.project || GENERAL_PROJECT}
                onChange={({ target }) =>
                  edit({ project: target.value === GENERAL_PROJECT ? '' : target.value })
                }
              />
            </div>
          }
        />
        <SettingLine
          label="Agent"
          htmlFor="bot-agent"
          waits={waits('agent')}
          control={
            <div className="w-70">
              <NativeSelect
                id="bot-agent"
                value={agent}
                // The models and efforts are the agent's own.
                onChange={({ target }) =>
                  edit({
                    agent: target.value,
                    model: '',
                    effort: '',
                    workerModel: '',
                    workerEffort: '',
                  })
                }
              >
                {(['claude', 'codex'] as const).map((name) => (
                  <NativeSelectOption key={name} value={name}>
                    {AGENT_LABELS[name]}
                  </NativeSelectOption>
                ))}
              </NativeSelect>
            </div>
          }
        />
        <SettingLine
          label="Model and effort"
          waits={waits('model', 'effort')}
          control={
            <ModelFields
              of="Model"
              agent={agent}
              model={words.model}
              effort={words.effort}
              onModel={(model) => edit({ model })}
              onEffort={(effort) => edit({ effort })}
            />
          }
        />
        <SettingLine
          label="Permission mode"
          hint={MODES.find(([mode]) => mode === words.permissionMode)?.[2]}
          waits={waits('permissionMode')}
          control={
            <SegmentedControl
              label="Permission mode"
              options={MODES.map(([mode, name]) => [mode, name] as const)}
              value={words.permissionMode as BotMode}
              onChange={(permissionMode) => edit({ permissionMode })}
            />
          }
        >
          {widens('permissionMode') && warning(...widened(label, words.permissionMode as BotMode))}
        </SettingLine>
      </Group>
      <Group title="Its workers">
        <SettingLine
          label="Model and effort"
          waits={waits('workerModel', 'workerEffort')}
          control={
            <ModelFields
              of="Worker model"
              agent={agent}
              model={words.workerModel}
              effort={words.workerEffort}
              onModel={(workerModel) => edit({ workerModel })}
              onEffort={(workerEffort) => edit({ workerEffort })}
            />
          }
        />
        <SettingLine
          label="How many at once"
          waits={waits('maxWorkers')}
          control={
            // biome-ignore lint/a11y/useSemanticElements: a fieldset has a frame and a legend of its own.
            <div
              role="group"
              aria-label="How many at once"
              className="flex h-9 items-center rounded-md border"
            >
              <IconButton
                label="Fewer workers"
                icon={Minus}
                disabled={atOnce === 0}
                onClick={() => edit({ maxWorkers: String(atOnce - 1) })}
              />
              <output className="min-w-16 text-center text-sm tabular-nums">
                {atOnce || 'No limit'}
              </output>
              <IconButton
                label="More workers"
                icon={Plus}
                disabled={atOnce >= 100}
                onClick={() => edit({ maxWorkers: String(atOnce + 1) })}
              />
            </div>
          }
        >
          {widens('maxWorkers') &&
            warning(
              `${label} may run more workers at once`,
              'Each is an agent of its own, at work in any of your projects and counted in your usage.',
            )}
        </SettingLine>
      </Group>
      <Group title="Work and limits">
        <SettingLine
          label="Weekly budget"
          htmlFor="bot-budget"
          hint="In dollars, estimated. Past it, its Heartbeat and check-ins stop. 0 is no budget."
          waits={waits('budgetUsdPerWeek')}
          control={
            <Input
              id="bot-budget"
              type="number"
              min={0}
              step="any"
              className="w-36"
              value={words.budgetUsdPerWeek}
              onChange={({ target }) => edit({ budgetUsdPerWeek: target.value })}
            />
          }
        />
        <SettingLine
          label="Skills"
          waits={waits('skills')}
          control={
            <SkillsField
              skills={words.skills.split(',').filter(Boolean)}
              onChange={(skills) => edit({ skills: skills.join(',') })}
            />
          }
        />
        <SettingLine
          label="Branch prefix"
          htmlFor="bot-branch-prefix"
          hint={`Its branch is ${words.branchPrefix}${botName(words.name)}`}
          waits={waits('branchPrefix')}
          control={
            <Input
              id="bot-branch-prefix"
              className="w-36"
              value={words.branchPrefix}
              onChange={({ target }) => edit({ branchPrefix: target.value })}
            />
          }
        />
        {props.advisors.length > 0 && (
          <SettingLine
            label="Advisor"
            htmlFor="bot-advisor"
            hint={
              words.advisor && words.advisorChecks !== 'pull-request' && agent === 'codex'
                ? `It answers the questions of ${label} and its workers first. Mesa asks Codex for its plan, and cannot hold it.`
                : `It answers the questions of ${label} and its workers first, and checks their work before it reaches you`
            }
            control={
              <AdvisorField
                id="bot-advisor"
                advisors={props.advisors}
                others={[['', 'Nobody']]}
                value={words.advisor}
                checks={words.advisorChecks}
                onAdvisor={(advisor) =>
                  edit(advisor ? { advisor } : { advisor, advisorChecks: '' })
                }
                onChecks={(advisorChecks) => edit({ advisorChecks })}
              />
            }
          />
        )}
        {props.advisor && (
          <SettingLine
            label="Advises"
            htmlFor="bot-advises"
            hint="It answers the questions of these projects' sessions and checks their plans and pull requests. A project's own advisor comes first."
            control={
              <AdvisesField
                id="bot-advises"
                value={words.advises}
                project={words.project || undefined}
                projects={(props.projects ?? []).map(({ name }) => name)}
                onChange={(advises) => edit({ advises })}
              />
            }
          />
        )}
        <SettingLine
          label="Show in the Sessions list"
          htmlFor="bot-show-in-sessions"
          hint="Its sessions also appear under their project"
          waits={waits('showInSessions')}
          control={
            <Switch
              id="bot-show-in-sessions"
              checked={words.showInSessions === 'true'}
              onCheckedChange={(on) => edit({ showInSessions: String(on) })}
            />
          }
        />
      </Group>
    </div>
  );
}
