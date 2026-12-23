import {
  AGENT_LABELS,
  AGENT_NAMES,
  type Agent,
  KEEP_AWAKE_LABELS,
  KEEP_AWAKE_MODES,
} from '@mesa/core/browser';
import {
  BookMarked,
  Bot,
  CircleDollarSign,
  Coffee,
  EyeOff,
  GraduationCap,
  Hourglass,
  MessageSquare,
  Moon,
  RotateCw,
  ScrollText,
  ShieldCheck,
  SquareTerminal,
} from 'lucide-react';
import { SegmentedControl } from '@/components/controls/SegmentedControl';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { usePlace } from '@/lib/place/usePlace';
import { ChoiceField } from '../controls/ChoiceField';
import { ToggleField } from '../controls/ToggleField';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';
import { useSettings } from '../useSettings';
import { AutoNameRow } from './AutoNameRow';
import { ReviewVoiceRow } from './ReviewVoiceRow';

/** Chat is the agent run under Mesa (Structured view), as a session's own switch has it. */
const VIEWS = [
  ['terminal', 'Terminal'],
  ['structured', 'Chat'],
] as const;

/** The idle times a session may sleep after, in minutes; 0 is off (#897). */
const SLEEP_AFTER = [
  ['0', 'Off'],
  ['30', 'After 30 min'],
  ['120', 'After 2 h'],
  ['480', 'After 8 h'],
] as const;

/** How long a worker that reported stays awake before it sleeps. */
const WORKER_SLEEP = [
  ['0', 'Off'],
  ['1', 'After 1 min'],
  ['5', 'After 5 min'],
  ['30', 'After 30 min'],
] as const;

/** How long a child's finished turn waits for it to stay idle before its parent hears (#1004). */
const REPORT_HOLD = [
  ['0', 'Off'],
  ['60', '1 min'],
  ['120', '2 min'],
  ['300', '5 min'],
] as const;

/**
 * What a new session starts with, how long a child's finished turn is held, when a finished one
 * sleeps, whether its output is kept, whether Claude's status line shows its cost, whether its
 * agent gets the agent guidelines, when the Mac stays awake, the review voice, and saved prompts.
 */
