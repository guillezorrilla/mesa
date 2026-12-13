# Rust port decisions

## ADR-001: html-markdown ports Defuddle, not its 34-line wrapper

Status: accepted, 2026-12-12

Context: the unit `src/sources/html-markdown.ts` is a 34-line wrapper over Defuddle 0.19.4 and linkedom. Its Rust port carries the HTML parsing and Defuddle's keep-everything Markdown conversion, about 5,400 lines, so the size check (Rust lines against the wrapper's) reads 160x.

Decision: `src/sources/html-markdown.ts` may take up to 200x its own lines. The real original is Defuddle's conversion path, which the port matches: 0 differences over about 6,300 generated documents, and record/diff 402 of 402.

Consequences: the size check no longer flags this unit; growth past 200x needs a new decision.
