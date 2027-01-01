import type { Agent } from '../agents/names.js';

// What `mesa bots apps` prints (rust/mesa-core/src/bots/apps.rs).

/** An app of a bot's agent: each connector and MCP server that goes by its name. */
export type BotApp = {
  name: string;
  on: boolean;
  /** None when the agent's own files do not say. */
  signedIn: boolean | null;
  /** None when the agent no longer has it. */
  servers: { name: string; from: 'connector' | 'user' | 'local' | 'project' | 'plugin' }[];
};

export type BotApps = {
  bot: string;
  agent: Agent;
  apps: BotApp[];
  /** Why none can be turned off for this agent. */
  noSwitch: string | null;
  /** Why some may be missing: a file of the agent did not read. */
  problem: string | null;
  /** The sessions that keep what they started with until they stop. */
  waiting: string[];
};
