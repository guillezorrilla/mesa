import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { claudeTranscripts } from '../agents/claude/paths.js';
import type { Env } from '../lib/process.js';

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
