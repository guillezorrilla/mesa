# Releasing Mesa

A release is a signed, notarised, stapled universal DMG with the `mesa` CLI inside the app, published as a GitHub Release with the update archive, `mesa` for Linux, `latest.json`, `SHA256SUMS` and build provenance. There is no Homebrew cask: the DMG installs Mesa and the in-app updater (#429) updates it. The design is in [ADR-0017](adr/0017-ci-and-signed-releases.md). The same scripts run in CI and by hand:

| Command | Script | What it does |
| --- | --- | --- |
| `pnpm release:version X.Y.Z[-beta.N]` | `scripts/release/version.sh` | Writes the one version into every `package.json`, `Cargo.toml` and `Cargo.lock`, and its section into `CHANGELOG.md` |
| (run by `release:version` and `release:publish`) | `scripts/release/notes.mjs <version>` | Prints the version's release notes from the change files in `changes/`; `--write` puts them in `CHANGELOG.md`, `--published` reads them back |
| `pnpm check:version` | same, `--check` | Fails on drift; part of `pnpm verify` |
| `pnpm release:build` | `scripts/release/build.sh` | Builds the Rust `mesa` (rust/mesa-cli) for both arches, the app with it inside as `Contents/MacOS/mesa`, the DMG and update archive into `release/dist`, then runs `release:sign` |
| `pnpm release:sign` | `scripts/release/sign.sh` | Signs, notarises and staples the DMG, then checks Gatekeeper and the entitlements |
| (run by the workflow Linux build) | `scripts/release/linux.sh` | Builds `mesa` for the Linux machine it runs on into `release/linux` |
| `pnpm release:publish` | `scripts/release/publish.sh` | Creates the GitHub Release `v<version>` and uploads every asset |

`vX.Y.Z` is a stable release. `vX.Y.Z-beta.N` is a prerelease on the beta channel, which also replaces `latest.json` on the fixed prerelease `beta`. A release holds `Mesa_X.Y.Z_universal.dmg`, `Mesa_universal.dmg` (the same file under a name that stays the same), `Mesa.app.tar.gz`, `Mesa.app.tar.gz.sig`, `Mesa_X.Y.Z_linux_x86_64.gz` and `Mesa_X.Y.Z_linux_aarch64.gz` each with its `.sig`, `install.sh`, `latest.json` and `SHA256SUMS`. Release notes are the version's section of `CHANGELOG.md`.

## mesa for Linux

`.github/workflows/linux-build.yml` runs `linux.sh` on an x86-64 and an arm64 runner, each in an Ubuntu 22.04 container, whose glibc (2.35) is then the oldest the files run on. Each file has to print its version there. The workflow holds no secret and publishes nothing. The Release workflow calls it, puts both files in `release/linux`, and `build.sh` signs them with the updater's key, each for this version, so `mesa update install` refuses an older release that a feed offers as a new one. They get build provenance as the DMG does. `publish.sh` writes the version and the two checksums into `install.sh` (ADR-0049).

A pull request that changes how the files are made runs the same workflow: that is the dry run. People install with:

```sh
curl -fsSL https://github.com/guillezorrilla/mesa/releases/latest/download/install.sh | sh
```

The files have no sign-in client of Mesa's, as no company rules are read on Linux.

## Release notes

Release notes are written for the people who use Mesa, one change file per pull request, in the common pattern of Changesets and towncrier without either tool. A user-visible pull request adds `changes/<slug>.md`: front matter `type: added`, `changed` or `fixed`, then the note as one paragraph ([changes/README.md](../changes/README.md) has the format and an example of each). The `pr-title` check fails a `feat`, `fix` or `perf` pull request that adds no change file, unless it has the `no-release-note` label; it re-runs when a label is added or removed. `pnpm release:version X.Y.Z` runs `scripts/release/notes.mjs`, which writes the version's section under the title of `CHANGELOG.md`: `## X.Y.Z - <date>`, then `### Added`, `### Changed` and `### Fixed` (empty groups left out), each line `- <note> (#<pr>)`, with the pull request number taken from the squash commit that added the file. A stable release collects every change file and deletes them, in the bump pull request; running it again keeps the section's lines and adds the files merged since, so run it once more right before merging. A beta collects only the files added since the previous tag and keeps them, so the stable release lists everything; running it again writes its section anew. To reword a note, edit its change file before the release, not the bump pull request. A change file that does not read (a bad `type`, no note) stops the release, naming its path. Sections up to 0.2.11 were written from pull request titles and stay as written. `publish.sh` creates the release with the version's section as its notes, and falls back to GitHub's generated notes, grouped by label through `.github/release.yml`, when `CHANGELOG.md` has no section for the version.

The executable carries `CHANGELOG.md` as an asset, so the notes work offline: after an update, the Inbox gets one What's new notice per version installed since the last one seen (CONTEXT.md, Release note), and `mesa whats-new [version]` prints a version's notes.

## One-time setup

1. Enroll in the [Apple Developer Program](https://developer.apple.com/programs/) (99 USD a year).
2. Create a **Developer ID Application** certificate: Xcode > Settings > Accounts > Manage Certificates > + > Developer ID Application. Keep it in the login keychain for releases by hand. For CI, export it with its private key from Keychain Access > My Certificates as `mesa.p12`, with a password.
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

   For releases by hand, in the login Keychain (service `mesa-release`, account = the name). `-w` last makes `security` prompt for the value:

   ```sh
   security add-generic-password -U -s mesa-release -a APPLE_API_KEY -w
   security add-generic-password -U -s mesa-release -a APPLE_API_ISSUER -w
   security add-generic-password -U -s mesa-release -a APPLE_API_KEY_BASE64 -w "$(base64 -i AuthKey_<KEYID>.p8)"
   security add-generic-password -U -s mesa-release -a TAURI_SIGNING_PRIVATE_KEY -w "$(cat ~/.tauri/mesa.key)"
   security add-generic-password -U -s mesa-release -a TAURI_SIGNING_PRIVATE_KEY_PASSWORD -w
   ```

   `RELEASE_TOKEN` is a fine-grained token of the owner's, from github.com/settings/personal-access-tokens/new: repository `guillezorrilla/mesa` only, Repository permissions > Contents: Read and write, one year. The workflow publishes with it because GitHub lets only an actor who may create a protected `v*` tag make a release on it, and on a personal repo the Actions token cannot bypass the `release tags` ruleset. By hand, `gh` uses your own sign-in.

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

   For releases by hand, the same names in the login Keychain, as above.
5. Microsoft, when wanted: an app registration for accounts in any organizational directory, platform Mobile and desktop applications, redirect address `http://localhost/callback`, no secret. `gh secret set MESA_MICROSOFT_CLIENT_ID --env release`.

The secret can be read out of any release, so it is not a secret to rely on, and it never goes in the repository: `pnpm check:client-secret` fails on one. `build.sh` gives it to the compile of `mesa` alone and stops if the compile prints it.

**Changing the secret.** A Google client can have two secrets for a while. Add the new one, put it in the environment, release, wait until people have updated, and only then disable the old one. Try this once before the first release that carries a client. After the old one is off, an older Mesa's hourly check answers `invalid_client`: people go on for their grace time (72 hours unless their company says otherwise), then cannot start a session, and the bar tells them to update Mesa. Nobody is signed out.

**If Google suspends the client**, the same happens to everyone who uses it. Appeal in the Cloud console, and tell companies that they can switch to a client of their own at once (docs/company-sign-in.md): their people then sign in again. A new client of Mesa's needs a release, and everyone signs in again.

### The privacy policy with the first release that has sign-in

`site/privacy.html` says "Signing in, in a coming version" and "will" under Mesa at a company. With the first release that has `mesa sign-in`, put both of its entries in the present and set the date at the top. The owner approves the text before it merges, as a merge publishes it.

## Cut a release with CI

1. Open a pull request titled `chore(release): 0.1.0-beta.2` that runs `pnpm release:version 0.1.0-beta.2` (or `0.1.0`, which also deletes the change files), and review its `CHANGELOG.md` section. The command also rebuilds the static website. Include the updated `site/` pages and the new version page in the bump PR. Right before merging it, run `pnpm release:version` again so the notes hold every pull request merged meanwhile.
2. From `main` at that commit, push the tag: `git tag v0.1.0-beta.2 && git push origin v0.1.0-beta.2`.
3. Approve the `release` environment in the workflow run (Actions > Release > Review deployments).
4. Check the result: `gh release view v0.1.0-beta.2` and `gh attestation verify Mesa_0.1.0-beta.2_universal.dmg -R guillezorrilla/mesa`.

To re-run a release, dispatch the workflow from the tag itself, since the environment deploys from `v*` tags only: `gh workflow run release.yml --ref v0.1.0 -f tag=v0.1.0`. Publishing again replaces the assets.

### Timing a hotfix

Use the same steps for a patch version. Keep the approval page open after tagging. Verification, both Linux builds and the unsigned desktop build start together. The protected job checks the desktop executable's SHA-256 and both architectures, builds the CLI with the sign-in clients, then bundles, signs, notarises, attests and publishes. A manual dispatch fails if its input names a different tag. All jobs build the triggering commit.

For comparison, [v1.6.3](https://github.com/guillezorrilla/mesa/actions/runs/52185105890) took 54 min 20 s before the split. The native check waited 3 s and ran for 22 min 26 s. Both Linux builds finished in under 4 min. The protected job waited 5 min 30 s including approval and ran for 25 min 52 s. Its log shows 11 min 49 s before the frontend build and another 10 min 21 s before bundling. Moving desktop compilation earlier overlaps the latter interval with verification. The CLI compile, approval and Apple processing still count toward the five-minute target.

Use `gh run view <run-id> --json createdAt,updatedAt,jobs` for elapsed time and `gh api repos/guillezorrilla/mesa/actions/runs/<run-id>/jobs` for the gap from each job's creation to its start. The protected job's gap can include both approval and runner wait. Keep those waits in the total. Report p90 as the 18th shortest of 20 completed successful releases, listing failures, cancellations and sample size alongside it.

## Cut a release by hand

On a Mac with the setup above, with `main` checked out at the version commit:

```sh
pnpm install --frozen-lockfile
gh workflow run linux-build.yml --ref main -R guillezorrilla/mesa    # mesa for Linux; wait for it
gh run download <its run id> -R guillezorrilla/mesa --dir release/linux
mv release/linux/*/*.gz release/linux/
pnpm release:build      # builds, signs, notarises (several minutes)
pnpm release:publish    # creates the tag v<version> at HEAD and the release
```

`publish` refuses a commit that is not on `origin/main`. The tag it creates starts the Release workflow, which finds the release already made and builds nothing. A hand release has no provenance attestation, because only the workflow can sign one.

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
