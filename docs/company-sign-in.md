# Company sign-in, for administrators

Mesa can ask each person to sign in with your company's own identity provider before they start or send anything to an agent. The sign-in goes from the Mac to your provider and back. Mesa has no account and no server in between. The design is in [ADR-0046](adr/0046-company-sign-in-checked-on-the-mac.md).

**It does not stop a person who controls their Mac.** They can run an agent without Mesa. Keep the rules that must hold at the provider, at the model's account and in your repositories.

| Provider | State |
| --- | --- |
| Google Workspace | Tried with real accounts on debug builds, on 2026-12-22 with a test client and on 2026-12-23 with Mesa's own: a work account signs in and is checked again, and a personal one is refused. Signing out was tried with the test client |
| Microsoft Entra ID | **Microsoft (untested)**: built from its documents, tried against a fake |
| Okta and any other OpenID Connect provider | **Other provider (untested)**: built from its documents, tried against a fake |
| SAML only | Not covered |

## The managed keys

They go in the managed config, the property list your device management delivers (domain `com.guillezorrilla.mesa`, device channel). A mistake in it makes the whole file invalid, and nothing starts until it is right; `mesa doctor` says what is wrong.

| Key | Value |
| --- | --- |
| `signIn.required` | `true`: nothing starts until a person of your company signed in. Without it they may sign in, and do not have to |
| `signIn.provider` | `google`, `microsoft` or `oidc` |
| `signIn.companies` | For Google the domains of your Workspace, as in the token's `hd`; for Microsoft your tenant ids. Needed for both. Not for `oidc`, where the issuer is the company |
| `signIn.offlineGraceHours` | How long a sign-in holds without a check, 1 to 720. 72 when absent |
| `signIn.issuer` | For `oidc`: the issuer, exactly as the provider writes it |
| `signIn.clientId` | For `oidc`, or a client of your own at Google or Microsoft |
| `signIn.clientSecret` | The secret of your own Google client. Everyone on the Mac can read the file |
| `signIn.port` | A fixed port, 1024 to 65535, for a provider that compares it |

`org.name` is the name people see. This requires Google, for one domain:

```xml
<key>org</key>
<dict>
  <key>name</key><string>Larkfield</string>
</dict>
<key>signIn</key>
<dict>
  <key>required</key><true/>
  <key>provider</key><string>google</string>
  <key>companies</key><array><string>larkfield.example</string></array>
</dict>
```

## Google Workspace

**With Mesa's own client.** By default people may sign in to any app, and there is nothing to do. If your organization limits that (Admin console > Security > Access and data control > API controls):

- "Basic info needed for Sign in with Google" is enough. Mesa asks for `openid email profile` and nothing else.
- If people may use no app you have not configured, add Mesa under Manage App Access by its client id and trust it. The id is in the address of the sign-in page, as `client_id`; `mesa sign-in --no-open` prints that address.

A blocked person sees that their administrator blocks Mesa.

**With your own client, the strictest choice.** In a Google Cloud project of your organization, make the consent screen **Internal**, then an OAuth client of type **Desktop app**. Put its id and secret in `signIn.clientId` and `signIn.clientSecret`. Google then lets nobody outside your organization in, and you do not depend on Mesa's client. `signIn.companies` is still needed, and checked.

A person whose address is on a secondary domain may have another `hd` than you expect; this was not tried. A refused person is told the domain Google gave, which you can add.

## Microsoft Entra ID (untested)

`signIn.companies` is your tenant id. Personal accounts are refused, also when a list names their tenant.

- **With Mesa's own client**, when the release you use has one: a tenant that allows only verified publishers needs an administrator's approval for Mesa, once.
- **With your own client**: register an app, single tenant, platform **Mobile and desktop applications**, redirect address `http://localhost/callback`. It has no secret. Put its id in `signIn.clientId`.

The permissions are `openid`, `email`, `profile` and `offline_access`. A guest who signs in through your tenant can count as yours; to keep guests out, do not assign them to your own app.

## Okta and others (untested)

Register a **native** app with client authentication **None**, PKCE required, the grants **Authorization Code** and **Refresh Token**, and the scopes `openid email profile offline_access`. Its redirect address is `http://127.0.0.1:<port>/callback` with a port you choose, the same as `signIn.port`. The ID token has to be signed with RS256. Assign the people who use Mesa.

`signIn.issuer` is the `issuer` in `<issuer>/.well-known/openid-configuration`; at Okta use the organization's own, `https://<org>.okta.com`. Google's and Microsoft's addresses are refused here, as they sign in anyone.

## What people see

- A bar over Mesa's window: "Sign in to start a session", with one button. Their browser opens, and Mesa goes on by itself. What runs keeps running, and what waits is kept.
- In a terminal: `mesa sign-in`, `mesa sign-in status`, `mesa sign-out`. Every command that starts or sends fails with `sign_in_required` until then.
- After the grace time without a check: "Go online to start a session".
- In Settings > Organization: who is signed in, and Sign out.

The sign-in is one for the Mac's user, whichever Mesa profile they use, and lies in their login Keychain.

## When a person leaves

Disable their account, or take away Mesa's access to it. Mesa checks each hour it is used online: the next check ends the sign-in and deletes it. A Mac that stays offline holds until the grace time is over; `signIn.offlineGraceHours` is that choice. Sessions that already run are not stopped.

## Who did what

With a sign-in, new receipts, sessions, usage readings and Audit log lines name the person as `<issuer>#<id>`, over `org.person`. The `signin.in` line has their email address, so you can tell whose id it is. See [docs/audit-log.md](audit-log.md).

## What Mesa asks your provider

The provider's OpenID Connect description, its keys, and its token address, from `/usr/bin/curl`; the sign-in page opens in the browser. For Google these are `accounts.google.com`, `oauth2.googleapis.com` and `www.googleapis.com`; for Microsoft `login.microsoftonline.com`. A proxy set in the environment or in `~/.curlrc` is not used.
