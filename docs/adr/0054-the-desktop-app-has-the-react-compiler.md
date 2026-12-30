# ADR-0054: The desktop app has the React Compiler

Status: accepted
Date: 2026-12-24

## Context

The phone app has had the React Compiler since it was made (ADR-0027). The desktop app did not, so its rows, contexts and callbacks were memoized by hand, 147 times in 84 files, and a new screen had to know when to. #1649 asked to turn it on, or to write down why not.

## Decision

**On, for every component and hook.** `apps/desktop/reactCompiler.ts` adds `babel-plugin-react-compiler` with the preset `@vitejs/plugin-react` ships, run by `@rolldown/plugin-babel`. That plugin stays at 0.2: `@vitejs/plugin-react` 6.1 does not accept 0.3 yet.

**The tests run compiled code too.** The root `vitest.config.ts` uses the same file, for every package's tests, so a component that works only without the compiler fails a test rather than a person.

**The clock is read by one hook.** The compiler keeps what a component computed until its props or state change, so a `Date.now()` read while rendering keeps its first answer: about 60 places would have shown "5m ago" for as long as the screen was open. `useNow` reads it, draws again every 10 seconds, and is the one hook marked `'use no memo'` (#1657). `validateNoImpureFunctionsInRender` is on, so a component that reads the clock or a random number while it renders is left as written rather than frozen.

**What it skips stays as it is.** About 50 of some 1,300 components and hooks are left as written: most hand a ref to a function while rendering, or have a `try` with no `catch`, which it does not support yet. They work as before, and nothing is rewritten only to please it.

## Evidence

Measured on 2026-12-24 on the owner's Mac, on the same code with the compiler off and on.

| | Off | On |
| --- | --- | --- |
| `vite build`, three runs | 0.8 to 1.1 s | 13.4 to 14.6 s |
| JavaScript | 3,181,953 bytes | 3,979,478 bytes (+25%) |
| The same, gzipped | 941,053 bytes | 1,244,608 bytes (+32%) |
| Script time, 60 session updates | 1,304 to 1,357 ms | 818 to 864 ms |
| Script time, typing in the search palette | 426 to 554 ms | 375 to 396 ms |
| Script time, opening and closing a ticket 10 times | 305 to 410 ms | 180 to 199 ms |

Script time is Chromium's `ScriptDuration` over the development build in a headless window, so only the difference between the columns means something. The bundle is read from disk, not over a network.

44 screens (a session with Terminal, Chat and Diff, Tasks, Reviews, Automations, Bots, a project's tabs, every Settings page, Usage, the inbox and Office) were photographed with it off and on: 38 were the same to the pixel, and the other 6 differ only in a blinking cursor and moving characters. No console errors either way.

The test suite found the clock, and one fake that changed an object in place and returned it again, which the real CLI never does.

## Consequences

- New code has no `useMemo`, `useCallback` or `memo`, except for a value an effect depends on (React's own exception) and in a component the compiler skips. The ones already there go area by area; until then they do no harm. A component that compiles does not always have every value cached (`OfficeScreen`, `LogsPanel` and `ChatMessages` do not), so a costly value is taken out of `useMemo` only after reading the compiler's output for it.
- What a component reads while rendering must come from props, state, a context or a hook. The clock, the window's size, storage or a module variable read there may be kept at its first answer: read it with `useNow` or `useSyncExternalStore`. Only the clock and random numbers are caught by the compiler's own check.
- Data changed in place is not seen. An answer from the CLI is always a new object.
- A build takes about 13 seconds longer. `pnpm dev` compiles a file when it is asked for.
- To turn it off, remove `reactCompiler()` from the two configs; the code runs the same without it, as long as hand-written memoization is still there or its cost is accepted.

## Amendment 2026-12-24: the diff, the files and the side pane compile (after #1337)

A skipped component costs what it draws. In #1685 the panel of a session's changes was skipped, so every render coloured the whole diff again. The components and hooks of Files, Git, the side pane, the terminal's find and the Browser panel are therefore written so that the compiler takes them: a ref is taken out of its object before it is handed on, and `finally` is the promise's. Two are left as written: `FileBody`, which reads the length of an editor's text while it renders, and `useFileTree`. Elsewhere the rule above holds.

## Amendment 2026-12-30: the compiler's Rust port runs it

`apps/desktop/reactCompiler.ts` now turns on the `compiler` option of `@vitejs/plugin-react` 6.4, which runs `oxc-transform-react`, the Rust port of the React Compiler, in place of `babel-plugin-react-compiler` through `@rolldown/plugin-babel`. The three Babel packages are gone from the app. The build and the tests still share the one file, and `validateNoImpureFunctionsInRender` is still on: a component that reads `Date.now()` or `Math.random()` while it renders is left as written, checked on both.

Measured on the owner's Mac, on the same code: `vite build` took 23 to 32 s through Babel and 2.4 to 3.2 s through the port, against 2.6 s with no compiler. With the same Vite, the port's bundle had 1,520 lines with a compiled cache and Babel's 1,482, and 15.28 MB of JavaScript against 15.15 MB. Newer Vite, React, Tailwind and TypeScript releases on their own made no build faster.

`@vitejs/plugin-react` calls the port experimental. To go back, restore the Babel preset in `reactCompiler.ts` and `react()` in `vite.config.ts`. The phone app keeps Expo's own compiler setup.
