# Advisor decisions for blocked sessions, 2026-12-27

An Advisor can settle a question as soon as a linked session asks it. The session resumes with the decision. Neither a pull request nor a schedule is needed.

## Precedents

- The [OpenAI Agents SDK](https://openai.github.io/openai-agents-python/multi_agent/) gives a manager responsibility for the final answer while specialists contribute narrower results. In Mesa the session initiates the request, so the Advisor only needs to own the decision it was asked to make.
- In [Claude Code agent teams](https://code.claude.com/docs/en/agent-teams#have-teammates-plan-before-implementing), a lead can accept or return a plan when a running teammate enters plan mode. [Permission prompts](https://code.claude.com/docs/en/agent-teams#messages-between-agents) still require the person. A message from another agent cannot grant access.
- [Gas Town](https://github.com/gastownhall/gastown/blob/main/docs/design/escalation.md) tracks who received a blocker, lets each level resolve it or pass it up, and escalates unanswered requests again.

## Fit for Mesa

Use the existing [Advisor link and question log](../adr/0039-bots.md). For example, if two sessions disagree about a storage format, the Advisor can cite the asking project's decision, pick the format and tell the session how to proceed. If the choice needs the person's authority, send them the recommendation and explain what they must decide. Keep the timeout so a silent Advisor cannot strand a session.