export function SessionSettingsPanel(props: { onSavedPrompts: () => void }) {
  const { config, save, company } = useSettings();
  const { machine } = usePlace();
  const allowed = company?.value('agents.allowed') as readonly Agent[] | undefined;
  // The one in use stays listed, so the field says what it is.
  const agents = AGENT_NAMES.filter(
    (agent) => !allowed || allowed.includes(agent) || agent === config.defaultAgent,
  );
  return (
    <>
      <SettingSection
        id="defaults"
        title="Defaults"
        description="The agent and the view new sessions start with"
        group="Session defaults"
        groupIcon={SquareTerminal}
      >
        <SettingRow
          title="Default Coding Agent"
          description="Pre-selected for new sessions and automated session starters"
          htmlFor="default-agent"
          keywords="model claude codex antigravity"
          control={
            <ChoiceField
              id="default-agent"
              path="defaultAgent"
              value={config.defaultAgent}
              options={agents.map((agent) => [agent, AGENT_LABELS[agent]] as const)}
            />
          }
        />
        <SettingRow
          icon={MessageSquare}
          title="New sessions open in"
          description="Sessions open as Chat or in their own Terminal. Each session can switch at any time."
          keywords="default view mode chat terminal structured"
          control={
            <SegmentedControl
              label="New sessions open in"
              value={config.terminal.sessionView === 'terminal' ? 'terminal' : 'structured'}
              options={VIEWS}
              onChange={(view) => save('terminal.sessionView', view)}
            />
          }
        />
        <SettingRow
          icon={Bot}
          title="Bots open in"
          description="For a bot's own chat and the sessions it starts, from its next one on."
          keywords="default view mode chat terminal bot"
          control={
            <SegmentedControl
              label="Bots open in"
              value={config.sessions.botView}
              options={VIEWS}
              onChange={(view) => save('sessions.botView', view)}
            />
          }
        />
        <Muted size="xs" className="rounded-lg border bg-card/40 px-4 py-3">
          Agent-owned behavior such as models and reasoning stays in each agent's native
          configuration. Mesa starts the agent you pick and never translates permissions between
          agents.
        </Muted>
      </SettingSection>
      <SettingSection id="names" title="Names" description="What a session is called in the lists">
        <AutoNameRow />
      </SettingSection>
      <SettingSection
        id="logs"
        title="Session logs"
        description="What Mesa keeps of each session's terminal"
      >
        <SettingRow
          icon={ScrollText}
          title="Keep output logs"
          description="Record each new session's terminal output in the profile, so its log can be read back later."
          htmlFor="sessions-log"
          control={
            <ToggleField id="sessions-log" path="sessions.log" checked={config.sessions.log} />
          }
        />
      </SettingSection>
      <SettingSection
        id="sleep"
        title="Sleep"
        description="Free the memory of sessions you are done with for now"
      >
        <SettingRow
          icon={Moon}
          title="Sleep finished sessions"
          description="A session you have read, that is not shown and has no child running, quits its agent after this long idle. Opening it, sending to it, or a child report or PR event for it, wakes it in the same session."
          htmlFor="sessions-sleep-after"
          keywords="hibernate memory idle sleep wake"
          control={
            <ChoiceField
              id="sessions-sleep-after"
              path="sessions.sleepAfterMinutes"
              value={String(config.sessions.sleepAfterMinutes ?? 0)}
              options={SLEEP_AFTER}
              toValue={Number}
            />
          }
        />
        <SettingRow
          icon={Bot}
          title="Sleep finished workers"
          description="A worker that reported done or failed quits its agent after this long idle, read or not. One shown, with a child running or an open question stays awake; Keep awake on its card exempts it."
          htmlFor="sessions-worker-sleep"
          keywords="hibernate memory idle sleep wake worker crew"
          control={
            <ChoiceField
              id="sessions-worker-sleep"
              path="sessions.workerSleepMinutes"
              value={String(config.sessions.workerSleepMinutes ?? 5)}
              options={WORKER_SLEEP}
              toValue={Number}
            />
          }
        />
      </SettingSection>
      <SettingSection
        id="child-reports"
        title="Child reports"
        description="When a worker's news reaches the session that started it"
      >
        <SettingRow
          icon={Hourglass}
          title="Hold child reports"
          description="A worker's finished turn reaches its parent only once the worker has stayed idle this long, so a worker mid-way through many turns wakes its parent once, with its siblings' reports. A done report waits only while another worker works, 2 minutes at most. Questions, failed and blocked reports go out at once."
          htmlFor="sessions-report-hold"
          keywords="child report worker parent wake batch hold delay"
          control={
            <ChoiceField
              id="sessions-report-hold"
              path="sessions.reportHoldSeconds"
              value={String(config.sessions.reportHoldSeconds ?? 120)}
              options={REPORT_HOLD}
              toValue={Number}
            />
          }
        />
        <SettingRow
          icon={ShieldCheck}
          title="Let coordinators allow their workers' permission prompts"
          description="A coordinator may allow its own worker's prompt once, with a reason, when the guardrail allows what it runs. You give up being the only one who allows a prompt: you still see it with Allow and Deny, the first answer wins, and the Inbox keeps each allow for you to review. A project's mesa.yaml coordinatorAllows: false keeps it off there."
          htmlFor="sessions-coordinator-allows"
          keywords="worker coordinator crew permission prompt allow approve"
          control={
            <ToggleField
              id="sessions-coordinator-allows"
              path="sessions.coordinatorAllows"
              checked={config.sessions.coordinatorAllows}
            />
          }
        />
      </SettingSection>
      <SettingSection
        id="usage-limits"
        title="Usage limits"
        description="What Mesa does when a session stops on its agent's plan limit"
      >
        <SettingRow
          icon={RotateCw}
          title="Continue after a limit resets"
          description='A session whose turn ended on a usage limit is told "Continue." once, after the limit resets, if it is still idle and you have not typed into it since. Off, its card still shows when the limit resets.'
          htmlFor="sessions-continue-after-limit"
          keywords="usage limit rate reset continue resume overnight plan"
          control={
            <ToggleField
              id="sessions-continue-after-limit"
              path="sessions.continueAfterLimit"
              checked={config.sessions.continueAfterLimit}
            />
          }
        />
      </SettingSection>
      <SettingSection
        id="status-line"
        title="Status line"
        description="What Claude Code shows under its prompt in Mesa sessions"
      >
        <SettingRow
          icon={CircleDollarSign}
          title="Show session cost"
          description="End Claude's status line with the session's estimated cost, after your own status line. Applies to Claude sessions started or resumed from now on."
          htmlFor="sessions-status-line-cost"
          keywords="statusline cost usage price claude"
          control={
            <ToggleField
              id="sessions-status-line-cost"
              path="sessions.statusLineCost"
              checked={config.sessions.statusLineCost}
            />
          }
        />
      </SettingSection>
      <SettingSection
        id="logs"
        title="Logs"
        description="The output of a project's local servers beside its sessions, and Google Cloud logs in the sidebar"
      >
        <SettingRow
          icon={ScrollText}
          title="Logs panel"
          description="Show the Logs button on sessions with a project: running Docker containers, server sessions and IntelliJ log files. A project can override it in Settings > Projects."
          htmlFor="logs-panel"
          keywords="logs docker server intellij panel errors"
          control={<ToggleField id="logs-panel" path="logs.panel" checked={config.logs.panel} />}
        />
        <SettingRow
          icon={EyeOff}
          title="Mask emails and IPs for Ask"
          description="Replace emails and IP addresses in the log entries Ask sends to the model."
          htmlFor="logs-mask"
          keywords="logs ask mask privacy email ip personal data"
          control={<ToggleField id="logs-mask" path="logs.mask" checked={config.logs.mask} />}
        />
      </SettingSection>
      <SettingSection
        id="guidelines"
        title="Guidelines"
        description="Habits Mesa teaches the agents in its sessions"
      >
        <SettingRow
          icon={GraduationCap}
          title="Agent guidelines"
          description="Give every project the agent-guidelines skill, learned from real sessions: ask only what is yours to decide, leave your machine as it was, verify the way you run things. Applies to sessions started or resumed from now on."
          htmlFor="sessions-guidelines"
          keywords="skill habits rules behaviour behavior agent-guidelines"
          control={
            <ToggleField
              id="sessions-guidelines"
              path="sessions.guidelines"
              checked={config.sessions.guidelines}
            />
          }
        />
      </SettingSection>
      {/* A machine's sessions go on while the Mac sleeps. */}
      {!machine && (
        <SettingSection
          id="keep-awake"
          title="Sleep"
          description="Whether the Mac may idle-sleep while the app is open"
        >
          <SettingRow
            icon={Coffee}
            title="Keep the Mac awake"
            description="Stop the Mac from idle-sleeping, always or while any session is working, so a long turn does not stall. Only while the app is open; the display can still sleep."
            htmlFor="sessions-keep-awake"
            keywords="sleep caffeinate awake power idle"
            control={
              <ChoiceField
                id="sessions-keep-awake"
                path="sessions.keepAwake"
                value={config.sessions.keepAwake}
                options={KEEP_AWAKE_MODES.map((mode) => [mode, KEEP_AWAKE_LABELS[mode]] as const)}
              />
            }
          />
        </SettingSection>
      )}
      <SettingSection
        id="reviews"
        title="PR reviews"
        description="How review sessions write on a pull request"
      >
        <ReviewVoiceRow />
      </SettingSection>
      <SettingSection
        id="saved-prompts"
        title="Saved Prompts"
        description="Manage reusable prompts"
      >
        <SettingRow
          icon={BookMarked}
          title="Saved prompts library"
          description="Manage reusable prompts that can be inserted into any session."
          control={
            <Button size="sm" variant="secondary" onClick={props.onSavedPrompts}>
              Manage
            </Button>
          }
        />
      </SettingSection>
    </>
  );
}
