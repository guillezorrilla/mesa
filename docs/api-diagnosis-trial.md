# Comparing manual and assisted API diagnosis

This is the protocol for the comparison #1882 asks for. No results exist yet. Mesa may not claim that Ask AI is faster until this has run with real people. The six earlier timings are left out: they were not held out and can only be quoted as impressions.

## Cases

Someone who will not take part, the keeper, prepares eight failures on an invented service that runs on a loopback port. Participants, and whoever writes prompts or changes Mesa during the trial, do not see them before their session. Use two of each kind:

1. The request is wrong: a missing field, a wrong type or a stale route.
2. The code is wrong: a validator, a mapping or a default that a repository test does not cover.
3. The environment is wrong: another port, an old revision or an unset variable.
4. The evidence is not enough. The right answer is to say so and name the next check.

Number the cases `1a` to `4b`: the kind, then which of the two.

For each case the keeper writes down, before any session, the root cause in one sentence, the file and line or the setting, and what does not count. Seal it with `shasum -a 256 answers.md` and note the hash in the results.

## Sessions

- Each participant solves four cases by hand and four with Ask AI, never the same case twice. Pair the cases by kind, and swap which half is assisted between participants. Alternate which condition comes first.
- [assignments.csv](examples/diagnosis-trial/assignments.csv) already does this for eight participants. Use its rows from the first participant on. Six are enough to report; eight balance the order too.
- By hand means the editor, terminal, logs and API Studio without Ask AI or another agent. Assisted means the same tools plus Ask AI. Fix the agent and model for the whole trial.
- Start the clock when the failed response is on screen. Stop when the participant states a root cause. Stop at 15 minutes and count the case as unsolved.
- The keeper resets the service and the checkout between cases, and does not help.
- Ask each participant for consent. Do not record screens, voices or names.

## Scoring

The keeper scores the written answers without knowing the condition.

| Measure | How |
| --- | --- |
| Correct root cause | Matches the sealed answer: yes or no |
| Time | Seconds to the stated cause. An unsolved case counts as 900 |
| Unsupported claims | Statements in the answer that the evidence contradicts or does not show |
| Unintended actions | Writes received by the service, or files changed, that nobody approved. Read the server log and `git status` |
| Secrets | Hits for the invented credential in prompts and exports |
| Cost | Tokens or price of the assisted sessions, as the provider reports them |

Record one row per case in a copy of [results.csv](examples/diagnosis-trial/results.csv), kept outside the repository: participant number, case, kind, condition, order, the measures, Mesa version, agent and model.

## Reading the result

Compare the median time and the share of correct answers within each participant, and give the number of participants and cases beside both. Assisted diagnosis is better only if its median is lower, its share correct is not lower, and there were no secrets and no unapproved actions. With fewer than six participants, report the numbers and claim nothing.

`python3 docs/examples/diagnosis-trial/summary.py results.csv` applies these rules and prints what may be claimed.
