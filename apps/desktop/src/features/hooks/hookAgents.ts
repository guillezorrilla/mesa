import type { HooksStatus } from '@mesa/core';
import { AGENT_LABELS, AGENT_NAMES } from '@mesa/core/browser';

/** Claude's file is the top level of hooks.status. */
export const hookAgents = (status: HooksStatus) =>
  AGENT_NAMES.map((agent) => {
    const file = agent === 'claude' ? status : status[agent];
    return { agent, label: AGENT_LABELS[agent], file, current: file.installed && !file.stale };
  });

export const hooksReady = (status: HooksStatus | undefined) =>
  !!status && !status.needsUpdate && hookAgents(status).every(({ current }) => current);

/** Only the events whose commands are missing or out of date, regardless of Codex trust. */
export function hookChanges(status: HooksStatus) {
  const facts: [string, string][] = [];
  for (const { label, file, current } of hookAgents(status)) {
    if (current) continue;
    const events = Object.entries(file.events)
      .filter(([, on]) => !on)
      .map(([event]) => event);
    facts.push([
      label,
      file.stale ? events.join(', ') || 'Outdated hooks' : 'Install missing hooks',
    ]);
  }
  if (!status.codex.rules) facts.push(['Codex rules', "Update Mesa's command rules"]);
  if (status.antigravityMounts.left) facts.push(['Antigravity', "Remove Mesa's old MCP entries"]);
  return facts;
}
