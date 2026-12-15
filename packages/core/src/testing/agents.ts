import { appendFileSync, mkdirSync, readFileSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { claudeTranscripts } from '../agents/claude/paths.js';
import { codexSessionIndex, codexSessions } from '../agents/codex/paths.js';
import type { LaunchDefaults } from '../agents/launch-flags.js';
import type { Env } from '../lib/process.js';
import { localDay } from '../lib/time.js';
import { tempDir } from './tmp.js';

/** Recorded Codex exec streams, with invented ids. */
export const codexResult = (name: 'success' | 'skill-stdin') =>
  readFileSync(
    join(import.meta.dirname, '../agents/codex/fixtures/results', `${name}.jsonl`),
    'utf8',
  );

/**
 * `claude -p --output-format json` results, as a run's output file holds them
 * (agents/claude/fixtures/results/), recorded from Claude Code 2.1.283, trimmed, their ids
 * invented: `success`, a real session-summary run on an invented repo, and `not-logged-in`, from
 * a HOME with no login.
 */
export const claudeResult = (name: 'success' | 'not-logged-in') =>
  readFileSync(
    fileURLToPath(new URL(`../agents/claude/fixtures/results/${name}.json`, import.meta.url)),
    'utf8',
  );

// The allow rules for Mesa's commands a Claude launch carries (agents/mesa-commands.ts), spelled
// out here so a test checks the real argv: the vault's reads, the Decision model's, the saves.
const MESA_RULES = [
  'Bash(mesa vault context:*)',
  'Bash(mesa vault search:*)',
  'Bash(mesa vault read:*)',
  'Bash(mesa vault goals:*)',
  'Bash(mesa decisions evaluate:*)',
  'Bash(mesa decisions advise:*)',
  'Bash(mesa vault save:*)',
];
/** Claude Code's on an interactive start, resume, or fork: one shell word. */
export const CLAUDE_MESA = `'--allowedTools=${MESA_RULES.join(',')}'`;
/** No launch defaults: every agent on its native config, as a new profile has it. */
export const NATIVE_LAUNCH: LaunchDefaults = { claude: {}, codex: {}, antigravity: {} };

/** A Codex thread's rollout as Codex writes it (agents/codex/fixtures/rollouts/tui.jsonl). */
const ROLLOUT = readFileSync(
  fileURLToPath(new URL('../agents/codex/fixtures/rollouts/tui.jsonl', import.meta.url)),
  'utf8',
);

/**
 * Codex's home in a temp folder: `env` puts it in the deps as `CODEX_HOME`, and `rollout` plants
 * a thread's rollout there, in its start's local-date folder, named as Codex names it, with the
 * fixture's lines under a first line naming `id`, `cwd`, and `startedAt`. `originator` is
 * `codex-tui` (an interactive codex) unless `codex_exec`; the file was last written at
 * `writtenAt`, else at `startedAt`; `lines` follow the fixture's. `name` names a thread in the
 * session index.
 */
export function codexWorld() {
  const home = tempDir('codex-');
  const rollout = (t: {
    id: string;
    cwd: string;
    startedAt: string;
    originator?: string;
    writtenAt?: string;
    lines?: object[];
  }) => {
    const start = new Date(t.startedAt);
    const time = start.toTimeString().slice(0, 8).replaceAll(':', '-');
    const dir = join(codexSessions(home), ...localDay(start).split('-'));
    const file = join(dir, `rollout-${localDay(start)}T${time}-${t.id}.jsonl`);
    const [meta = '', ...rest] = ROLLOUT.trimEnd().split('\n');
    const first = JSON.parse(meta);
    first.payload = {
      ...first.payload,
      session_id: t.id,
      id: t.id,
      cwd: t.cwd,
      timestamp: t.startedAt,
      originator: t.originator ?? 'codex-tui',
    };
    mkdirSync(dir, { recursive: true });
    const extra = (t.lines ?? []).map((line) => JSON.stringify(line));
    writeFileSync(file, [JSON.stringify(first), ...rest, ...extra].join('\n'));
    const written = new Date(t.writtenAt ?? t.startedAt);
    utimesSync(file, written, written);
    return file;
  };
  /** Names thread `id` as a rename in Codex does: a line appended to its session index. */
  const name = (id: string, threadName: string) =>
    appendFileSync(
      codexSessionIndex(home),
      `${JSON.stringify({ id, thread_name: threadName, updated_at: '2026-09-20T12:00:00.000Z' })}\n`,
    );
  return { home, env: { CODEX_HOME: home }, rollout, name };
}

/**
 * A Claude Code transcript on disk, as it writes one: conversation `id`, run in `cwd`, which it
 * names on a line after the first; `content` (text, or its lines as objects) in place of those
 * lines when given; under `env`'s
 * CLAUDE_CONFIG_DIR when it sets one. Its path.
 */
export function plantTranscript(
  home: string,
  id: string,
  cwd: string,
  content?: string | readonly object[],
  env: Env = {},
) {
  const folder = join(claudeTranscripts(home, env), cwd.replaceAll(/[^A-Za-z0-9]/g, '-'));
  mkdirSync(folder, { recursive: true });
  const lines = [
    { type: 'last-prompt', sessionId: id },
    { type: 'user', sessionId: id, cwd, message: { role: 'user', content: 'Remember lantern' } },
  ];
  const file = join(folder, `${id}.jsonl`);
  const text = typeof content === 'string' ? content : (content ?? lines);
  writeFileSync(
    file,
    typeof text === 'string' ? text : text.map((l) => JSON.stringify(l)).join('\n'),
  );
  return file;
}
