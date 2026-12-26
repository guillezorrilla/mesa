import process from 'node:process';
import { fileURLToPath } from 'node:url';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';
import { reactCompiler } from './reactCompiler.ts';

const host = process.env.TAURI_DEV_HOST;

// Tauri expects a fixed port and handles Rust errors itself, so Vite must not clear the screen.
export default defineConfig({
  plugins: [react(), reactCompiler(), tailwindcss()],
  // shadcn/ui's components import from `@/`, the app's src.
  resolve: {
    alias: [
      { find: '@', replacement: fileURLToPath(new URL('./src', import.meta.url)) },
      // monaco-vim's own build names Monaco's files by their old paths, and its browser one is UMD.
      { find: /^monaco-editor\/esm\/vs\//, replacement: 'monaco-editor/' },
      {
        find: 'monaco-vim',
        replacement: fileURLToPath(
          new URL('./node_modules/monaco-vim/dist/index.mjs', import.meta.url),
        ),
      },
    ],
  },
  worker: { format: 'es' },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
    watch: { ignored: ['**/src-tauri/**'] },
  },
});
