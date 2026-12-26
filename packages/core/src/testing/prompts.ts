import { appendFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { profilePaths } from '../profile/paths.js';

/** Logs a hook event for session `id`, as its agent's hook would, so a prompt reader sees it. */
export function plantHookEvent(
  home: string,
  hook: { session: string; agent: string; at: string; event: string; payload: object },
  profile = 'default',
) {
  const events = profilePaths(home, profile).events;
  mkdirSync(events, { recursive: true });
  const { session, ...rest } = hook;
  const line = { at: rest.at, agent: rest.agent, event: rest.event, mesaSessionId: session };
  appendFileSync(
    join(events, `${session}.jsonl`),
    `${JSON.stringify({ ...line, payload: rest.payload })}\n`,
  );
}
