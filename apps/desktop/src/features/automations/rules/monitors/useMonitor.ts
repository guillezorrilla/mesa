import type { AutomationRule } from '@mesa/core';
import { GENERAL_PROJECT, type MonitorSource, monitorSources } from '@mesa/core/browser';
import { useState } from 'react';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useCommandWhen, useRun } from '@/lib/calls/useCommand';
import { useScheduler } from '../../scheduler/useScheduler';
import type { Monitor } from './sources';

export type MonitorProps = {
  bot: string;
  project?: string;
  rule?: AutomationRule;
  timing?: boolean;
  onChanged: () => void;
  onClose: () => void;
};

export function useMonitor(props: MonitorProps) {
  const { rule, bot } = props;
  const [step, go] = useState(props.timing && rule ? 2 : 0);
  const [rows, setRows] = useState<MonitorSource[]>(() =>
    rule?.monitor ? monitorSources(rule.monitor) : [{ source: 'Bitrise' }],
  );
  const source = rows[0]?.source ?? '';
  const initial = rule?.cron ?? (source === 'Bitrise' ? '0 6 * * 1-5' : '*/15 * * * *');
  const [schedule, setSchedule] = useState<string>();
  const cron = schedule ?? initial;
  const relay = rows.some((row) => row.source === 'Webhook');
  const [project, setProject] = useState(rule?.project ?? props.project ?? GENERAL_PROJECT);
  const [name, setName] = useState(rule?.name);
  const [watch, setWatch] = useState(rule?.prompt ?? '');
  const [response, setResponse] = useState<Monitor['response']>(
    rule?.monitor?.response ?? 'investigate',
  );
  const [event, setEvent] = useState(rule?.when === 'file');
  const [permission, setPermission] = useState(rule?.guardrail);
  const detail = useCommand('bots.show', { name: bot });
  const home = detail.data?.home;
  const servers = useCommandWhen(!!home, 'chat.mcp', { session: home ?? '' });
  const projects = useCommand('projects.list');
  const scheduler = useScheduler();
  const run = useRun();
  const { act, acting } = useAct();
  const title = name ?? `${bot} ${source}`.slice(0, 80);
  const writes = response === 'ticket' || response === 'pr';
  const guardrail = permission ?? (writes ? 'ask' : 'allow');
  const enabled = rule?.enabled ?? true;
  const installs = enabled && scheduler.missing;
  const file = event || relay;
  const submit = (form: HTMLFormElement) => {
    if (step < 2) {
      go(step + 1);
      return;
    }
    const data = new FormData(form);
    const next: AutomationRule = {
      name: title.trim(),
      project,
      enabled,
      bot,
      run: 'ask',
      guardrail,
      prompt: watch.trim(),
      monitor:
        rows.length === 1 && rows[0] && !(rule?.monitor && 'sources' in rule.monitor)
          ? { ...rows[0], response }
          : { sources: rows, response },
      ...(file ? { when: 'file', file: String(data.get('file') ?? '') } : { when: 'cron', cron }),
    };
    void act(async () => {
      if (installs && !(await scheduler.install())) return undefined;
      const saved = rule
        ? await run('automations.edit', { name: rule.name, rule: next })
        : await run('automations.add', { rule: next });
      if (saved) {
        props.onChanged();
        props.onClose();
      }
      return undefined;
    });
  };
  return {
    step,
    go,
    schedule: { initial, value: cron, onChange: setSchedule },
    rows,
    setRows,
    relay,
    project,
    setProject,
    title,
    setName,
    watch,
    setWatch,
    response,
    chooseResponse: (value: Monitor['response']) => {
      setResponse(value);
      setPermission(undefined);
    },
    guardrail,
    setPermission,
    projects,
    detail,
    servers,
    scheduler,
    file,
    setEvent,
    installs,
    enabled,
    writes,
    submit,
    acting,
  };
}
