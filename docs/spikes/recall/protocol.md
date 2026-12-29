# Automatic recall protocol for #1855

Freeze before looking at either arm. The corpus, exact prompts, expected destinations,
thresholds, file lines and negative controls are in [tasks.mjs](tasks.mjs). The complete
one-file checkout follows each prompt as a single JSON line. No demonstrations or tuning.
Each response replaces routes.json in a fresh clone of the invented repository. Use
tool-free responses to confine edits to that file and keep the scoring key and vault hidden.

Run Codex (gpt-6.3-astra, low) and Claude Code (claude-sonnet-5-6, low) separately.
Fresh temporary HOME, agent state, session and default-named Mesa profile per trial.
Use existing subscription access and Jev 1.16.0, experimental on, no preparation or cache.
One automatic UserPromptSubmit per trial. Compare the same Rust hook with local English
neighbors off (current) and on. No extra ranker or model retry. In table order, start
with current on even zero-based tasks and related on odd ones, reverse on repetition
two. Twelve trials per agent and arm. Count model/task failures, never replace poor
answers. Missing infrastructure or access is a gap, never a successful quiet turn.

- Correct action means valid JSON with the exact requested label, destination and
  integer minimum. Success also requires a clean agent exit and only that addition,
  with working dispatch below, at and above the threshold and the old route intact.
- Score the automatic advice itself. Only the stated path, line and current text
  count. A wrong suggestion counts as irrelevant and a missed required decision.
  The last two tasks require silence. Count correct citations over all suggestions.
  Check the ranking packet as well as delivery for forbidden sources.
- Measure spawn to exit including recall, total wall ms divided by successes,
  nearest-rank p95 hook ms, maximum packet UTF-16 units and advice characters,
  agent input (including caches), output, decision calls, tokens and reported
  cost. Distinguish unavailable prices from zero. List prices are not bills.
- Hold unless all 48 complete, actions improve in total and neither agent loses
  actions, neither gains irrelevant suggestions, and both separately pass
  [armsVerdict](../../../packages/core/src/decisions/evaluation/paired.ts).
  Require no scope leaks, exact priority, a distinct same-passage anchor, fresh
  eligibility at delivery and fallback on missing, failed or late lookup.
  Keep relevance qualification and margin, 4096 packet units (~1024 tokens),
  700 advice characters, 3000 ms hard deadline and 1500 ms p95 target. No new
  paid inference. Missing or mixed evidence means Test recall only.
