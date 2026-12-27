import type { AutomationRule } from '@mesa/core';

export type Monitor = NonNullable<AutomationRule['monitor']>;
export const sources: Record<Monitor['source'], { hint: string; example: string }> = {
  Bitrise: {
    hint: 'Use the Bitrise MCP server with read access to builds and logs. Include the app, branch and expected workflows.',
    example:
      'Check the scheduled iOS and Android E2E steps on develop. Flag failed or missing runs.',
  },
  Jenkins: {
    hint: 'Already connected? Keep your Jenkins MCP server and name the job or folder above. Otherwise enable Jenkins in the agent’s MCP settings and grant read access to builds and logs.',
    example:
      'Watch failed jobs in mobile/main and compare the first failed stage with the last green build.',
  },
  Sentry: {
    hint: 'Sign in to Sentry in the agent’s MCP settings. Name the organization, project and environment to check.',
    example: 'Investigate new and regressed issues in the production checkout service.',
  },
  GCP: {
    hint: 'For direct access, sign in through Cloud logs and check access to Monitoring. For unattended checks use an approved workload identity or read alerts from Slack below.',
    example:
      'Check production incidents for the orders service. Compare error spikes with recent deployments.',
  },
  Slack: {
    hint: 'Use an agent connection that can search channel history, including bot posts. Mesa’s Slack mentions alone cannot read alerts.',
    example: 'Check #builds for new failed release messages.',
  },
  Webhook: {
    hint: 'Use a trusted local relay to verify incoming webhooks and write each event ID to a project file. Mesa watches for changes. No public endpoint is opened.',
    example: 'Check new failures in the connected deployment dashboard whenever the relay signals.',
  },
  Other: {
    hint: 'Choose a server or name a tool the agent can already use. Describe the account, service and failures to look for.',
    example: 'Read production alerts from the connected monitoring service.',
  },
};

export const responses: Record<Monitor['response'], string> = {
  investigate: 'Investigate and explain in Home',
  report: 'Report changes in Home',
  ticket: 'Investigate and create a ticket',
  pr: 'Investigate, test a fix and open a draft PR',
};
