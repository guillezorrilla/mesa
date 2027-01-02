import type { BotApp } from '@mesa/core';

const FROM: Record<BotApp['servers'][number]['from'], string> = {
  connector: 'Connector of your account',
  user: 'Your MCP server',
  local: 'Your MCP server in this project',
  project: "The project's MCP server",
  plugin: 'From a plugin',
};

/** A name that is only an id, as a connector set up without one has. */
const BARE_ID = /^(?:[a-z]+_)*(?:[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}|[0-9a-f]{16,})$/i;
const unnamed = ({ name }: BotApp) => BARE_ID.test(name);

/** What an app is called, and where the agent has it from. */
export const appName = (app: BotApp) => (unnamed(app) ? 'App with no name' : app.name);
export function appFrom(app: BotApp) {
  const from = app.servers[0]?.from;
  const where = from ? FROM[from] : 'Not set up now';
  return unnamed(app) ? `${where}, known only by its id ${app.name}` : where;
}

/** Whether the switch of `app` can be used: one that cannot be turned off may still be turned on. */
export const canSwitch = ({ fixed, on }: BotApp) => !fixed || !on;

const GROUPS: readonly (readonly [string, (app: BotApp) => boolean])[] = [
  ['Signed in', ({ signedIn }) => signedIn === true],
  ['Needs sign-in', ({ signedIn }) => signedIn === false],
  ['Connectors', ({ servers }) => servers[0]?.from === 'connector'],
  ['Your own servers', ({ servers }) => servers.length > 0],
  ['Not set up now', () => true],
];

/** The apps under what the person would look for them by; each in the first group that has it. */
export const appGroups = (apps: readonly BotApp[]) =>
  GROUPS.map(
    ([name, has], at) =>
      [
        name,
        apps.filter((app) => has(app) && !GROUPS.slice(0, at).some(([, had]) => had(app))),
      ] as const,
  ).filter(([, held]) => held.length > 0);
