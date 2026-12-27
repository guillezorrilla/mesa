import { MONITOR_NAME } from '@mesa/core/browser';
import {
  Activity,
  Bug,
  Cable,
  CirclePlay,
  type LucideIcon,
  MessagesSquare,
  Plus,
} from 'lucide-react';
import { useState } from 'react';
import { PickerField } from '@/components/controls/PickerField';

function group(heading: string, Icon: LucideIcon, names: string[]) {
  const icon = <Icon aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />;
  return {
    heading,
    items: names.map((value) => ({
      value,
      name: value === 'GCP' ? 'Google Cloud (GCP)' : value,
      icon,
    })),
  };
}

const tools = [
  group('Errors', Bug, ['Sentry', 'Bugsnag', 'Firebase Crashlytics', 'Rollbar']),
  group('Logs and infrastructure', Activity, [
    'GCP',
    'Amazon CloudWatch',
    'Azure Monitor',
    'Datadog',
    'Grafana',
    'New Relic',
    'Splunk',
    'Local logs',
  ]),
  group('Builds and tests', CirclePlay, [
    'Bitrise',
    'CircleCI',
    'GitHub Actions',
    'GitLab CI',
    'Jenkins',
  ]),
  group('Alerts', MessagesSquare, ['Slack', 'Microsoft Teams', 'PagerDuty']),
];

export function SourcePickerField({
  id,
  source,
  relay,
  onPick,
}: {
  id: string;
  source?: string;
  relay: boolean;
  onPick: (value: string) => void;
}) {
  const [query, search] = useState('');
  const groups = relay ? [...tools, group('Events', Cable, ['Webhook'])] : [...tools];
  const known = groups.flatMap((g) => g.items);
  const name = query.trim();
  const custom =
    name &&
    !known.some(
      (item) =>
        item.name.toLowerCase() === name.toLowerCase() ||
        item.value.toLowerCase() === name.toLowerCase(),
    );
  const webhook = !relay && name.toLowerCase() === 'webhook';
  const valid = MONITOR_NAME.test(name) && !webhook;
  if (custom && valid) groups.push(group('Use a custom source', Cable, [name]));
  return (
    <PickerField
      id={id}
      framed
      compact
      label={source ? 'Source' : 'Sources'}
      value={source ?? ''}
      shown={
        known.find((item) => item.value === source) ??
        (source
          ? { name: source, icon: <Cable aria-hidden className="size-3.5" /> }
          : { name: 'Add source', icon: <Plus aria-hidden className="size-3.5" /> })
      }
      groups={groups}
      placeholder="Search or type a tool name"
      onSearch={search}
      note={
        webhook
          ? 'Add a webhook in Schedule so you can choose a relay file.'
          : custom && !valid
            ? 'Use a tool name up to 80 characters. Leave out URLs and credentials.'
            : 'For a custom source, type its name and select it.'
      }
      onPick={onPick}
    />
  );
}
