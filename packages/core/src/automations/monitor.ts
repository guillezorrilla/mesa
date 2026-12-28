import type { AutomationRule } from './schema.js';
import scopes from './statusScopes.json' with { type: 'json' };

// MCP plugin names may include a namespace, for example plugin:jenkins:jenkins.
export const MONITOR_SERVER = /^[A-Za-z0-9_.:-]{1,100}$/;

export const MONITOR_NAME = /^(?=.*[\p{L}\p{N}])[\p{L}\p{N} ._+()-]{1,80}$/u;
export const MONITOR_CHANNEL = /^#?[A-Za-z0-9_.-]{1,100}$/;

type Monitor = NonNullable<AutomationRule['monitor']>;
export type MonitorSource = Extract<Monitor, { sources: unknown }>['sources'][number];

export function monitorSources(monitor: Monitor): MonitorSource[] {
  if ('sources' in monitor) return monitor.sources;
  const { response: _response, ...source } = monitor;
  return [source];
}

const statusPatterns = new Map(
  Object.entries(scopes.paths).map(([source, pattern]) => [
    source,
    new RegExp(pattern.replaceAll('SEGMENT', scopes.segment)),
  ]),
);

export function validStatusScope({ source, scope, channel }: MonitorSource) {
  return !channel && !!scope && !!statusPatterns.get(source)?.test(scope);
}
