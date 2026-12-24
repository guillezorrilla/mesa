import type { SourceId } from '@mesa/core';
import { AGENT_LABELS, type Agent, PHONE_PUSH_LABELS, readableName } from '@mesa/core/browser';
import { listed } from '@/lib/text/listed';
import type { Company } from './company';

/** The rows a person is most likely to look for, in the words of their setting. */
const NAMES: Record<string, string> = {
  defaultAgent: 'Default agent',
  'agents.allowed': 'Agents you can start',
  'agents.claude.skipPermissions': 'Claude Code: skip permissions',
  'agents.codex.approvalPolicy': 'Codex: approval policy',
  'agents.codex.sandbox': 'Codex: sandbox',
  'agents.codex.bypass': 'Codex: bypass approvals and sandbox',
  'agents.antigravity.skipPermissions': 'Antigravity CLI: skip permissions',
  'agents.antigravity.mode': 'Antigravity CLI: mode',
  'agents.antigravity.sandbox': 'Antigravity CLI: sandbox',
  'broker.url': "Mesa's server",
  'sharing.enabled': 'Sharing',
  'sharing.audience': 'Sharing: who can open a link',
  'sharing.bucket': 'Sharing: where shares are kept',
  'sharing.store': 'Sharing: store',
  'sharing.companyKeys': 'Sharing: company keys',
  'update.channel': 'Updates',
  'update.check': 'Checking for updates',
  installs: 'Anonymous install count',
  'forges.enabled': 'Pull requests, through gh and twg',
  'headless.enabled': 'Agents Mesa starts by itself',
  'sessions.autoName': 'Naming sessions automatically',
  'tools.install': 'Installing tools',
  'library.enabled': 'Shared skills',
  'library.invitation': 'Shared skills: library',
  'library.profiles': 'Shared skills: profiles',
  'audit.sink': 'Activity record: where it goes',
  'audit.profiles': 'Activity record: profiles',
  'audit.projects': 'Activity record: projects',
  'audit.mac': "Activity record: this Mac's name",
  'bots.enabled': 'Bots',
  'slack.enabled': 'Slack',
  'logs.cloud': 'Logs from Google Cloud',
  'logs.gcp': 'Logs: Google Cloud projects',
  'logs.cloudTab': 'Logs: own tab',
  'logs.mask': 'Logs: hide emails and IP addresses from agents',
  'logs.prodAsk': 'Logs: production projects agents may read',
  'logs.askModel': 'Logs: model that answers',
  'logs.fixProjects': 'Logs: where a fix starts',
  'phone.pairing': 'Pairing a phone',
  'phone.push': 'Phone: notifications',
  'sources.allowed': 'Connections you can use',
  'run.permissionMode': 'Headless runs: permission mode',
  'run.allowedTools': 'Headless runs: allowed tools',
};

/** The names of `sources.allowed`: core's table of sources has their API clients, which the webview does not load. */
const SOURCES: Record<SourceId | 'web', string> = {
  atlassian: 'Atlassian',
  notion: 'Notion',
  clickup: 'ClickUp',
  linear: 'Linear',
  github: 'GitHub',
  web: 'Public web pages',
};

/** `sessions.sleepAfterMinutes` as "Sessions: sleep after minutes". */
function spelled(key: string) {
  const words = key.split('.').map((part) => part.replace(/([A-Z])/g, ' $1').toLowerCase());
  const text = [words[0], words.slice(1).join(' ')].filter(Boolean).join(': ');
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export const managedName = (key: string) => NAMES[key] ?? spelled(key);

const list = (items: readonly unknown[]) => listed.format(items.map(String));

/** The value of `key` in words; of an address or a key, only whose it is or that it is there. */
export function managedValue(company: Company, key: string): string {
  const value = company.value(key);
  if (key === 'sharing.audience') return `People at ${company.name}`;
  if (key === 'library.invitation') return `${company.title}'s library`;
  if (key === 'sharing.bucket') return `${company.title}'s storage`;
  if (key === 'sharing.store') return value === 'own' ? 'A bucket' : "Mesa's store";
  if (key === 'agents.allowed' || key === 'defaultAgent')
    return list([value].flat().map((agent) => AGENT_LABELS[agent as Agent]));
  if (key === 'sources.allowed')
    return list([value].flat().map((source) => SOURCES[source as SourceId | 'web']));
  if (key === 'phone.push') return PHONE_PUSH_LABELS[value as keyof typeof PHONE_PUSH_LABELS];
  if (key === 'run.permissionMode') return readableName(String(value));
  if (key === 'logs.gcp') return list((value as { projects: string[] }).projects);
  if (key === 'logs.fixProjects')
    return list([...new Set(Object.values(value as object))]) || 'None';
  if (key === 'update.channel') return value === 'beta' ? 'Beta' : 'Stable';
  if (typeof value === 'boolean') return value ? 'On' : 'Off';
  if (Array.isArray(value)) return value.length ? list(value) : 'None';
  if (typeof value === 'object') return 'Set';
  return String(value);
}

/** The company, the person and sign-in are shown apart. */
export const listedKeys = (managed: readonly string[]) =>
  managed.filter((key) => !key.startsWith('org.') && !key.startsWith('signIn.')).sort();
