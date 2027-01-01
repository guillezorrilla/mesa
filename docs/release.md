# Releasing Mesa

A release is a signed, notarised, stapled universal DMG with the `mesa` CLI inside the app, published as a GitHub Release with the update archive, `mesa` for Linux, `latest.json`, `SHA256SUMS` and build provenance. There is no Homebrew cask: the DMG installs Mesa and the in-app updater (#429) updates it. The design is in [ADR-0017](adr/0017-ci-and-signed-releases.md). The tag workflow is described in [ADR-0063](adr/0063-release-from-tag.md).

| Command | Script | What it does |
| --- | --- | --- |
| `pnpm release patch` (also `minor`, `major`, `beta`) | `scripts/release/release.mjs` | Previews and creates one protected tag. Add `--dry-run` to preview only |
| `pnpm release hotfix [--dry-run]` | [Isolated hotfix](hotfix.md) | A reviewed fix on the latest stable, without pending work on main |
| Release workflow | `scripts/release/prepare.mjs` | Verifies the source, stamps the version with `version.sh` and reconstructs the offline changelog |
| `pnpm site:releases` | `scripts/site/changelog.mjs` | Builds the website changelog from published releases only |
| `pnpm check:version` | `scripts/release/version.sh --check` | Fails on drift; part of `pnpm verify` |
| `pnpm release:build` | `scripts/release/build.sh` | Builds the Rust `mesa` (rust/mesa-cli) for both arches, the app with it inside as `Contents/MacOS/mesa`, the DMG and update archive into `release/dist`, then runs `release:sign` |
| `pnpm release:sign` | `scripts/release/sign.sh` | Signs, notarises and staples the DMG, then checks Gatekeeper and the entitlements |
| (run by the workflow Linux build) | `scripts/release/linux.sh` | Builds `mesa` for the Linux machine it runs on into `release/linux` |
| `pnpm release:publish` | `scripts/release/publish.sh` | CI only. Uploads to a draft and publishes after every asset is present |

`vX.Y.Z` is a stable release. `vX.Y.Z-beta.N` is a prerelease on the beta channel, which also replaces `latest.json` on the fixed prerelease `beta`. A release holds `Mesa_X.Y.Z_universal.dmg`, `Mesa_universal.dmg` (the same file under a name that stays the same), `Mesa.app.tar.gz`, `Mesa.app.tar.gz.sig`, `Mesa_X.Y.Z_linux_x86_64.gz` and `Mesa_X.Y.Z_linux_aarch64.gz` each with its `.sig`, `install.sh`, `latest.json` and `SHA256SUMS`. Release notes are the version's section of `CHANGELOG.md`.

## mesa for Linux

`.github/workflows/linux-build.yml` runs `linux.sh` on an x86-64 and an arm64 runner, each in an Ubuntu 22.04 container, whose glibc (2.35) is then the oldest the files run on. Each file has to print its version there. The workflow holds no secret and publishes nothing. The Release workflow calls it, puts both files in `release/linux`, and `build.sh` signs them with the updater's key, each for this version, so `mesa update install` refuses an older release that a feed offers as a new one. They get build provenance as the DMG does. `publish.sh` writes the version and the two checksums into `install.sh` (ADR-0049).

A pull request that changes how the files are made runs the same workflow: that is the dry run. People install with:

```sh
curl -fsSL https://github.com/guillezorrilla/mesa/releases/latest/download/install.sh | sh
```

The files have no sign-in client of Mesa's, as no company rules are read on Linux.

## Release notes

Release notes are written for the people who use Mesa, one change file per pull request, in the common pattern of Changesets and towncrier without either tool. A user-visible pull request adds `changes/<slug>.md`: front matter `type: added`, `changed` or `fixed`, then the note as one paragraph ([changes/README.md](../changes/README.md) has the format and an example of each). The `pr-title` check fails a `feat`, `fix` or `perf` pull request that adds no change file, unless it has the `no-release-note` label; it re-runs when a label is added or removed.

Keep each slug unique. Reword its change file before release. The files stay in Git. A beta includes files added since the last published version. A stable release includes files added since the last published stable, including those previewed in betas. Each section uses the tagged commit's UTC date and the squash PR number that added each file. Bad front matter or a missing note stops preparation. A release with no new notes says so.

The checked-in changelog is the archive through 1.6.4. Each release reconstructs later published sections from Git at the corresponding tags and adds its own section once. Only the disposable checkouts receive that file. The GitHub Release uses its section verbatim without the heading.

The executable carries `CHANGELOG.md` as an asset, so the notes work offline: after an update, the Inbox gets one What's new notice per version installed since the last one seen (CONTEXT.md, Release note), and `mesa whats-new [version]` prints a version's notes.

## One-time setup

1. Enroll in the [Apple Developer Program](https://developer.apple.com/programs/) (99 USD a year).
2. Create a **Developer ID Application** certificate: Xcode > Settings > Accounts > Manage Certificates > + > Developer ID Application. Keep it in the login keychain for local builds. For CI, export it with its private key from Keychain Access > My Certificates as `mesa.p12`, with a password.
3. Create an App Store Connect API key: App Store Connect > Users and Access > Integrations > Team Keys > +, role Developer. Download `AuthKey_<KEYID>.p8` (it downloads once), and note the key id and the issuer id.
4. Generate the updater key, with a password, and back up both files somewhere safe. Losing the key means no installed Mesa can ever update again.

   ```sh
   pnpm --dir apps/desktop tauri signer generate -w ~/.tauri/mesa.key
   ```

   Put the public key, the contents of `~/.tauri/mesa.key.pub`, into `apps/desktop/src-tauri/tauri.conf.json` as `plugins.updater.pubkey`, and commit it. It is public.
5. Store the secrets. Each command reads the value from a file or a prompt, so nothing lands in shell history.

   For CI, in the `release` environment:

   ```sh
   base64 -i mesa.p12 | gh secret set APPLE_CERTIFICATE --env release
   gh secret set APPLE_CERTIFICATE_PASSWORD --env release            # prompts
   gh secret set APPLE_API_KEY --env release                         # the key id
   gh secret set APPLE_API_ISSUER --env release                      # the issuer id
   base64 -i AuthKey_<KEYID>.p8 | gh secret set APPLE_API_KEY_BASE64 --env release
   gh secret set TAURI_SIGNING_PRIVATE_KEY --env release < ~/.tauri/mesa.key
   gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD --env release    # prompts
   gh secret set RELEASE_TOKEN --env release                         # prompts; see below
   ```

   For local builds, in the login Keychain (service `mesa-release`, account = the name). `-w` last makes `security` prompt for the value:

   ```sh
   security add-generic-password -U -s mesa-release -a APPLE_API_KEY -w
   security add-generic-password -U -s mesa-release -a APPLE_API_ISSUER -w
   security add-generic-password -U -s mesa-release -a APPLE_API_KEY_BASE64 -w "$(base64 -i AuthKey_<KEYID>.p8)"
   security add-generic-password -U -s mesa-release -a TAURI_SIGNING_PRIVATE_KEY -w "$(cat ~/.tauri/mesa.key)"
   security add-generic-password -U -s mesa-release -a TAURI_SIGNING_PRIVATE_KEY_PASSWORD -w
   ```

   `RELEASE_TOKEN` is a fine-grained token of the owner's, from github.com/settings/personal-access-tokens/new: repository `guillezorrilla/mesa` only, Repository permissions > Contents: Read and write, one year. The workflow publishes with it because GitHub lets only an actor who may create a protected `v*` tag make a release on it, and on a personal repo the Actions token cannot bypass the `release tags` ruleset. The tag command uses your own `gh` sign-in.

   The certificate stays in the login keychain, and `build.sh` finds its identity. Set `APPLE_SIGNING_IDENTITY` when there is more than one. Instead of the Keychain, the same `NAME=value` lines can go in `.env.release.local` at the repo root, which git ignores.

Every script checks each variable it needs before it uses it, and names the missing one with these commands.

### Mesa's clients for company sign-in

A release carries Mesa's own client at Google, and at Microsoft when there is one (ADR-0046). Without them it builds and says so, and `mesa sign-in` needs a client of the company's own. A test build never has them.

1. Mesa needs a home page and a privacy policy on a domain Mesa owns, verified in Google Search Console. A `pages.dev` address is not one.
2. In [Google Cloud](https://console.cloud.google.com/), in a project for Mesa alone: Google Auth Platform > Branding, with the name Mesa, both pages and the domain; Audience **External**; Data access `openid`, `email` and `profile` alone. Then **Publish app**.
3. Clients > Create client > **Desktop app**. Google shows the secret once.
4. Put both in the `release` environment, which deploys from `v*` tags alone. Each command prompts:

   ```sh
   gh secret set MESA_GOOGLE_CLIENT_ID --env release
   gh secret set MESA_GOOGLE_CLIENT_SECRET --env release
   ```

   For local builds, the same names in the login Keychain, as above.
5. Microsoft, when wanted: an app registration for accounts in any organizational directory, platform Mobile and desktop applications, redirect address `http://localhost/callback`, no secret. `gh secret set MESA_MICROSOFT_CLIENT_ID --env release`.

The secret can be read out of any release, so it is not a secret to rely on, and it never goes in the repository: `pnpm check:client-secret` fails on one. `build.sh` gives it to the compile of `mesa` alone and stops if the compile prints it.

**Changing the secret.** A Google client can have two secrets for a while. Add the new one, put it in the environment, release, wait until people have updated, and only then disable the old one. Try this once before the first release that carries a client. After the old one is off, an older Mesa's hourly check answers `invalid_client`: people go on for their grace time (72 hours unless their company says otherwise), then cannot start a session, and the bar tells them to update Mesa. Nobody is signed out.

**If Google suspends the client**, the same happens to everyone who uses it. Appeal in the Cloud console, and tell companies that they can switch to a client of their own at once (docs/company-sign-in.md): their people then sign in again. A new client of Mesa's needs a release, and everyone signs in again.

### The privacy policy with the first release that has sign-in

`site/privacy.html` says "Signing in, in a coming version" and "will" under Mesa at a company. With the first release that has `mesa sign-in`, put both of its entries in the present and set the date at the top. The owner approves the text before it merges, as a merge publishes it.

## Cut a release with CI

1. Use a clean full clone at the current tip of `guillezorrilla/mesa` main, with Node 24, pnpm and the owner's existing GitHub CLI sign-in. Local release and changelog commands select and verify `guillezorrilla` for their GitHub requests without switching the active account. Wait for the main push's CI run and its `verify` job to succeed. PR checks alone do not qualify.
2. Run `pnpm release patch --dry-run` and review the repository, SHA, tag and notes. Choose `patch`, `minor` or `major` relative to the last published stable. `beta` starts the next patch at `-beta.1` or increments the active beta number. The matching stable can use the final beta's commit.
3. Run the same command without `--dry-run` to release. It previews again, rechecks the inputs and creates only the new remote tag at the verified SHA. There is no version PR, local tag or branch push. If main moved, update the checkout and preview again. If the tag already exists or creation timed out, inspect the tag and run before retrying. Never move the tag.
4. Review the tagged commit and the workflow results in Actions > Release > Review deployments. Approve the `release` environment. Check `gh release view <tag>` and `gh attestation verify Mesa_<version>_universal.dmg -R guillezorrilla/mesa`.

### When a release stalls or fails

1. Check the latest Release run and attempt. A newer Release run supersedes an older one even if the newer one fails. Stop working on the old run. A job waiting for approval needs the owner to review the deployment.
2. Open the cancelled Mac job's annotations. A lost Mac has runner ID 0, no steps and the message "The job was not acquired by Runner of type hosted even after multiple attempts". Check the runner and steps with `gh api repos/guillezorrilla/mesa/actions/jobs/<job-id>`. A queue notice alone proves nothing. Stop and investigate any step failure, rejected approval or unclear cancellation.
3. Native retry from main retries failed jobs up to three times after the initial attempt. A lost `verify / native` can turn `verify / verify` red and skip signing. Each signing attempt still needs approval. After the fourth attempt, stop and wait for capacity. Prefer 00:00-09:00 UTC, which saw fewer losses in the [December sample](https://github.com/guillezorrilla/mesa/issues/1864).
4. If the latest run still needs a retry, use **Re-run failed jobs** or `gh run rerun <run-id> --failed` to keep successful jobs. Build artifacts last 7 days. If they expired, dispatch a fresh run on the same current tag, for example `gh workflow run release.yml --ref v1.6.5 -f tag=v1.6.5`.

The retry workflow runs from main and can help existing tags. Changes to the tagged code, build scripts or Release workflow need a new tag. Never move or delete the old one.

A failed upload leaves a draft that the rerun can refill. Published assets stay intact. The job checks the published asset digests against `SHA256SUMS`, the manifest against the published signatures and download URLs, and the latest designation for a stable release. If any check fails, inspect the public release before retrying. If the fixed beta feed failed, rerun to copy the published beta's own `latest.json`. No new keys or workflow permissions for tagging are needed.

If a failed stable tag needs a code fix, merge the fix and wait for verified main. After confirming the old run is abandoned, use `pnpm release patch --after=v2.0.0 --dry-run` with that exact tag. This example previews v2.0.1. For an abandoned beta, use `pnpm release beta --after=v2.0.1-beta.2 --dry-run` to preview beta.3. Only the highest reservation qualifies. It must be unpublished, on the matching channel and on an earlier commit. The preview names the skipped SHA. Notes still start at the last published stable for a stable release and the last publication for a beta. Review it, then repeat without `--dry-run`. Leave the old tag in place.

After publication, refresh a full clone and run `pnpm site:releases` with dependencies installed and GitHub CLI read access. Review `site/changelog.html` and `site/changelog/` for the next website update. This command makes no deployment. A regular `pnpm site` leaves the changelog alone. When a release introduces a feature built over several pull requests, add it to `scripts/site/launches.mjs` first: the changelog then shows one new feature and folds its notes beneath it, instead of counting each as new.

### Mac runner waits

Run `node scripts/github/mac-waits.mjs 2026-12-24` with an authenticated GitHub CLI. Add `--json` for the same data as JSON. This reads CI, CodeQL and Release runs created since the start of that UTC date. It reads jobs for each run, so a busy week can take several minutes. Check `unreadable` before using the totals. It lists runs excluded because GitHub did not return complete data.

Each row groups Mac requests by runner label, job and three-hour UTC window across days. The window starts at job creation, or at the deployment's first queued status for signing. The p50 and p90 are nearest-rank seconds for jobs that got a runner. Only confirmed acquisition failures count as lost. Skipped jobs, copied results, unfinished jobs and other cancellations are excluded.

Each tag combines all its attempts in the window. For signing, approval time runs from waiting to queued, and runner time from queued to in progress or a confirmed loss. These columns total seconds across attempts. Publication time starts at the first tag push's Release run creation, the timestamp available for a lightweight tag. A dash (JSON `null`) means the measurement is unavailable, including a missing push or publication.

### Timing a hotfix

Use a patch from main if everything on main can ship. Otherwise follow the [isolated hotfix guide](hotfix.md), including the first stable and protection prerequisites.

Tagged builds use 100000 plus the Release workflow run number on both platforms. A newer Release run supersedes an older one, even if it fails. Dispatch a fresh run on the current tag in that case. Keep the approval page open after tagging. Verification, both Linux builds and the unsigned desktop build start together. The protected job checks the desktop executable's SHA-256 and both architectures, builds the CLI with the sign-in clients, then bundles, signs, notarises, attests and publishes. A manual dispatch fails if its input names a different tag. All jobs build the triggering commit.

For comparison, [v1.6.3](https://github.com/guillezorrilla/mesa/actions/runs/52185105890) took 54 min 20 s before the split. The native check waited 3 s and ran for 22 min 26 s. Both Linux builds finished in under 4 min. The protected job waited 5 min 30 s including approval and ran for 25 min 52 s. Its log shows 11 min 49 s before the frontend build and another 10 min 21 s before bundling. Moving desktop compilation earlier overlaps the latter interval with verification. The CLI compile, approval and Apple processing still count toward the five-minute target.

Use `gh run view <run-id> --json createdAt,updatedAt,jobs` for elapsed time and `gh api repos/guillezorrilla/mesa/actions/runs/<run-id>/jobs` for the gap from each job's creation to its start. The protected job's gap can include both approval and runner wait. Keep those waits in the total. Report p90 as the 18th shortest of 20 completed successful releases, listing failures, cancellations and sample size alongside it.

## Local test build

A test build needs no secrets. `APPLE_SIGNING_IDENTITY=- pnpm release:build` makes an ad-hoc signed app and DMG, without notarisation or update archives, that runs only on this Mac.

## Updates and revoking a version

Installed copies read `latest.json` from the channel they follow (ADR-0018): beta reads the `beta` prerelease's and stable's, stable only `releases/latest`. A beta release must keep replacing `latest.json` on `beta`, and a stable release must be the repository's latest release. `mesa update check --json` shows what an installed copy sees. On a Mac the app is the only installer: its updater downloads the archive, verifies its signature with the public key in `tauri.conf.json`, and replaces the bundle when a person chooses Install. `mesa update install` downloads nothing; it opens the installed Mesa.app with `mesa://update/install` (starting it if closed), and the app offers the update. On Linux it downloads the file, checks its signature with the same key, and replaces the binary (ADR-0049).

To revoke a version, so every copy running it blocks with the reason until it updates, upload `revoked.json` to the `beta` prerelease. `version` is one version or a semver range:

```sh
cat > revoked.json <<'JSON'
{"schemaVersion": 1, "revokedVersions": [{"version": "0.1.0-beta.4", "reason": "It loses session logs. Update to the next version."}]}
JSON
gh release upload beta revoked.json --clobber -R guillezorrilla/mesa
```

Remove an entry the same way. A copy reads the list at launch and at each check; a list it cannot read never blocks it.

## Renewals

- **Developer ID certificate**: it is valid for five years. Before it expires, create a new one (step 2), then replace `APPLE_CERTIFICATE` and `APPLE_CERTIFICATE_PASSWORD` in the `release` environment. Installed copies keep working, because notarised apps stay valid after their certificate expires.
- **RELEASE_TOKEN**: it expires after a year. Create a new one the same way and replace the secret.
- **App Store Connect API key**: it does not expire. If it leaks, revoke it in App Store Connect and repeat step 3.
- **Updater key**: never rotate it casually. Copies already installed accept only updates signed with the key they shipped with.
- **Apple Developer Program**: renew it yearly. A lapsed membership stops notarisation, though copies already shipped still open.
