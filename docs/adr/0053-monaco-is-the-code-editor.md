# ADR-0053: Monaco is the code editor, loaded with the first file

Status: accepted
Date: 2026-12-24

## Context

A file in Mesa opened in a plain text field, or in a CodeMirror one with Vim keys on (`VimEditor.tsx`), one file at a time. Issue #1338 asks for a real editor: colours, find and replace, go to line, a compare view, Vim keys, and tabs that keep their text, undo and cursor. Every screen that edits text (Files, beside a session, Skills, Instructions) then depends on the one chosen, and so do people's habits, so the choice is hard to reverse.

## Decision

- **Monaco (`monaco-editor`, MIT) edits every file**, with `monaco-vim` (MIT) for Vim keys. CodeMirror and `VimEditor.tsx` are gone.
- **It loads with the first file, from the app's own bundle.** `features/files/editor/monaco/setup.ts` is the one module that imports it, and only `loadMonaco` imports that. Its workers are built with the app, so it needs no network.
- **Colours, not a language server.** TypeScript's service is not loaded, so no file gets marks for types Mesa cannot resolve. JSON is checked against the schemas built in; one a file names on the web is never fetched.
- **An open file outlives its screen.** A store for each place (`features/files/tabs/fileTabs.ts`), held for the app's life, has the buffers; an editor on the screen only shows one. What is kept across a restart is paths, never text.
- **Core says where a file opens.** `mesa files open` (`projects/open_file.rs`) reads `editor.openIn` and `editor.external` and answers `mesa` or `external`; every link, menu and row in the app asks it.

## Evidence

`vite build` of `apps/desktop` on 2026-12-24, before (`main`) and after:

| Chunk | Before | After |
| --- | --- | --- |
| `index`, loaded at start | 3,979.66 kB (gzip 1,256.57) | 3,531.40 kB (gzip 1,115.11) |
| Monaco, `editor.api` and `setup`, loaded with the first file | none | 4,038.04 kB (gzip 1,036.60) |

The start is smaller because CodeMirror was part of it.

## Considered

- **CodeMirror 6**, already there: smaller, but its compare view, language set and find would each be a package to choose and fit together, and it was part of the start bundle.
- **Only the person's own editor**: it is a setting now, but a glance at a path in a chat should not leave Mesa.

## Consequences

- The app on disk grows by about 4 MB.
- Monaco takes many keys. The ones Mesa's window acts on are taken off it in `setup.ts`, so a new window shortcut has to be added there.
- happy-dom has no layout, so tests read Monaco's model (`shownEditor`), not what is drawn.
