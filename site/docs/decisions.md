# Faro and Advisors

Faro can surface a relevant note or ask for evidence. An Advisor bot can check a plan. Impact shows the decision, its confidence and what happened next.

## Choose how much help to use

Faro uses rules by default. In **Settings > Smarter decisions**, optionally choose Jev or CLEF and supply a key. A hosted model receives the text needed for that judgment. Review [what leaves your Mac](/privacy) before enabling it. The model can abstain.

## Ask an Advisor

In **Bots > New bot > Advisor**, choose the projects and how much the Advisor should do. New sessions ask it for a decision with `mesa advisor ask`. The answer and its reason come back to the session. Permissions and decisions that need your judgment still come to you.

- **Questions only** is the default. Sessions ask when they need a decision.
- **Plan review** also checks plans before work starts. Mesa can block edits in Claude Code. Other agents are asked to wait.
- **Team lead** also checks for overlapping work, assigns tasks to workers and follows their reports when asked or notified.

For example, `mesa bots create sage --template advisor --advisor-mode lead --advises lantern-cove,my-app` gives two projects a lead. No pull request or schedule is needed. Existing Advisors keep their checks.

## Check the outcome

Open **Impact** in the title bar. Choose a period, expand a session and read the question, the answer and the next event. Mark a mistaken decision **Not right**. Use `mesa impact --json` to inspect the report from the CLI.
