import { availableParallelism } from 'node:os';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';
import { reactCompiler } from './apps/desktop/reactCompiler.ts';

const core = (file: string) => fileURLToPath(new URL(`packages/core/src/${file}`, import.meta.url));

export default defineConfig({
  plugins: [reactCompiler()],
  // Tests run before build in `pnpm verify`, so resolve core from source. Most specific first.
  resolve: {
    alias: [
      { find: '@mesa/core/testing', replacement: core('testing/index.ts') },
      { find: '@mesa/core/browser', replacement: core('browser.ts') },
      { find: '@mesa/core/phone', replacement: core('phone/protocol/index.ts') },
      { find: '@mesa/core', replacement: core('index.ts') },
      // monaco-vim's own build names Monaco's files by their old paths.
      { find: /^monaco-editor\/esm\/vs\//, replacement: 'monaco-editor/' },
      {
        find: 'monaco-vim',
        replacement: fileURLToPath(
          new URL('apps/desktop/node_modules/monaco-vim/dist/index.mjs', import.meta.url),
        ),
      },
      // The app's `@/` imports (shadcn/ui's components), its src.
      { find: /^@\//, replacement: fileURLToPath(new URL('apps/desktop/src/', import.meta.url)) },
    ],
  },
  test: {
    // Monaco imports its CSS, which only Vite reads.
    server: { deps: { inline: ['monaco-editor', 'monaco-vim'] } },
    // Not a WebKit one, for which Monaco writes to a clipboard the test DOM does not have.
    environmentOptions: {
      happyDOM: {
        settings: {
          navigator: {
            userAgent:
              'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36',
          },
        },
      },
    },
    // Local-time frontmatter (Obsidian's Date & Time) is golden-tested, so every machine runs in UTC.
    env: { TZ: 'UTC' },
    // Tests and vitest leave their temp files in TMPDIR; these remove them when a file and a run end.
    setupFiles: ['vitest.setup.ts'],
    globalSetup: ['vitest.global-setup.ts'],
    // CLI and worktree tests spawn many git processes; five seconds flakes under desktop load.
    testTimeout: 15000,
    // One worker per core starves the git and tmux processes those tests spawn on a many-core Mac
    // (#598); CI's runners have fewer cores, so they keep vitest's default (cores - 1).
    maxWorkers: Math.max(1, Math.min(availableParallelism() - 1, 4)),
    projects: [
      {
        extends: true,
        test: {
          name: 'unix',
          include: [
            'packages/*/src/**/*.test.ts',
            'apps/broker/src/**/*.test.ts',
            'apps/mobile/src/**/*.test.ts',
            'apps/desktop/src/**/*.test.ts',
            'apps/desktop/src/**/*.test.tsx',
            'scripts/**/*.test.ts',
          ],
        },
      },
    ],
  },
});
