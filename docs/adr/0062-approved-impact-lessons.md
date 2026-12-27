# ADR-0062: Approved Impact lessons in private prompt context

Status: proposed for owner review, amends ADR-0010 and ADR-0024
Date: 2026-12-26

## Decision

A person can approve a private project decision and a literal task scope in Impact. Keep the reference, digest and scope on the latest mark. Keep the advice in the vault. Store marks and lesson deliveries together in `decision-log/impact.jsonl` so prompt hooks skip model history. Read only its latest 4 MiB within the hook budget. An older approval can fall out of recall, but an undo cannot fall out ahead of the approval it clears. Use the existing supersession links and the same decision reader as Task pins. This keeps corrections out of model ranking and makes a changed source ineligible. Undo stops delivery without erasing history or retracting prior prompts.

The verified prompt hook checks the latest mark, task, project, exclusions, session assistance switch and current source before adding advice. Protect the conversation as for private Task pins (ADR-0061). This is a local match even without a Decision model. Keep the session pointer and permission checks unchanged.

## Evidence

In the isolated CLI case `app_impact::feedback_respects_scope_and_undo`, two failed build steps produced one row. A scripted consumer followed one known instruction. For the same five invented prompts, the matching build failed once before approval and succeeded after it. Unrelated deliveries were zero of four both times. Undo stopped recall. This measures the fixture, not provider behavior or real agent adherence.
