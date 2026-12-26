# Mesa Chat interaction study

Open [index.html](index.html) locally in a recent browser. This is an offline prototype for [#1760](https://github.com/guillezorrilla/mesa/issues/1760). All conversations, tool results, timings and usage examples are fixtures. No agent runs or files are uploaded. Refresh to reset.

1. In **Tool run**, open the failed command. Inspect Input and Output, then toggle Raw. Compare Latest five with Summary and Inline diff with Side pane. Finish the run to see what stays visible.
2. Queue two messages. Edit one and steer the other. Change the agent to Antigravity and check that only Queue remains. Paste eight lines at the end of a draft to fold them. Switch conversations and return to the draft.
3. In **Short answer**, select text to quote or ask about it. Right-click a message for actions. Try the fork and rewind previews, then return to the original. Antigravity shows four example steps.
4. In **Long chat**, find "draft" with Cmd+F across 108 sample turns. Jump with the right gutter or the sticky prompt. Toggle each navigation aid.
5. Use **Copy choices** to share the five design decisions. This page never submits them.

## What informed the design

The existing Mesa transcript collapses step groups and exposes short lines. In a read-only walkthrough, Claude Code had a 94-step group, Codex had a nine-step group, and Antigravity returned four completed steps. Both Claude Code and Antigravity included lines reaching 160 characters. These observations describe individual examples. No session data is included here.

The starting layout follows [KiroCrew's turn grouping](https://github.com/kirodotdev/KiroCrew/blob/e4e381b0/website/src/pages/chat/TurnBlock.tsx), [tool inspector](https://github.com/kirodotdev/KiroCrew/blob/e4e381b0/website/src/pages/chat/ToolDetails.tsx), [busy turn controls](https://github.com/kirodotdev/KiroCrew/blob/e4e381b0/website/src/pages/chat/page/busyTurnControls.ts) and [turn navigation](https://github.com/kirodotdev/KiroCrew/blob/e4e381b0/website/src/pages/chat/TurnNavigationMinimap.tsx). Keeping the newest five calls visible limits the space a long run takes while keeping a failure and an edit within reach. The shell uses Mesa's neutral colors, right-aligned prompts and Lucide icons.

The demo uses in-memory drafts, filename previews, simulated progress and reversible branch previews. It does not measure production streaming or virtualization, implement a Markdown engine, or claim that all agents emit every signal. The production work remains in the epic pending design review.

For an optional browser smoke test with Playwright already available, run `node check.cjs` from this directory. Set `CHROME_PATH` to use a local Chromium executable. The prototype itself has no install or build step.
