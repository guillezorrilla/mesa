# Updates and diagnostics

Compare the installed version with the [changelog](/changelog) when a control in a guide is missing.

## Check for an update

Run `mesa about` for build information, `mesa update channel` for the selected channel and `mesa update check` for availability. Check whether the change you need is in a published release. See [downloads](/download) for supported platforms.

## Diagnose an installation

Open **Settings > General > Doctor**. Run checks and resolve the first failing prerequisite before retrying. Compare `mesa doctor` with `mesa hooks status` in the affected profile. Check [troubleshooting](/docs/troubleshooting) for common symptoms.

## Report a problem

Include the version, machine, agent, steps, expected result and observed result. Inspect diagnostic output locally first. Remove tokens, paths, customer data and private prompts before sending a report to [support](mailto:support@mesaai.dev).
