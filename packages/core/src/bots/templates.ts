import type { AutomationRule } from '../automations/schema.js';
import type { Bot, BotMode } from './bots.js';

// What `mesa bots templates` and `mesa bots suggest` print (ADR-0039), as the app reads it:
// rust/mesa-core/src/bots/templates/ and suggest/.

/** A rule a template comes with, as a sentence: `says` when it runs, `note` what it then does. */
export type BotTemplateRule = {
  name: string;
  says: string;
  note: string;
  when: 'cron' | 'file' | 'state' | 'pr' | 'ticket';
  /** A look at its goals, not the work it is for. */
  checkIn: boolean;
  schedule?: string;
  /** Its work, but off until the person turns it on. */
  optional?: boolean;
  monitor?: AutomationRule['monitor'];
};

/** What a template's bot needs to work, and whether the project has it. */
export type BotNeed = {
  need: 'forge' | 'tracker' | 'slack';
  label: string;
  ready: boolean;
  views?: string[];
  why?: string;
  fix?: string;
  /** The source to connect, when that is the fix. */
  connect?: string;
};

/** A bot to start from. */
export type BotTemplate = {
  id: string;
  group: string;
  name: string;
  pitch: string;
  purpose: string;
  does: string[];
  goals: { text: string }[];
  rules: BotTemplateRule[];
  needs: BotNeed[];
  skills: string[];
  /** It works on no one project, so its chat starts in General. */
  general?: boolean;
  /** What it reads with the agent's own connectors, which Mesa cannot check. */
  connectors?: string[];
  permissionMode: BotMode;
  advisorMode?: Bot['advisorMode'];
  avatar?: string;
  /** It is for seeing how the other bots stand, which the person lets it or not. */
  overview?: true;
  source: 'shipped' | 'profile' | 'sessions';
  /** Whether the project has everything it needs. */
  available: boolean;
};

export type BotTemplates = { templates: BotTemplate[]; broken: { file: string; why: string }[] };

/** A bot suggested from sessions the person started, as the template it is made from. */
export type BotSuggestion = {
  id: string;
  /** When the first of its sessions started. */
  since: string;
  project: string | null;
  sessions: { id: string; title: string }[];
  template: BotTemplate;
};

/** What a look at the sessions reads and costs, and the suggestions that wait for an answer. */
export type BotSuggestions = {
  sessions: number;
  days: number;
  enough: boolean;
  /** Why there is too little to read. */
  message?: string;
  estimatedCostUsd: number | null;
  suggestions: BotSuggestion[];
};
