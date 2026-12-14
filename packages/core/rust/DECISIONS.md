# Rust port decisions

## ADR-001: html-markdown ports Defuddle, not its 34-line wrapper

Status: accepted, 2026-12-12

Context: the unit `src/sources/html-markdown.ts` is a 34-line wrapper over Defuddle 0.19.4 and linkedom. Its Rust port carries the HTML parsing and Defuddle's keep-everything Markdown conversion, about 5,400 lines, so the size check (Rust lines against the wrapper's) reads 160x.

Decision: `src/sources/html-markdown.ts` may take up to 200x its own lines. The real original is Defuddle's conversion path, which the port matches: 0 differences over about 6,300 generated documents, and record/diff 402 of 402.

Consequences: the size check no longer flags this unit; growth past 200x needs a new decision.

## ADR-002: yaml ports the yaml package, not its 83-line wrapper

Status: accepted, 2026-12-13

Context: the unit `src/lib/yaml-text.ts` is an 83-line wrapper over the `yaml` package (parseDocument, toJS, linePos, setIn, deleteIn, toString, stringify). Its Rust port carries the package's lexer, parser, composer and stringifier, about 7,200 lines, so the size check reads 86x.

Decision: `src/lib/yaml-text.ts` may take up to 120x its own lines. The real original is the package's behaviour core uses, which the port matches: 2,030 of 2,030 recorded cases, 1,674 held-out cases, and 0 wrong answers over 68,000 output fuzz cases (parse fuzz differs only on `%YAML 1.1` documents, which the unit declines).

Consequences: the size check no longer flags this unit; growth past 120x needs a new decision. The owner decided on 2026-12-12 that every gap closes in Rust (a library or a ported package), not by falling back to Node.
