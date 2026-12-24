# Spike: a managed config that device management delivers on macOS

Date: 2026-12-21. Issue: #1380, epic #1378. Outcome for #1381 (the managed layer), #1519 (company-only shares), #1516 and #1518 (sign-in) and #1384 (audit). No code shipped: the prototype lived in a scratch copy of main at 3b7d26b5. Every name in the examples is invented (Lantern Cove, ada@lantern.example).

## Outcome

- **The term is Managed config.** One property list, `/Library/Managed Preferences/com.guillezorrilla.mesa.plist`, for the whole machine, read by the `mesa` binary. The app reads it only through `mesa`.
- **It works from an injected path.** XML and binary files give the same values, `config set` refuses a locked key, and the real app gets what `mesa` answers.
- **It costs about 0.04 ms a start with a file and under 0.001 ms without one.** No whole-command timing moved beyond the noise.
- **It fails closed.** A file that is malformed, a symlink, not root's, or that holds an unknown key stops new work and everything Mesa sends. Running sessions go on and can be seen, attached to and stopped.
- **The rules hold in every profile; the audit sink gets only work** (owner, 2026-12-21).
- **A company-only share uses a company key** that the managed config carries (owner, 2026-12-21).
- **It is a fence and not a lock.** A person with admin rights, an older Mesa, or an agent run outside Mesa gets round it. The list is below.
- **Not proven:** what a real install writes. No profile was installed, nothing was written to `/Library/Managed Preferences`, and no `sudo` or enrolment was used. The steps are at the end.

## Where the file is, and what makes it valid

