import { expect, test } from 'vitest';
import { GcpLogsSchema } from './gcp-config.js';
import { NO_ORGANIZATION, type ProjectRow, projectRows } from './project-rows.js';

test('project rows: pinned first, No organization, then each organization with its folders nested; a filter opens what matches', async () => {
  const projects = [
    { id: 'quay-ops-7', name: 'Quay ops' },
    { id: 'tide-tables-123', name: 'Tide tables', parent: 'organizations/11' },
    { id: 'tide-web-9', name: 'Tide web', parent: 'folders/22' },
    ...Array.from({ length: 21 }, (_, i) => ({
      id: `lab-${i}`,
      name: `Lab ${i}`,
      parent: 'folders/44',
    })),
    { id: 'lost-1', name: 'Lost', parent: 'organizations/99' },
  ];
  const groups = {
    'organizations/11': { name: 'Harbour Co' },
    'folders/22': { name: 'Web', parent: 'folders/33' },
    'folders/33': { name: 'Products', parent: 'organizations/11' },
    'folders/44': { name: 'Sandbox', parent: 'organizations/11' },
  };
  const line = (row: ProjectRow) =>
    `${'  '.repeat(row.depth)}${row.kind === 'group' ? `[${row.open ? '-' : '+'}] ${row.name} ${row.count}` : row.id}`;
  const all = projectRows(projects, groups, { pinned: ['tide-tables-123'] }).map(line);
  expect(all).toEqual([
    'tide-tables-123',
    '[-] No organization 1',
    '  quay-ops-7',
    '[-] Harbour Co 23',
    '  [-] Products 1',
    '    [-] Web 1',
    '      tide-web-9',
    '  [+] Sandbox 21',
    '  tide-tables-123',
    '[-] Organization 99 1',
    '  lost-1',
  ]);
  expect(
    projectRows(projects, groups, { toggled: new Set(['folders/44', 'organizations/99']) })
      .map(line)
      .filter((l) => l.includes('Sandbox') || l.includes('lab-0') || l.includes('99')),
  ).toEqual(['  [-] Sandbox 21', '    lab-0', '[+] Organization 99 1']);
  expect(
    projectRows(projects, groups, { term: 'web', pinned: ['tide-tables-123'] }).map(line),
  ).toEqual(['[-] Harbour Co 1', '  [-] Products 1', '    [-] Web 1', '      tide-web-9']);
  expect(projectRows(projects, groups, { org: NO_ORGANIZATION }).map(line)).toEqual([
    '[-] No organization 1',
    '  quay-ops-7',
  ]);
  // A group's name matches all it holds.
  expect(
    projectRows(projects, groups, { term: 'sandbox' }).filter((r) => r.kind === 'project'),
  ).toHaveLength(21);
});

test('logs.gcp is strict: a list of projects, envs optional, a domain-scoped id passes, a malformed one fails', () => {
  expect(GcpLogsSchema.parse({ projects: ['harbour.example:tide-tables-123'] })).toEqual({
    projects: ['harbour.example:tide-tables-123'],
    envs: {},
  });
  for (const bad of [
    { projects: [] },
    { projects: ['Tide Tables'] },
    { project: 'tide-tables-123' },
    { projects: ['tide-tables-123'], service: 'labels; rm -rf' },
    { projects: ['tide-tables-123'], envs: { 'be ta': 'x' } },
  ])
    expect(GcpLogsSchema.safeParse(bad).success).toBe(false);
});
