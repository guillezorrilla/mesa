# Troubleshooting

## An agent is missing

Run **mesa doctor** and **mesa agents**. Sign in to the missing agent, then check that Mesa can find its executable. If a managed Mac hides an agent, review **Settings > Organization**.

## A bot did not answer

Open its Home chat. Check for a pending approval, pause or weekly budget limit. For Slack, run **mesa slack status**. Verify the app is in the channel and the sender is allowed. Mention the app followed by the bot name. A bot answers up to three Slack threads at once, and one question at a time in each.

## A scheduled run did not start

Open **Automations** and check whether background runs are on. Select the rule, look at the latest run and check **Needs you**. Installing a rule alone does not start the scheduler.

## A session is missing

Check the active profile, project and machine, then Archived. Run **mesa sessions --json**. Use **mesa discover** to find recent conversations started outside Mesa.

## The phone cannot reach the Mac

Wake the paired Mac and check its network. Run **mesa phone status** on that Mac. Check **Settings > Phone** before pairing again.

## Still stuck?

Email [support@mesaai.dev](mailto:support@mesaai.dev) with your Mesa version, the action and what you saw. Remove private project data and credentials before sending any output.
