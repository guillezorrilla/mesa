# Saved prompts and guardrails

Save a frequent request once, then review it in the context of the current session before sending.

## Save a prompt

In **Settings > Sessions > Saved Prompts**, add a short name and a specific instruction. For example:

    mesa prompts save inspect "Read the diff and list uncovered cases. Do not edit."
    mesa prompts

Keep personal secrets out of reusable text. Use a [skill](/docs/skills) when the work also needs supporting files or a sequence of operations.

## Check a prompt

Run `mesa guardrail check "Explain the failing check" --project tide-api`. Read the verdict and reason. A check alone does not send a prompt. When the verdict asks for confirmation, review the actual action in context. Respect a block.

## Answer a pending question

Use `mesa prompt SESSION_ID` to see the live request and choices. Open the session, inspect the command and its working directory and choose a response. Queued follow-ups are separate from permission prompts. See [message delivery](/docs/chat#check-queued-messages).
