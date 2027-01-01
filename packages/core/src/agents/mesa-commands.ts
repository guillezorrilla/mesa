// How a session's agent reaches Mesa's vault and Decision model (ADR-0031): the `mesa` CLI, as
// the mesa-vault and mesa skills teach it, with no Mesa MCP server. Its calls are pre-approved
// where the agent takes rules: Claude Code's --allowedTools on every launch, and Codex's rules
// file, which `mesa hooks install` writes. The one owner of which commands those are.

/** The commands that only read: the vault's, and the Decision model's advice. */
const MESA_READS = [
  'mesa vault context',
  'mesa vault search',
  'mesa vault read',
  'mesa vault goals',
  'mesa decisions evaluate',
  'mesa decisions advise',
];
/** The commands that write a session's notes, which a read-only run refuses. */
const MESA_SAVES = ['mesa vault save'];
/** What a session says to Mesa as its work: to its parent, to its advisor, what a bot keeps, and its task. */
const MESA_WORK = [
  'mesa report',
  'mesa advisor ask',
  'mesa advisor plan',
  'mesa bots remember',
  'mesa bots items',
  'mesa bots checked',
  'mesa bots waits',
  'mesa tasks show',
];
/** Every Mesa command a session's agent runs unasked, as the app's Session details lists them. */
export const MESA_SESSION_COMMANDS = [...MESA_READS, ...MESA_SAVES, ...MESA_WORK];

/**
 * Codex's rules for them (`<CODEX_HOME>/rules/mesa.rules`): an allowed prefix runs without a
 * prompt and outside the sandbox, as the vault and the Decision log are outside the workspace.
 */
export const CODEX_MESA_RULES = `${MESA_SESSION_COMMANDS.map(
  (command) => `prefix_rule(pattern=${JSON.stringify(command.split(' '))}, decision="allow")`,
).join('\n')}\n`;
