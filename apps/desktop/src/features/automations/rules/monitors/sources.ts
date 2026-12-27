import type { AutomationRule } from '@mesa/core';
import { MONITOR_CHANNEL, type MonitorSource } from '@mesa/core/browser';

export type Monitor = NonNullable<AutomationRule['monitor']>;

export function sourcesReady(rows: MonitorSource[]) {
  return rows.length > 0 && rows.every((row) => !row.channel || MONITOR_CHANNEL.test(row.channel));
}

export function sourceHint(source: string) {
  switch (source) {
    case 'Jenkins':
      return 'Use your existing Jenkins MCP connection or enable it for the agent with read access to jobs and logs.';
    case 'Bitrise':
      return 'Give the agent read access to builds, workflows and test results.';
    case 'Sentry':
      return 'Sign in to Sentry in the agent’s MCP settings and grant access to the project.';
    case 'GCP':
      return 'For unattended checks, use an approved workload identity or read Cloud Monitoring alerts through Slack below.';
    case 'Slack':
      return 'The agent needs Slack search access to this channel, including app messages.';
    case 'Webhook':
      return 'A trusted relay must write event IDs to a project file. Choose the file in the timing step.';
    default:
      return 'Connect the tool to your agent or give it read access through an existing command or MCP server.';
  }
}

export function targetHint(source: string) {
  switch (source) {
    case 'Jenkins':
      return 'Folder or job, e.g. mobile/main';
    case 'Bitrise':
      return 'App, branch or workflow';
    case 'Sentry':
      return 'Organization, project or environment';
    case 'GCP':
      return 'Project, service or alert policy';
    case 'Local logs':
      return 'Path or log query';
    default:
      return 'Project, service or query';
  }
}

export const responses: Record<Monitor['response'], string> = {
  investigate: 'Investigate and explain in Home',
  report: 'Report changes in Home',
  ticket: 'Investigate and create a ticket',
  pr: 'Investigate, test a fix and open a draft PR',
};
