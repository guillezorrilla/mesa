# Key concepts

## Agent

Claude Code, Codex or Antigravity CLI running with your own sign-in.

## Bot

A named agent with its own ongoing chat, goals, workers and memory.

## Advisor

A bot that checks plans and answers questions for other bots and sessions.

## Session

One conversation or terminal on a machine. You can leave it running, return to it or pass the work to another agent.

## Worktree

A separate checkout of a Git repository. Use one per session to keep parallel edits apart.

## Worker

A child session that handles part of a job and reports its result to the coordinator.

## Task graph

A plan that records tasks and what each task must wait for. It survives a change of session.

## Decision gate

A choice that pauses a task until a person answers.

## Handoff

A fresh session that continues a goal using a note about what is verified and what remains.

## Vault

The Markdown folder where a profile keeps project notes, decisions and summaries.

## Guardrail

A check before an action. It can allow the action, ask for confirmation or block it.

## Machine

A Linux host with its own agents, sign-ins and vault, managed over SSH from the Mac.
