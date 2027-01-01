import type { Bot, BotMode, ProjectRow } from '@mesa/core';
import { AGENT_LABELS, AGENT_NAMES, DEFAULT_AGENT, GENERAL_PROJECT } from '@mesa/core/browser';
import { Minus, Plus } from 'lucide-react';
import type { ReactNode } from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Input } from '@/components/ui/input';
import { Switch } from '@/components/ui/switch';
import { useDefaultAgent } from '@/features/models/useDefaultAgent';
import { ProjectField } from '@/features/sessions/fields/ProjectField';
import { AdvisesField } from '../advisor/AdvisesField';
import { AdvisorField } from '../advisor/AdvisorField';
import { AdvisorModeField } from '../advisor/AdvisorModeField';
import { botLabel, botName } from '../botName';
import { ModelFields } from './ModelFields';
import { MODES, widened } from './modes';
import { SettingLine, Waits, WidenWarning } from './SettingLine';
import { SkillsField } from './SkillsField';
import type { BotDraft } from './useBotChange';

const Group = (props: { title: string; children: ReactNode }) => (
  <section aria-label={props.title} className="space-y-4">
    <h3 className="font-semibold text-sm">{props.title}</h3>
    {props.children}
  </section>
);

/** Edit bot's settings, each with what it waits for and, when it widens the bot, its warning. */
export function BotSettings(props: {
  draft: BotDraft;
  projects: readonly ProjectRow[] | undefined;
  advisors: readonly Bot[];
  /** It is an advisor, which advises projects by itself. */
  advisor?: Bot;
  agreed: boolean;
  onAgree: (agreed: boolean) => void;
}) {
  const { draft } = props;
  const { words, edit } = draft;
  const defaultAgent = useDefaultAgent(words.project);
  const agent = AGENT_NAMES.find((name) => name === words.agent) ?? DEFAULT_AGENT;
  const mode = props.advisors.find(({ name }) => name === words.advisor)?.advisorMode;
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
                framed
                projects={props.projects}
                general
                value={words.project || GENERAL_PROJECT}
                onChange={(name) => edit({ project: name === GENERAL_PROJECT ? '' : name })}
              />
            </div>
          }
        />
        <SettingLine
          label="Agent, model and effort"
          htmlFor="bot-model"
          waits={waits('agent', 'model', 'effort')}
          control={
            <ModelFields
              id="bot-model"
              of="bot"
              agent={agent}
              defaultAgent={defaultAgent}
              model={words.model}
              effort={words.effort}
              onModel={({ agent: picked, model }) =>
                edit(
                  picked === agent
                    ? { model }
                    : // The models and efforts are the agent's own.
                      { agent: picked, model, effort: '', workerModel: '', workerEffort: '' },
                )
              }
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
          htmlFor="bot-worker-model"
          waits={waits('workerModel', 'workerEffort')}
          control={
            <ModelFields
              id="bot-worker-model"
              of="workers"
              agent={agent}
              model={words.workerModel}
              effort={words.workerEffort}
              onModel={({ model }) => edit({ workerModel: model })}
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
          hint="In dollars, estimated. Past it, its Heartbeat, check-ins, monitors and other scheduled rules stop. 0 is no budget."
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
              words.advisor &&
              mode !== 'questions' &&
              (mode || words.advisorChecks !== 'pull-request') &&
              agent !== 'claude'
                ? `It answers the questions of ${label} and its workers first. Mesa asks ${AGENT_LABELS[agent]} for its plan, and cannot hold it.`
                : `It answers the questions of ${label} and its workers first.`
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
        {words.advisorMode && (
          <div className="space-y-2">
            <AdvisorModeField
              mode={words.advisorMode}
              onChange={(advisorMode) => edit({ advisorMode })}
            />
            {waits('advisorMode') && <Waits />}
            {widens('advisorMode') &&
              warning(
                'Team lead can assign work',
                'The advisor can direct workers on authorized tasks in the projects it advises.',
              )}
          </div>
        )}
        {props.advisor?.advisorLines !== undefined && (
          <SettingLine
            label="Review limit"
            htmlFor="bot-advisor-lines"
            hint="How many changed lines it can sign off on its own."
            control={
              <Input
                id="bot-advisor-lines"
                type="number"
                required
                min={1}
                className="w-28"
                value={words.advisorLines}
                onChange={(e) => edit({ advisorLines: e.target.value })}
              />
            }
          />
        )}
        {props.advisor && (
          <AdvisesField
            id="bot-advises"
            mode={words.advisorMode || undefined}
            value={words.advises}
            project={words.project || undefined}
            projects={(props.projects ?? []).map(({ name }) => name)}
            onChange={(advises) => edit({ advises })}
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
