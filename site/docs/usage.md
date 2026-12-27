# Usage and limits

Check plan limits, compare daily token use and estimated costs, then narrow the chart to a single session.

## Read the numbers

Select **Cost** in the title bar. Switch between cost and tokens, then choose 7, 30 or 90 days. Use the session picker to narrow the report. Mesa estimates API costs from the tokens Claude Code, Codex and Antigravity record. A subscription bill can differ.

When you check usage, Mesa looks for new prices on models.dev once a day and applies them to past sessions too. Your profile's `usage.prices` overrides take priority. Offline, Mesa uses its last saved prices or the built-in list. A model without a known price shows as **n/a** and the total leaves it out.

## Plan the next run

Check the windows under **Plan limits** and when each resets. A missing reading means unknown. Use `mesa usage limits --refresh --json` to request a fresh reading. Configure cost alerts in Settings. A bot's weekly budget is a separate control in its settings.
