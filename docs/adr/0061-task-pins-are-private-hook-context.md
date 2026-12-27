# ADR-0061: Task pins are private hook context

Status: proposed for owner review, amends ADR-0010
Date: 2026-12-26

## Context

The session pointer describes how to find vault notes. It contains no vault text. A worker may never open the relevant decision. Issue #1807 asks the person to select a few constraints once and keep them with the Task.

## Decision

Keep the pointer unchanged. Allow a separate private hook block for explicit Task pins. A person or the coordinator selects up to five decisions in the coordinator's project. Each reference keeps the project, path and digest. Reopen each source at delivery and include up to 800 UTF-16 units of decision text before the rationale. Reject oversized decisions. Warn on edits, supersession or loss of access. Never substitute cached text.

Check the native conversation, active assignment, coordinator, project and share status. Deliver once on start, including handoff or a fresh swap. A compact start can refresh it. Codex Chat can also signal compaction for refresh on the next prompt. Antigravity uses its first prompt. Keep provider settings and trust prompts intact. A missing hook prevents delivery and a missing compaction signal prevents automatic refresh.

Treat a conversation and reports derived from it as private. A reply can quote a rule. Protect recipients before disclosure and refuse share export. Empty files under the profile's sessions/private directory, named by a digest of a session or native identity, survive removal of a record because the provider can retain and reopen that transcript. They contain no vault or conversation text. Keep private report text out of retry goals and task history. Removing a pin stops future delivery and cannot retract earlier disclosures.

## Pilot

In the isolated CLI fixture, run the same Chart the bay task and Claude Code to Codex handoff with and without pins. With no pins neither hook supplied either rule. With pins the first worker got both once and a repeated startup got neither. After supersession the successor got one warning and the remaining rule once. After unpinning, the next worker got only the new rule. Other projects and shared sessions got neither private rule. See `app_tasks::pins_follow_authorized_successors`.

In `app_codex::compaction_refreshes_decisions_pinned_after_start`, Mesa's host processed a fake app-server compaction after a pin was added. An interrupted read retried, one prompt got the rule and the next got none.

This pilot establishes Mesa's output with invented notes and fake providers. It does not establish live model consumption, adherence or provider hook timing. Those remain unverified. No automatic retrieval or broader injection is authorized by this decision.
