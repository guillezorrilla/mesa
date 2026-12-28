import type { AutomationRule, AutomationRun, AutomationStatus, ListedAutomation } from '@mesa/core';
import { command, commandWith } from '../spec';

export const automationsCommands = {
  'automations.status': command<AutomationStatus>('automations', 'status'),
  'automations.install': command<AutomationStatus>('automations', 'install'),
  'automations.uninstall': command<AutomationStatus>('automations', 'uninstall'),
  'automations.approve': commandWith<{ id: string }, AutomationRun>(({ id }) => [
    'automations',
    'approve',
    '--',
    id,
  ]),
  'automations.cancel': commandWith<{ id: string }, AutomationRun>(({ id }) => [
    'automations',
    'cancel',
    '--',
    id,
  ]),
  'automations.plan': commandWith<
    { name: string },
    { rule: AutomationRule } & (
      | { reason: string }
      | { revision: string; ask: boolean; target: string | null }
    )
  >(({ name }) => ['automations', 'plan', '--', name]),
  'automations.run': commandWith<{ name: string; revision: string; yes: boolean }, { id: string }>(
    ({ name, revision, yes }) => [
      'automations',
      'run',
      '--revision',
      revision,
      ...(yes ? ['--yes'] : []),
      '--',
      name,
    ],
  ),
  'automations.list': command<ListedAutomation[]>('automations', 'list'),
  'automations.add': commandWith<{ rule: AutomationRule }, AutomationRule>(({ rule }) => [
    'automations',
    'add',
    '--',
    JSON.stringify(rule),
  ]),
  'automations.edit': commandWith<{ name: string; rule: AutomationRule }, AutomationRule>(
    ({ name, rule }) => ['automations', 'edit', '--', name, JSON.stringify(rule)],
  ),
  'automations.remove': commandWith<{ name: string }, AutomationRule>(({ name }) => [
    'automations',
    'remove',
    '--',
    name,
  ]),
  'automations.enable': commandWith<{ name: string }, AutomationRule>(({ name }) => [
    'automations',
    'enable',
    '--',
    name,
  ]),
  'automations.disable': commandWith<{ name: string }, AutomationRule>(({ name }) => [
    'automations',
    'disable',
    '--',
    name,
  ]),
};
