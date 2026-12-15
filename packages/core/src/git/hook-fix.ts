import type { AgentHandoff } from './agent-handoff.js';

export type GitFix = { passed: true } | ({ passed: false } & AgentHandoff);