Apple's [ManagedPreferences](https://developer.apple.com/documentation/devicemanagement/managedpreferences) payload (type `com.apple.ManagedClient.preferences`) sets keys by preference domain. The domain is the app's bundle id, `com.guillezorrilla.mesa`. Mesa reads the file itself and not through `CFPreferences`, which also answers values the person set with `defaults write`. No Apple statement about the path was found, so that is the first thing a real install must show. orca reads the same folder ([its docs](https://orca.dev/docs/managed-configuration)).

The rule. The file's own checks are made on the opened file and not on its path, so it cannot be swapped between the check and the read:

1. Opened without following a symlink and without blocking on a pipe. No such file means no managed config, and today's behaviour byte for byte.
2. A regular file, owned by root, that group and others cannot write, of 1 MiB at most.
3. Its folder is a real folder, owned by root, that group and others cannot write.
4. It parses as a property list whose top is a dictionary. Dates, data and UIDs are refused, since no key takes one.
5. Keys that start with `Payload` are device management's own and are ignored. Any other key must be known and of the right type.
6. `vault` and `keys` make it invalid.

**An unknown key makes the file invalid.** A misspelled `sharing.enabeld` would otherwise leave sharing on with nobody told. The cost: a key that is new in one version locks every Mac on an older one. The error names the key and says that this Mesa may be older than it, and the administrator's page says to update the app before using the key.

**Only the machine-wide file counts.** Device management can also write `/Library/Managed Preferences/<user>/`, for one user. Apple keeps the two apart as a device channel and a user channel ([deployment guide](https://support.apple.com/guide/deployment/depc0aadd3fe/web)). Reading both would need a rule for which one wins, and the per-user one is not there for another user of the same Mac. When only the per-user file exists, Mesa is unmanaged and `doctor` fails with "delivered to the user channel; deliver it to the device channel".

**A removed file means unmanaged.** Mesa cannot tell a file that was removed from one that was never there. A note that there was one would be a file the person can delete. Whether the profile can be removed is device management's to decide.

## What stands above what

1. The managed config.
2. The project's `mesa.yaml` (ADR-0013).
3. The profile's `config.yaml`.
4. Mesa's defaults.

A managed value replaces a leaf: a managed `sharing.store` leaves the person's `sharing.enabled` alone. A list is replaced whole. A flag on the command line that asks for something else is refused with `managed_blocked`, never ignored without a word.

**The rules hold in every profile on the Mac** (owner, 2026-12-21). Otherwise a second profile would be the way round them. So a personal profile on a company Mac also has the company's agents, flags and limits on what leaves.

## The hand run

The prototype is about 200 lines: `profile/managed.rs` (the read, the checks, the overlay), the overlay in `profile/config.rs` `read`, one gate in `cli/dispatch.rs` before `Step::Run`, a refusal in `config set`, and a `managed` check in `doctor`. `$M` is its debug binary, `$S` the scratch folder, `HOME` a throwaway one. The profile's own `config.yaml` says `agents.claude.skipPermissions: true`, and its shares go to Mesa's store.

The file, in short. The binary one was made from it with `plutil -convert binary1`:

```xml
<dict>
	<key>PayloadUUID</key><string>11111111-2222-4333-8444-555555555555</string>
	<key>org</key>
	<dict>
		<key>id</key><string>lantern-cove</string>
		<key>name</key><string>Lantern Cove</string>
		<key>person</key><string>ada@lantern.example</string>
	</dict>
	<key>agents</key>
	<dict>
		<key>allowed</key><array><string>claude</string></array>
		<key>claude</key><dict><key>skipPermissions</key><false/></dict>
	</dict>
	<key>guardrail</key><string>strict</string>
	<key>sharing</key>
	<dict>
		<key>enabled</key><true/>
		<key>store</key><string>own</string>
		<key>bucket</key><dict>...kind, endpoint, bucket, region, prefix...</dict>
	</dict>
</dict>
```

### Reading it

The output is cut to the fields that matter.

```console
$ $M config --json
{"agents": {"claude": {"skipPermissions": true}, ...}, "sharing": {"enabled": true, "store": "mesa"}}

$ MESA_TEST_MANAGED_CONFIG=$S/fx/xml/com.guillezorrilla.mesa.plist $M config --json
{"agents": {"claude": {"skipPermissions": false}, ..., "allowed": ["claude"]},
 "sharing": {"enabled": true, "store": "own", "bucket": {"kind": "s3", "endpoint": "https://s3.eu-west-1.amazonaws.com", "bucket": "lantern-cove-shares", "region": "eu-west-1", "prefix": "mesa-shares/"}},
 "managed": ["org.id", "org.name", "org.person", "agents.allowed", "agents.claude.skipPermissions", "guardrail", "sharing.enabled", "sharing.store", "sharing.bucket.kind", ...]}

$ MESA_TEST_MANAGED_CONFIG=$S/fx/bin/com.guillezorrilla.mesa.plist $M config --json
(the same values; only the order of the keys differs)

$ MESA_TEST_MANAGED_CONFIG=$S/fx/xml/com.guillezorrilla.mesa.plist $M config set agents.claude.skipPermissions true --json
{"ok":false,"error":{"code":"usage","message":"agents.claude.skipPermissions is managed by your company and cannot be changed here"}}
exit 2
$ MESA_TEST_MANAGED_CONFIG=$S/fx/xml/com.guillezorrilla.mesa.plist $M config set agents '{}' --json
{"ok":false,"error":{"code":"usage","message":"agents is managed by your company and cannot be changed here"}}
exit 2
```

`shasum` of `config.yaml` is the same before and after the refused set. A second profile (`MESA_PROFILE=second`) and a second `HOME` both answer `skipPermissions: false` and `store: own`.

### Each broken file

The code is `managed_invalid` and the message starts "the managed config cannot be used:".

| File | The rest of the message |
| --- | --- |
| cut short | `... is not a property list: UnclosedXmlElement (offset 20)` |
| a symlink to a good one | `... is a symlink` |
| mode 0666 | `... can be written by others than its owner` |
| another owner (a root file where the test expects the person's) | `... is owned by user 0, not 501` |
| sets `vault` | `vault may not be managed` |

With the file cut short, `--version`, `update --help` and `sessions --json` answered as always; `doctor --json` had `{"name":"managed","ok":false,"state":"invalid","hint":"... is not a property list ..."}`; a `PostToolUse` hook answered `{"recorded":true}`; `config`, `projects` and `share list` were refused.

### A running mesa serve

One `mesa serve` was started with no file, and the file was changed under it:

```console
no file                  {"skipPermissions": true}
same server, file put    {"skipPermissions": false}      (over stdin and over the Command socket)
same server, file broken {"code": "managed_invalid", ...}
same server, file gone   {"skipPermissions": true}
```

It holds no stale value, because it runs each call as a new process of the same binary (`serve/call.rs`). The processes that live long and decide for themselves can hold one: `phone serve`, `slack serve`, a structured chat's `host`, `chat --follow`, `wait`, and the app's own copy of the config. They must read again at each decision, which at 0.04 ms needs no watcher. The app may show an old value for a while, but it acts through `mesa`, which refuses.

### The app

The real app's React code ran in headless Chromium with the `verifier-app` harness, over the prototype's binary, on the throwaway profile. `drive.mjs` is a short Playwright script that opens the page and Settings, prints each answer to `config`, and takes a screenshot:

```console
$ cd apps/desktop && HOME=$S/h MESA_HARNESS_PROFILE=default MESA_TEST_MANAGED_CONFIG=$S/fx/xml/com.guillezorrilla.mesa.plist \
    node node_modules/vite/bin/vite.js --config node_modules/.mesa-harness/vite.config.mjs &
$ node drive.mjs
config answers {"claude":{"skipPermissions":false},"store":"own","managed":13}
$ grep config node_modules/.mesa-harness/bridge.log | sort | uniq -c
   8 REAL --json config -> 0
```

With no file the same run printed `{"claude":{"skipPermissions":true},"store":"mesa"}`. With the broken one the bridge logged `--json config -> 1` and `--json sessions ... -> 0`.

| Managed file | What the app got from `mesa config --json` | What it showed |
| --- | --- | --- |
| none | `skipPermissions: true`, `store: mesa` | as today |
| the XML one | `skipPermissions: false`, `store: own`, 13 managed keys | Settings, Coding Agents: Skip permissions reads "Use native config" and still looks editable |
| the broken one | `managed_invalid` | the reason, "Retry projects", and the board, whose session list still answered |

So the values reach the app with no code of its own. Showing them as locked, and one clear screen for a broken file, are #1384's. The packaged app was not run.

## What it costs

Release builds, an Apple silicon Mac, a warm cache. Main against the prototype, 300 runs each, interleaved: the median, the 90th percentile in brackets, and the median instructions retired (`/usr/bin/time -l`).

| Command | main | prototype, no file | XML file | binary file |
| --- | --- | --- | --- | --- |
| `mesa --version` | 6.22 ms (6.75), 46.6 M | 6.02 ms (6.66), 46.7 M | 5.97 ms (6.56), 46.6 M | 5.93 ms (6.56), 46.7 M |
| `mesa config --json` | 7.56 ms (8.11), 63.1 M | 7.36 ms (8.03), 63.0 M | 7.45 ms (8.02), 65.4 M | 7.47 ms (8.10), 65.4 M |
| `mesa hook claude`, in a session | 7.00 ms (7.64), 54.2 M | 6.78 ms (7.33), 54.3 M | 6.91 ms (7.54), 55.3 M | 6.87 ms (7.49), 55.2 M |
| `mesa hook claude`, outside Mesa | 5.30 ms (5.97), 38.3 M | 5.05 ms (5.75), 38.3 M | 5.08 ms (5.91), 38.3 M | 5.10 ms (5.82), 38.4 M |
| `config --json` by the Command socket (300 calls) | 6.98 ms (7.53) | 6.87 ms (7.52) | 6.96 ms (7.59) | 7.06 ms (8.10) |

The read alone, 20,000 times in one process: no file 0.5 us (99th percentile 0.6), XML 39.5 us (56.8), binary 36.4 us (99.9). The differences between the columns are noise; the prototype is not faster than main. The instruction counts show the cost: none with no file, 1 to 2.4 million with one where the file is read.

- The binary measured is the prototype with the test path compiled in. The build without it, which would ship, was run only to show that it ignores the variable. It is 141 KB larger than main's, for the `plist` crate.
- **The Command socket has no client on main.** `serve/socket.rs` and `serve/server.rs` hold the server's half, and no `mesa` start forwards its call there. The socket row was measured with a small client that speaks its protocol. Each such call still starts a process, so it still reads the file.

**Where the read lives.** Once in a process, on first use, from the gate in `cli/dispatch.rs` just before a command runs. `--version`, `--help`, usage errors and an agent hook outside a Mesa session are answered earlier and never read it. #1381 adds a test that walks the command list, to show that no command skips the gate; the spike did not check every one.

## When the file is broken

This follows what the owner asked for sign-in: a locked Mesa must not lose anyone's work. It is a default taken from that, and not a separate choice of the owner.

| Still works | Refused with `managed_invalid` |
| --- | --- |
| `mesa doctor`, `--help`, `--version` | Starting, resuming, forking, adopting, queueing, or sending to a session |
| Seeing sessions: `sessions`, `show`, the board | Skill runs, automations, bots, Slack asks, the phone |
| `attach`, `stop`, `interrupt` | Every change of a setting |
| Hooks and the status line, which only record | Everything Mesa sends, the update check included |

- Running sessions keep running with the settings they started with, and a person attached to one can type to it.
- **What an agent itself sends to its provider goes on.** Mesa does not carry that traffic and does not stop it.
- The command gate is not enough by itself. A hook may ask a Decision model for advice, start a vault capture or deliver a queued prompt, so the owners of sending (`shared/net/http.rs`) and of starting an agent (`agents/`, `sessions/run/`) also refuse while the file is invalid. The prototype did not do this, and its gate let whole families through (`update`, `sessions`) where #1381 names each command.
- Several readers of the config turn an error into "nothing set" (`channel` in `release/update.rs`, `hooks/command.rs`, `decisions/`). An invalid file must not reach them as an empty one, which is why the check is at the gate and at those owners, and not only in `config::read`.
- The desktop app's updater asks `mesa` before it checks or downloads.

## Tests, with no way round it in a release build

The path and the expected owner are one parameter, `{path, owner}` (ADR-0008). Unit tests pass a temp file and their own user id. The app cases run the built binary and need a variable, which exists only under `#[cfg(debug_assertions)]`, as `MESA_TEST_BASE_URL` in `shared/net/http.rs` does today.

```console
$ MESA_TEST_MANAGED_CONFIG=$S/fx/xml/com.guillezorrilla.mesa.plist $RELEASE config --json   # "skipPermissions": true, no "managed": ignored
$ MESA_TEST_MANAGED_CONFIG=$S/fx/bad/m.plist $RELEASE config --json                          # exit 0: ignored
$ strings -a <binary> | grep -c MESA_TEST_MANAGED_CONFIG                                     # release 0, debug 1
```

#1381 keeps the `strings` check in CI on the release binary. There is no `--managed-config` flag and no documented variable.

## What it stops and what it does not

It stops a person, a project, a profile or an agent from changing a managed value through Mesa.

| Way round it | Stopped? |
| --- | --- |
| `config.yaml`, `mesa.yaml`, a command-line flag, Settings | Yes. |
| Another profile, `MESA_PROFILE`, another `HOME` | Yes. The path is absolute; both were run. |
| `MESA_BROKER_URL`, and any other endpoint from the environment | Once #1381 ignores them while a managed config exists. The Broker is then `broker.url`, or Mesa's own when that is not set. The launchd jobs copy the variable today (`shared/launch_agent.rs`) and must not. |
| `MESA_CLI`, which makes the app run another binary, in release builds too (`src-tauri/src/bridge.rs`, `follow.rs`, `server.rs`) | Once #1381 limits it to debug builds. |
| `~/.curlrc`, which can set a proxy or turn off certificate checks for every request Mesa makes with curl | Once `shared/net/http.rs` passes `-q`. Checked: `curl -K -` sent a user agent set in `.curlrc`, and `curl -q -K -` did not. Someone behind a proxy set there would lose it, so `-q` is used only while a managed config exists. |
| The per-user managed folder | Yes: not read, and `doctor` says so. |
| A running `mesa serve` | Yes: it holds no value. The long-lived processes, once they read at each decision. |
| An older Mesa, from before this layer | **No.** It never looks. The company removes it with device management. |
| A Mesa the person built or changed | **No.** The code is public. Only a rule on which programs may run stops it. |
| `claude` or `codex` run in a plain terminal | **No.** Mesa governs what it starts. |
| The agent's own settings turning permission checks off | **No.** Mesa's `false` keeps its own flag away and does not override the agent's file. |
| Another `claude` first on the `PATH` | **No.** |
| Editing the vault, the session records or the usage ledger | **No.** They are the person's files. A sink keeps what was sent before the edit. |
| A person with admin rights | **No.** Root can change the file, and remove Mesa. |

So a company that needs a real limit on an agent also sets the agent's own managed settings, which win over the person's: Claude Code's `permissions.disableBypassPermissionsMode` ([settings](https://code.claude.com/docs/en/settings)), and Codex's `requirements.toml`, by file or by device management, with `allowed_approval_policies` and `allowed_sandbox_modes` ([managed configuration](https://developers.openai.com/codex/enterprise/managed-configuration)). The administrator's page says this first.

Apple says that since macOS 10.15 "users can never remove MDM profiles, not even the admin" ([TopLevel](https://developer.apple.com/documentation/devicemanagement/toplevel)). One installed by hand can be removed by who knows a local administrator's name and password ([deployment guide](https://support.apple.com/guide/deployment/depc0aadd3fe/web)). An admin still has root.

**The file is not a secret.** Every program that runs as the person can read it, an agent included. It never holds a token, a bucket's access key, or a model's key.

## The keys

A key that `config.yaml` also has keeps its name, place and form there, checked by the same schema (`profile/config.rs`), so a value is valid in both or in neither. A key only in the managed file has its own check and is never laid over the profile, even where the two share a parent, as `slack.enabled` and `sharing.audience` do.

### Profile keys that may be managed

| Area | Keys |
| --- | --- |
| Agents | `defaultAgent`; `agents.claude.skipPermissions`; `agents.codex.approvalPolicy`, `.sandbox`, `.bypass`; `agents.antigravity.skipPermissions`, `.mode`, `.sandbox`; `run.permissionMode`, `run.allowedTools` |
| What leaves | `sharing.enabled`, `sharing.store`, `sharing.bucket.*`; `update.channel`; `decisions.model`, `.threshold`, `.experimental`, `.cloudflareAccount`; `usage.polling.claude`, `.codex`; `usage.limits.antigravity`; `phone.push` |
| Logs | `logs.gcp`, `logs.cloudTab`, `logs.mask`, `logs.prodAsk`, `logs.askModel`, `logs.fixProjects` |
| Sessions | `sessions.log`, `.guidelines`, `.coordinatorAllows`, `.continueAfterLimit`, `.prEvents`, `.childReports`, `.sleepAfterMinutes`, `.workerSleepMinutes`, `.autoName` |
| Spending | `usage.dailyAlertUsd`, `.weeklyAlertUsd`, `.monthlyAlertUsd`, `.limitWarnAt`, `usage.prices` |
| Git | `git.commitMessageRecipe`, `git.pullRequestRecipe`; `worktrees.base`, `.fetch`, `.deleteBranch`, `.cleanupAfterDays` |
| Knowledge | `skills`, `vaultCapture` |

### Keys that may never be managed

- `vault` and `keys`: whose notes they are, and the names of the person's secrets.
- Commands: `worktrees.setup`, `.setupWhile`, `.teardown`, `editor.external`. A managed one would run a program as every person, and a company that wants that has device management.
- `slack`: the ids of the person's own Slack app and who may ask. Slack is allowed or not by `slack.enabled` below, which is the one key of it a file may hold.
- The person's own look and state: `appearance`, `terminal`, the rest of `editor`, `shortcuts`, `sidebar`, `projects.sort`, `grid`, `application`, `notifications`, `onboarding`, `logs.panel`, `.views`, `.recentProjects`, `.starredProjects`, `worktrees.location`, `.customRoot`, `.sparseDirectories`, `.carry`, `sessions.statusLineCost`, `.reportHoldSeconds`, `.keepAwake`, `.botView`, `phone.awayAfter`, `.finished`.

Any of them in the file makes it invalid, with "may not be managed". Moving one to the first list later breaks nobody.

### Keys only in the managed file

| Key | What it does |
| --- | --- |
| `org.id`, `org.name` | The company, for records and for "Managed by". |
| `org.person` | Who uses this Mac, filled in by device management. |
| `agents.allowed` | The agents that may start: `claude`, `codex`, `antigravity`. |
| `guardrail: strict` | Every project is strict. `strict` is the only value, so a company cannot loosen a project. |
| `broker.url` | The Broker every caller uses. `https` only. |
| `update.check` | `false`: no check and no download. |
| `installs` | `false`: no install count, for when Mesa sends one. |
| `feedback` | `false`: `mesa feedback` is refused. |
| `decisions.models` | `false`: rules only, and no text goes to a Decision model's provider. |
| `phone.pairing` | `false`: no pairing, and the phone's listener stops. |
| `slack.enabled`, `bots.enabled` | `false`: none is made, and the ones there do not run. |
| `logs.cloud` | `false`: no Cloud Logging, Error Reporting or Monitoring call. |
| `sources.allowed` | The kinds that may connect: sources, tickets and web pages. An empty list allows none. |
| `forges.enabled` | `false`: Mesa itself runs no `gh` or `twg`. |
| `tools.install` | `false`: Mesa runs no `brew install`. |
| `headless.enabled` | `false`: Mesa starts no agent by itself (auto-name, git text, vault capture, Logs Ask). |
| `sharing.audience: company`, `sharing.companyKeys` | Every new share is for the company only. See Shares. |
| `signIn.required`, `.provider`, `.companies`, `.offlineGraceHours`, `.issuer`, `.clientId`, `.clientSecret`, `.port` | Company sign-in, #1516. `provider` is `google`, `microsoft` or `oidc`. `companies` is a list: Google's `hd`, Microsoft's `tid`. `offlineGraceHours` is 1 to 720, and 72 when absent. `issuer` and `clientId` are needed for `oidc`; for the other two Mesa ships its own client, and a company may put its own here. `clientSecret` is for its own client at Google, and is never printed; `port` fixes the port of the address a sign-in comes back to, 1024 to 65535. `google` and `microsoft` need `companies`. [docs/company-sign-in.md](../company-sign-in.md) says how to use them. |
| `library.enabled` | `false`: no Company library is used, joined or started, and the Skills of one that is joined are off, from the app's next look for an agent that Mesa did not start. |
| `library.invitation`, `library.profiles` | The company's library, as the invitation `mesa library invite` gives, and the profiles that are in it. See below. |
| `audit.sink`, `audit.profiles`, `audit.projects` | Where the records go, and which ones. See below. |

`slack.enabled`, `bots.enabled`, `logs.cloud`, `sources.allowed`, `forges.enabled`, `tools.install` and `headless.enabled` were in no issue. Without them "turn off what leaves" would miss much of what Mesa sends today.

### Which records the audit sink gets

Decided by the owner on 2026-12-21: **only work records, never a personal profile's.**

- `audit.profiles` is a list of profile names, such as `work`. A sink without it is an invalid file.
- `audit.projects`, a list of registered project names, may narrow that further. It never widens it: a listed project in a profile that is not listed is not sent.
- **When no profile on the Mac has a listed name, nothing is sent**, and `doctor` says so: "the audit sink is for the profile work, and this Mac has none".
- **The gap this accepts:** work done in a personal profile is not in the company's log. Nor is work in a profile the person renamed, which `doctor` on that Mac shows. The rules still hold in both.
- `default` is the name of everyone's first profile. A company that lists it gets whatever the person does there, so the administrator's page says to choose another name and have people make that profile.
- A person's own `mesa audit export` stays possible for any profile. It writes to a folder they choose and sends nothing. The sink keeps a cursor of its own, so such an export never makes the sink skip a line.
- The sink goes by the profile written in each record and not by the vault it was read from, since two profiles can name one vault.

### The company's library

- `library.invitation` names the repository and the first version. Which way its changes are approved follows from that version (ADR-0042). It is no secret and gives no access: each person still signs in at the host.
- `library.profiles` lists the profiles that are in it, as `audit.profiles` does, so a company's Skills reach no personal profile by themselves. An invitation without it is an invalid file.
- A listed profile joins by itself at the app's next look, within five minutes, or beside the next session's start. The Inbox says so once. Its person cannot leave it, and can still switch one Skill off.
- No profile on the Mac may join another library or start one. A profile that is not listed keeps one it joined before, and may join the company's by hand.
- With another invitation in the file, a listed profile goes over to it by itself. That is how a company gets a new start when the owner of a signed library is lost, or when someone took the repository over. Until it can be joined the Mac keeps the version it has and takes nothing new from the old one.
- Why a profile is not in it yet shows in `mesa library status`, `mesa doctor` and Settings. When no profile on the Mac has a listed name, `doctor` says so.
- **What this trusts:** whoever writes the managed config decides whose instructions reach the agents on every Mac.

### How the person's value gets into the file

| Product | What the administrator writes | Source |
| --- | --- | --- |
| Jamf Pro | `$EMAIL`, `$USERNAME`, `$FULLNAME` | [Payload variables](https://learn.jamf.com/r/en-US/jamf-pro-documentation-current/Payload_Variables_for_macOS_Configuration_Profiles): "into any text field when creating a configuration profile". It was not found whether an uploaded property list counts. |
| Intune | `{{mail}}` or `{{userprincipalname}}`, in a custom profile on the device channel | [Custom settings](https://learn.microsoft.com/en-us/intune/intune-service/configuration/custom-settings-macos), and [the tokens](https://learn.microsoft.com/en-us/intune/intune-service/apps/app-configuration-policies-use-ios). The [preference file](https://learn.microsoft.com/en-us/intune/intune-service/configuration/preference-file-settings-macos) kind does not say that it fills tokens, so use the custom one. |
| Iru (Kandji) | `$EMAIL` | [Global variables](https://docs.iru.com/en/endpoint/library/library-items-profiles/global-variables) |
| Fleet | `$FLEET_VAR_HOST_END_USER_IDP_USERNAME` | [Fleet variables](https://fleetdm.com/guides/fleet-variables) |

None was run. Intune does not check a token and leaves a wrong one as it was typed. So a value that still looks like a variable (it starts with `$`, or holds `{{`) counts as no person: `doctor` warns, records carry the org alone, and Mesa does not lock, because the rules themselves are whole. The value is what device management says, not proof of who is at the keyboard. A signed-in person (#1516) replaces it.

## What Mesa sends off the Mac today, and the key for each

From the code on main at 3b7d26b5.

| What | Where to | Owner in the code | Managed key |
| --- | --- | --- | --- |
| Source sign-in and token refresh | the Broker | `sources/fetch.rs` | `broker.url`; `sources.allowed` |
| Feedback | the Broker | `doctor/feedback.rs` | `feedback: false` |
| Phone pairing, relay and push | the Broker | `phone/pair.rs`, `phone/protocol/mailbox.rs`, `phone/push.rs` | `phone.pairing: false`; `phone.push`; `broker.url` |
| Phone, direct | paired devices, through a listener on every address of the Mac | `phone/serve/direct.rs` | `phone.pairing: false` |
| Shares in Mesa's store | the Broker | `sessions/share/store.rs` | `sharing.enabled: false`, or `sharing.store: own` |
| Shares in an own bucket | S3 or Google Cloud Storage | `sessions/share/bucket/` | `sharing.enabled: false`, or `sharing.bucket.*` |
| Reading a share someone sent | the Broker, or the bucket the link names | `sessions/share/` | `sharing.enabled: false` |
| Update check, revoked list, download | GitHub releases | `release/update.rs`, `src-tauri/src/updater.rs` | `update.check: false`; `update.channel` |
| Install count | nowhere: **no code on main sends it** | `release/installs.rs` keeps the id and the switch | `installs: false` |
| Decision models | `api.typesafe.ai` (Jev), `api.cloudflare.com` (CLEF) | `decisions/systemone.rs` | `decisions.models: false`; `decisions.model` |
| Usage polling, Claude | `api.anthropic.com`, with Claude Code's own sign-in | `usage/claude_poll.rs` | `usage.polling.claude: off` |
| Usage polling, Codex | OpenAI, through Codex's own app server | `usage/polling/codex_account.rs` | `usage.polling.codex: off` |
| Usage limits, Antigravity | Google | `usage/polling/antigravity_poll.rs` | `usage.limits.antigravity: off` |
| Slack asks and answers | `slack.com` and its socket | `slack/` | `slack.enabled: false` |
| Sources and tickets, some of them writes | Atlassian, Notion, ClickUp, Linear, GitHub | `sources/calls.rs`, `tickets/` | `sources.allowed` |
| A web page to import | the page's host | `sources/items/web_page.rs` | `sources.allowed` |
| Cloud Logs | Google Cloud, through `gcloud` and two APIs | `logs/` | `logs.cloud: false`; `logs.gcp` |
| Pull requests and builds | GitHub, Bitbucket and Jira, through `gh` and `twg` | `prs/`, `pr_events/`, `automations/triggers/forges.rs`, `bots/advisor/`, `sessions/board/pull_requests.rs`, `doctor/run.rs`, `git/` | `forges.enabled: false`, in all of them |
| `git` fetch, pull, push and clone | the project's remotes | `git/sync.rs`, `projects/clone.rs`, `worktrees/create/` and `worktrees/apply.rs`, `prs/review_start.rs` | `worktrees.fetch` for the fetch before a new worktree; `forges.enabled: false` for a review's. **The rest has no key**: they are acts of the person on a remote the project already has, and the company controls the remote. |
| The Company library | its repository, at GitHub or Bitbucket | `library/` | `library.enabled: false`; `library.invitation` names the one it may be |
| Installing a missing tool | Homebrew, through `brew install`, on a click or `mesa doctor install` | `doctor/run.rs` | `tools.install: false` |
| Agent runs Mesa starts by itself | the agent's provider | `sessions/native/auto_name.rs`, `sessions/run/skill.rs` | `headless.enabled: false`; `vaultCapture`; `agents.allowed` |
| Bots and automations, which start agents | the agent's provider | `bots/`, `automations/` | `bots.enabled: false`; `agents.allowed` |
| The app's browser | the page the person opens | `src-tauri` | none: it is a browser |
| A machine Mesa makes at a cloud | Google, Amazon or Microsoft, through its own program; `checkip.amazonaws.com` for this Mac's address | `machines/cloud/` | none: only a person's Create, let-in or delete |
| Audit export | the company's sink | #1384, not built | `audit.sink` |

- An agent's own traffic to its provider, and what an agent runs in its shell (`git push`, `curl`), is not Mesa's and is not covered.
- **The install count.** ADR-0026 describes a daily ping, `MESA_NO_INSTALL_PING`, and an erase on `off`. On main nothing calls the Broker's `/installs` routes, no code reads the variable, and `off` changes the local switch alone. The key exists so that a company's file already covers it. Nothing was fixed here.
- `mesa doctor` gets one `egress` row for each line, with its address or `off`, and whether it is managed.

## Shares

### Off, or only the company's bucket

Written as YAML to be short; the file is a property list.

```yaml
# No share is made or opened on this Mac:
sharing: { enabled: false }
```

```yaml
# Shares go to the company's bucket alone:
sharing:
  store: own
  bucket: { kind: s3, endpoint: "https://s3.eu-west-1.amazonaws.com", bucket: lantern-cove-shares, region: eu-west-1, prefix: mesa-shares/ }
```

- The bucket is named by its five fields, managed together or not at all; a part of them is an invalid file. A share in Mesa's store, in another bucket, or by a project's `sharing.store` that says otherwise is then refused with `managed_blocked`. A project may still turn its own sharing off.
- **The bucket's access key is never in the managed file.** Each person gives it to Mesa once and it stays in the Keychain, as today. One in the file is an unknown key, which makes it invalid.
- **Shares already made are not changed.** Their links open until they end, 30 days at most in Mesa's store and 7 in a bucket, or until the person removes them. Removing is allowed under every rule, also while sharing is off; only a broken file stops it, with everything else Mesa sends. `doctor` lists the ones the rules would now refuse.
- Updating such an older share is refused, since that sends new text to the old place. The message says to make a new one.
- Found on the way: `Place::of` (`share/place.rs`) refuses to remove a share whose bucket is not the one set now, and the Keychain holds one bucket key. Once a company pins its bucket, a share in the person's former one could not be removed while its link still opens. #1381 keeps a Keychain entry for each bucket until its last share is gone.

### Only people in the company

A pinned bucket decides where the bytes are and not who reads them: a signed link opens for anyone who has it. Amazon calls such links "bearer tokens" ([presigned URLs](https://docs.aws.amazon.com/AmazonS3/latest/userguide/using-presigned-url.html)), and Google says "Anyone who knows the URL can access the resource until the expiration time" ([signed URLs](https://docs.cloud.google.com/storage/docs/access-control/signed-urls)).

| | A. Company key | B. Bucket only the company's network reaches | C. Company sign-in |
| --- | --- | --- | --- |
| How | The managed config carries a key. A share needs it and the link's own. | The company's bucket policy refuses requests from elsewhere, signed links too. | The reader signs in before the bytes are given. |
| Who checks | Nobody has to: without the key the bytes do not open. | The bucket. | The company's cloud (AWS or Google federation), or a gate the company runs. **A sign-in checked only on the reader's Mac protects nothing**, because the link already gives the bytes and the key. |
| A forwarded link, outside | Stopped. | Stopped, unless that person is on the network. | Stopped. |
| A person who left | Stopped when their Mac is wiped. Not stopped if they copied the key: it opens any link they have that was sealed with it. | Stopped when their network access ends. | Stopped when their account is disabled, after a session already open. |
| One leaked key | The company key alone opens nothing: each share still needs its link. A link alone opens nothing. | A leaked link is useless off the network. | A leaked link is useless. |
| A Mac outside the company | Cannot read. | Can, on the VPN. | Can, for a valid person, unless the provider checks devices. |
| A plain browser | No. | Yes, on the network, with the bucket's CORS rule. | Only with a sign-in page, which is not built. |
| The company sets up | One random value in the file it already delivers. | A bucket, its network rule, an access key for each person, a VPN. | An app at its provider, and federation or a gate. |
| Mesa can force it | Yes. | Partly: it pins the bucket and cannot prove the network rule. | Yes, once built. |

For B, Amazon documents that a policy on the network applies to signed links. Google documents IP rules for buckets ([IP filtering](https://docs.cloud.google.com/storage/docs/ip-filtering-overview)), and no statement about signed links was found. Cloudflare R2's signed links "cannot be used with custom domains" ([docs](https://developers.cloudflare.com/r2/api/s3/presigned-urls/)), so a sign-in page on a domain in front of the bucket does not cover them. None of the three stops a person inside from copying the text.

A was recommended: it needs no VPN, server or sign-in, works in both stores, and Mesa can force it. **The owner chose A on 2026-12-21.** B and C are not chosen now; a company may add B on its own side, since A works in any bucket. The Decision model abstained (jev-1.13.0, margin 0.13): A 0.35, C 0.31, B 0.25, defer 0.09.

### The company key

- `sharing.companyKeys` is a list of 1 to 5 values, each 32 random bytes in base64 (`openssl rand -base64 32`). The first one seals; all of them open. With a key in the file a person can choose "company only". `sharing.audience: company` makes every new share so, and asking for another, or updating an older open share, is `managed_blocked`. An `audience` with no key is an invalid file.
- It works in Mesa's store and in the company's bucket, because it changes only what is sealed.
- **The seal has two layers.** Inside, the bundle is sealed with a key made from the company key and the link's key (HKDF-SHA256). Outside, `{version: 2, company: <key id>, sealed}` is sealed with the link's key, as every share is today. The link keeps its form, and the store sees nothing new, not even that the share is for a company. The key id is the start of a hash of the company key, and only who has the link sees it.
- **Why two layers:** a Mesa of today opens the outer one, finds version 2, and says "this share was made by a newer Mesa: update Mesa to open it" (`share/opening/received.rs`); the browser page of today says the same (`site/share/open.js`). A new form of link would read there as no share link at all.

| Who opens it | What they are told |
| --- | --- |
| A Mac with the key | The share, like any other. |
| A Mac with no company key | "This share is for people in the company that made it. Open it in Mesa on a Mac that company manages." |
| A Mac with another company's key, or without this one yet | The same, and "If this is your company's Mac, its key may have changed: ask your administrator." |
| A plain browser | It cannot read such a share: "This session is shared with people in one company. Open it in Mesa on your company Mac", with the button that opens the app. |

#1379 chooses the final words. None of them says that the share is broken, and none names the company.

**Changing the key without cutting anyone off.** Macs get a new file over hours or days, so a new key must be able to open before it seals:

1. Deliver `[old, new]`. Everyone still seals with the old one, and can now open both.
2. When device management shows that every Mac has it, deliver `[new, old]`. New shares use the new key.
3. After the longest life of a share, 30 days in Mesa's store or 7 in a bucket, deliver `[new]`.

After a leak, or when someone leaves on bad terms, start at step 2 and accept that a Mac without the file yet cannot open the newest shares for a while. Shares sealed with the old key stay readable to who has that key and their links, until they end or are removed: a new key does not seal them again.

The company key is a fence round the company and not a secret between its people, since every program of theirs can read the file. Mesa never puts it in a link, argv, a receipt, a log, the vault or a request, and `mesa config --json` prints only how many there are.

## Draft: the CONTEXT.md entry

> ## Managed config
>
> The company's settings for Mesa on one Mac, which its device management delivers: the property list `/Library/Managed Preferences/com.guillezorrilla.mesa.plist`, owned by root and read by `mesa` alone (`profile/managed.rs`). It has the shape of `config.yaml` and some keys of its own (`org`, `agents.allowed`, `guardrail`, `audit`, `signIn` and others). Its values win over the project's and the profile's, in every profile, and nobody changes them from Mesa: setting one is a usage error, and an act they forbid is `managed_blocked`. `mesa config --json` lists its keys under `managed`. A file that is malformed, a symlink, not root's or holds an unknown key is `managed_invalid`: nothing new starts and Mesa sends nothing, while running sessions go on and can be seen, attached to and stopped. Its only secret is the company key for shares. It does not stop a person with admin rights, another Mesa, or an agent run outside Mesa.
> Not: policy, Guardrail, Profile, Project override, an agent's own managed settings.

## Draft: the ADR

> # ADR: A managed config from device management stands above the profile
>
> Status: proposed. Date: 2026-12-21. Evidence: docs/spikes/managed-config.md.
>
> ## Context
>
> A company must decide which agents run, with which flags, and what leaves each Mac, with no Mesa server (#1378). A setting the person can edit does not decide that.
>
> ## Decision
>
> - The managed config is one property list for the machine, at `/Library/Managed Preferences/com.guillezorrilla.mesa.plist`. Mesa reads the file itself, and trusts it only as a regular file that root owns and only root can write, in such a folder. The per-user folder is not read.
> - It stands above the project, the profile and the command line, in every profile. It may hold the keys the spike lists; `vault`, `keys` and commands never.
> - It is read once in each process, at the gate before a command runs. A process that lives long reads again at each decision.
> - It fails closed, on an unknown key too. Nothing new starts and Mesa sends nothing; running sessions go on, and can be seen, attached to and stopped.
> - No variable, flag or setting names another path in a release build. While a managed config exists, endpoints from the environment are ignored.
> - The audit sink gets only the records of the profiles the file names. Nothing is sent when none matches.
> - The company key for shares is in the file. No other secret is.
>
> ## Consequences
>
> - No file costs nothing measurable; a file costs about 0.04 ms a start.
> - An administrator updates Mesa before using a key that is new.
> - It does not stop a person with admin rights, an older or changed Mesa, or an agent run outside Mesa. The agents' own managed settings are needed beside it.
> - Work done in a personal profile follows the rules and is not in the company's log.
> - `plist` becomes a dependency of mesa-core.

## The epic's issues

| Issue | Result |
| --- | --- |
| #1381 | Rewritten: Rust owners, the keys above, the broken-file rule, every profile, the ways round it to close. |
| #1384 | Rewritten: Rust owners, which records reach the sink, the locked screen that still shows sessions. |
| #1519 | Confirmed, and made exact: the two layers, the change of key, the words for a Mac without it. |
| #1516, #1518 | Confirmed. Their keys are in the list above; #1518 settles the flow. |
| #1388 | Confirmed. The repository's address and pinned commit will be managed-only keys, which that spike names. |
| #1379 | Confirmed. It also draws the managed lock, the broken-file screen, and the texts of a company-only share. |
| #1521 | Confirmed. Moving a project between profiles can take it into or out of the audit sink, so the move says so. |

## Not proven, and how to prove it

These need a real profile. Each step is the owner's to allow or refuse. Use a Mac or a virtual machine that no company manages, with a throwaway account.

1. **Allow: make the file.** Save the profile below as `mesa-test.mobileconfig`.
2. **Allow: install it by hand.** Open it, then System Settings, General, Device Management, Install. Expect it to ask for an administrator's password.
3. Look, and change nothing: `ls -leO@ "/Library/Managed Preferences"`, `stat -f '%Su:%Sg %Sp %HT' "/Library/Managed Preferences/com.guillezorrilla.mesa.plist"`, and `plutil -p` on the same file.
4. With a build of #1381: `mesa doctor --json` and `mesa config --json`.
5. **Allow: remove it** in the same place, and look again.

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>PayloadType</key><string>Configuration</string>
  <key>PayloadVersion</key><integer>1</integer>
  <key>PayloadIdentifier</key><string>example.lantern-cove.mesa</string>
  <key>PayloadUUID</key><string>11111111-2222-4333-8444-555555555555</string>
  <key>PayloadDisplayName</key><string>Mesa test</string>
  <key>PayloadScope</key><string>System</string>
  <key>PayloadContent</key><array><dict>
    <key>PayloadType</key><string>com.apple.ManagedClient.preferences</string>
    <key>PayloadVersion</key><integer>1</integer>
    <key>PayloadIdentifier</key><string>example.lantern-cove.mesa.prefs</string>
    <key>PayloadUUID</key><string>11111111-2222-4333-8444-666666666666</string>
    <key>PayloadContent</key><dict><key>com.guillezorrilla.mesa</key><dict>
      <key>Forced</key><array><dict><key>mcx_preference_settings</key><dict>
        <key>org</key><dict><key>id</key><string>lantern-cove</string><key>name</key><string>Lantern Cove</string></dict>
        <key>agents</key><dict><key>allowed</key><array><string>claude</string></array></dict>
      </dict></dict></array>
    </dict></dict>
  </dict></array>
</dict></plist>
```

| Unproven | What shows it | If it is not so |
| --- | --- | --- |
| The file is at that path, a regular file, root's, not writable by others, in a folder the same | step 3 | #1381 changes the rule before it ships |
| Nested dictionaries and lists arrive whole | step 3, `plutil -p` | the keys become flat |
| Which keys device management adds of its own | step 3 | they join the ignored ones |
| Mesa reads it | step 4 | #1381 is fixed before it ships |
| Removing the profile removes the file, and how fast | step 5 | the administrator's page says so |
| The user channel writes only to the per-user folder | step 2 with `PayloadScope` set to `User` | the `doctor` check changes |
| A changed profile replaces the file in one step, so no reader sees half of it | a device management service: push a change while `mesa doctor` runs in a loop | one retry before `managed_invalid` |
| Jamf, Intune, Iru and Fleet fill in the person | an account at each, or a company that tries Mesa | the person comes from sign-in alone |

Also not run: the packaged app, the launchd jobs and a structured chat's host under a managed file, and the two-layer seal.
