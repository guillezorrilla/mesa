import { execFileSync } from 'node:child_process';
import { testEnv } from './env.js';

/** git in `dir`, as a person would type it, its output trimmed. */
export const testGit = (dir: string, ...args: string[]) =>
  execFileSync('git', ['-C', dir, '-c', 'user.name=t', '-c', 'user.email=t@example.com', ...args], {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
    env: testEnv,
  }).trim();
