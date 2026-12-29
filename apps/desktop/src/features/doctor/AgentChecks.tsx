import type { Agent, DoctorReport, HooksStatus } from '@mesa/core';
import {
  AGENT_EXECUTABLES,
  AGENT_LABELS,
  AGENT_NAMES,
  agentCapabilityReport,
} from '@mesa/core/browser';
import { ChevronRight, CircleCheck, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { MenuRow } from '@/components/controls/MenuRow';
import { AgentMark } from '@/components/figures/AgentMark';
import { FactList } from '@/components/lists/FactList';
import { cn } from '@/lib/utils';
import { InstallButton } from './InstallButton';

function hookWarning(agent: Agent, status: HooksStatus) {
  const file = agent === 'claude' ? status : status[agent];
  if (!file) return 'Hooks not checked';
  if (file.stale) return 'Hooks need update';
  if (!file.installed) return 'Hooks not installed';
  if (agent === 'codex') {
    if (status.codex.rules === false) return 'Rules missing';
    if (Object.keys(status.codex.events).some((event) => !status.codex.trusted[event]))
      return 'Review hook trust';
  }
  if (agent === 'antigravity') {
    if (status.antigravityMounts?.conflict) return 'MCP conflict';
    if (status.antigravityMounts?.left) return 'Old MCP entries';
  }
  return undefined;
}

export function AgentChecks({
  report,
  hooks,
  onInstalled,
}: {
  report: DoctorReport;
  hooks?: HooksStatus;
  onInstalled: () => Promise<void>;
}) {
  const [expanded, setExpanded] = useState<Agent>();
  const agents = agentCapabilityReport(report.checks);
  return (
    <div className="divide-y border-y">
      {AGENT_NAMES.map((agent) => {
        const row = agents[agent];
        const check = report.checks.find((c) => c.name === AGENT_EXECUTABLES[agent]);
        const file = agent === 'claude' ? hooks : hooks?.[agent];
        const issue = hooks ? hookWarning(agent, hooks) : undefined;
        const open = expanded === agent;
        const codex = agent === 'codex' && hooks?.codex;
        return (
          <div key={agent} data-testid="agent-capability">
            <MenuRow
              className="h-auto min-h-16 flex-wrap whitespace-normal py-3 text-left"
              aria-expanded={open}
              onClick={() => setExpanded(open ? undefined : agent)}
            >
              <AgentMark agent={agent} className="size-5!" />
              <span className="min-w-0 flex-1 sm:flex sm:items-center sm:gap-3">
                <span className="block font-medium sm:w-40">{AGENT_LABELS[agent]}</span>
                <span className="text-[13px] text-muted-foreground">
                  {row.installed ? (row.version ?? 'Version unknown') : 'Not installed'}
                </span>
              </span>
              {row.installed && hooks && (
                <span
                  className={cn(
                    'flex items-center gap-2 text-[13px] sm:w-44',
                    issue ? 'text-state-waiting font-medium' : 'text-muted-foreground',
                  )}
                >
                  {issue ? (
                    <TriangleAlert aria-hidden className="size-4" />
                  ) : (
                    <CircleCheck aria-hidden className="size-4 text-state-idle" />
                  )}
                  {issue ?? 'Hooks up to date'}
                </span>
              )}
              <ChevronRight
                aria-hidden
                className={cn('size-4 text-muted-foreground', open && 'rotate-90')}
              />
            </MenuRow>
            <div
              hidden={!open}
              className="space-y-2 bg-panel py-4 pl-10 pr-4 text-sm wrap-anywhere"
            >
              <FactList
                wide
                facts={[
                  [
                    'Tested',
                    row.verifiedVersion +
                      (row.installed && !row.matchesVerifiedVersion
                        ? ' (differs from installed version)'
                        : ''),
                  ],
                  ['Settings', file?.path],
                  ['Hooks', issue ?? (file ? 'Installed' : undefined)],
                  ['Details', !check?.ok && check?.hint],
                ]}
              />
              {codex && (
                <>
                  <div data-testid="codex-hooks-status">
                    {Object.entries(codex.events).map(([name, on]) => (
                      <p key={name}>
                        {name}:{' '}
                        {!on ? 'Not installed' : codex.trusted[name] ? 'Trusted' : 'Untrusted'}
                      </p>
                    ))}
                    <p>{codex.hint}</p>
                  </div>
                  <p data-testid="codex-rules-status">
                    Codex rules for Mesa's commands: {codex.rules ? 'Installed' : 'Not installed'}{' '}
                    in {codex.rulesPath}
                  </p>
                </>
              )}
              {agent === 'antigravity' && hooks?.antigravityMounts && (
                <p data-testid="antigravity-mcp-status">
                  Antigravity MCP entries:{' '}
                  {hooks.antigravityMounts.conflict
                    ? `Conflicting (${hooks.antigravityMounts.conflict})`
                    : hooks.antigravityMounts.left
                      ? "Mesa's old mesa-vault and mesa-decisions entries (install removes them)"
                      : 'None (sessions use the mesa CLI)'}{' '}
                  in {hooks.antigravityMounts.path}
                </p>
              )}
              {check?.install && <InstallButton name={check.name} onInstalled={onInstalled} />}
            </div>
          </div>
        );
      })}
    </div>
  );
}
