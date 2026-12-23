# Company sign-in: proved on a fake provider and on real Google

Date: 2026-12-21. Issue #1518, for #1516, epic #1378. The ADR is drafted at the end and lands with #1516.

## Question

Can Mesa sign a person in with their company's own provider, with no Mesa server, so that a token is accepted only after every check? What do Google, Microsoft and Okta leave open in their documents, and what does such a sign-in not stop?

## Answer

- **Yes, with Google, for real.** A Workspace account signed in and its renewal passed every check. A personal account was refused, and so was a Workspace account whose company was not on the list.
- **Google needs its client secret**, at the exchange and at every renewal, although its page for desktop apps calls it optional. Google does not treat it as a secret in a desktop app. It must not be in this repository. See "Where Google's client secret lives".
- **The signature is checked with `ring`**, which `mesa-core` already has. No dependency is added.
- **Mesa's own Google client needs a home page and a privacy policy** before it can be in production. The test did not need them.
- **It does not stop a person who controls the Mac.** See "What this does not stop".

| Provider | State |
| --- | --- |
| Google Workspace | **Tested for real**, 2026-12-21, one Workspace and one personal account |
| Microsoft Entra ID | **Untested.** Read in its documents, and run on the fake |
| Okta and any other OpenID Connect provider | **Untested.** Read in its documents, and run on the fake |
| SAML only | Not covered |

## How it was run

A throwaway Rust program, not merged: about 370 lines for the sign-in, and a fake provider on 127.0.0.1 that signs real RS256 tokens and can be told to do one thing wrong at a time. The fake keeps the rules a provider keeps: a code works once, for its own client, redirect address and PKCE verifier.

`ring` 0.17.14 checks RS256 from the two numbers of a published key (`RsaPublicKeyComponents` with `RSA_PKCS1_2048_8192_SHA256`, which refuses a key under 2048 bits). The discovery documents of Google and Microsoft name RS256 as their only algorithm, and Okta's documents name it too. A JWT crate would add a dependency to save about ten lines, and the checks that matter most here, the company and Microsoft's key issuer, would still be Mesa's to write.

### The fake run

Each line is a case and what the sign-in answered. "ok" means that it is the answer wanted.

```text
$ company-sign-in keys
-- sign-in
ok   google                                                     signed in: person-1
ok   microsoft                                                  signed in: object-1
ok   any other provider                                         signed in: person-1
ok   google: hd missing, email ends in the company              refused: no_company
ok   google: hd of another company                              refused: company
ok   google: hd that only starts like the company               refused: company
ok   microsoft: tid of another tenant, its own iss              refused: company
ok   microsoft: allowed tid, iss of another tenant              refused: iss
ok   microsoft: tid missing                                     refused: no_company
ok   microsoft: a personal account's tid                        refused: no_company
ok   microsoft: key of another tenant                           refused: key_issuer
ok   claims changed after signing                               refused: signature
ok   signed by another key under this key's name                refused: signature
ok   alg none                                                   refused: alg
ok   alg HS256 keyed with the public key                        refused: alg
ok   key id nobody published                                    refused: unknown_key
ok   wrong aud                                                  refused: aud
ok   a second aud                                               refused: aud
ok   wrong azp                                                  refused: azp
ok   wrong iss                                                  refused: iss
ok   wrong iss, any other provider                              refused: iss
ok   expired                                                    refused: expired
ok   from the future                                            refused: not_yet
ok   nonce missing                                              refused: nonce
ok   a good token of an earlier sign-in (replayed nonce)        refused: nonce
ok   microsoft: oid missing                                     refused: oid
ok   sub missing                                                refused: sub
ok   no id token                                                refused: no_id_token
ok   wrong state                                                refused: state
ok   answer from another provider (RFC 9207)                    refused: answer_iss
ok   consent refused                                            refused: consent_access_denied
ok   blocked by the company's administrator                     refused: consent_admin_policy_enforced
ok   a code the provider did not give                           refused: invalid_grant
ok   discovery names another issuer                             refused: discovery_issuer
ok   sign-in address that is a file                             refused: endpoint_not_https
ok   token address without TLS                                  refused: endpoint_not_https
ok   provider wants the secret, none sent                       refused: invalid_client
ok   provider broken (503)                                      no answer: status_503
ok   another PKCE verifier (a stolen code)                      Refused("invalid_grant")
ok   the Mac's clock a day back at sign-in                      refused: mac_clock
ok   google's address set as any other provider                 refused: shared_issuer
-- renewal
ok   renewed                                                    signed in: person-1
ok   the provider's key rotated                                 signed in: person-1
ok   signed with a withdrawn key                                refused: unknown_key, grace runs
ok   another person's token                                     refused: another_person, signed out
ok   the account left the company                               refused: no_company, signed out
ok   a nonce that is not the first one's                        refused: nonce, grace runs
ok   an answer with no id token                                 refused: no_id_token, grace runs
ok   told to slow down (429)                                    no answer: status_429, grace runs
ok   Mesa's own client unknown                                  refused: invalid_client, grace runs
ok   the administrator blocked Mesa                             refused: admin_policy_enforced, signed out
ok   the company taken off the list                             refused: company, signed out
ok   account disabled                                           refused: invalid_grant, signed out
-- offline, 72 hours
ok   renewal with no network                                    no answer: offline, grace runs
ok   the company taken off the list                             locked: company
ok   1 hour later                                               open, 71 h left
ok   71 hours later                                             open, 1 h left
ok   then the clock moved back 70 hours                         locked: clock_moved_back
ok   the same after a restart                                   locked: clock_moved_back
ok   the clock put right                                        open, 1 h left
ok   73 hours later                                             locked: grace_over
ok   clock held still for 73 hours without a restart            locked: grace_over
62 passed, 0 failed
```

- The provider's published keys are read again for each token and never kept. A token arrives only while the Mac is online, so a copy gains nothing; a rotated key is found at once, and a withdrawn one stops at once.
- "Clock moved back" is judged by the latest time ever seen, kept beside the sign-in, and within one boot by a second clock. The times in the run are made up: no clock of a Mac was moved. On macOS the second clock is `CLOCK_MONOTONIC_RAW`, which was seen to count the hours asleep that `CLOCK_UPTIME_RAW` leaves out, and the boot is `kern.bootsessionuuid`; #1516 tests both on a Mac.
- A clock that once ran ahead and is then put right looks the same as one moved back, so Mesa locks until the next renewal that passes. Online that is at once.
- At a sign-in and at a renewal the Mac's clock must be within 5 minutes of the `Date` the provider sends over TLS. Without that, a clock moved back would let an expired token pass.

### The real run at Google

The owner made a new Cloud project with a personal account: audience External, status Testing, no scope added, no test user added, no billing account, and one client of type Desktop app. The client's file stayed outside the repository, readable by its owner only. The program prints names of fields and pass or fail, never an account, a company or a token. The browser was the owner's default one, and the owner said yes before each step. These runs came before the last changes to the program (Microsoft's `oid`, the shared issuers, the sign-in address, what ends a sign-in); the checks a Google token meets are the same.

A Workspace account of another organization than the project's owner, with its company on the list:

```text
$ company-sign-in real <client file> <company file>
browser: came back with a code and the right state
exchange without client_secret: 400 invalid_request "client_secret is missing."
the same code with client_secret: 200
answer fields: access_token expires_in refresh_token scope token_type id_token
  header alg "RS256", claims: iss azp aud sub hd email email_verified at_hash nonce name picture given_name family_name iat exp
  hd is the ending of the email address: true
  iss "https://accounts.google.com", exp - iat 3600 s, hd present, nonce present
every check, the company's list: accepted
the same token, another company's list: refused: company
the same token, another client: refused: aud
the same token, another nonce: refused: nonce
the same token, two hours on: refused: expired
the same token, its sub changed: refused: signature
refresh without client_secret: 400 invalid_request "client_secret is missing."
refresh with client_secret: 200
  a new refresh token: false
  a new id token: true
  header alg "RS256", claims: iss azp aud sub hd email email_verified at_hash name picture given_name family_name iat exp
  hd is the ending of the email address: true
  iss "https://accounts.google.com", exp - iat 3600 s, hd present, nonce absent
  every check: accepted
revoke: 200
refresh after the revoke: 400 invalid_grant "Token has been expired or revoked." after 0 s
```

A personal Google account, the same command. Google was not told which company to suggest, so that the refusal is the program's own:

```text
browser: came back with a code and the right state
exchange without client_secret: 400 invalid_request "client_secret is missing."
the same code with client_secret: 200
answer fields: access_token expires_in refresh_token scope token_type id_token
  header alg "RS256", claims: iss azp aud sub email email_verified at_hash nonce name picture given_name family_name iat exp
  iss "https://accounts.google.com", exp - iat 3600 s, hd absent, nonce present
every check, the company's list: refused: no_company
the same token, another company's list: refused: no_company
the same token, another client: refused: no_company
the same token, another nonce: refused: no_company
the same token, two hours on: refused: no_company
the same token, its sub changed: refused: signature
refresh without client_secret: 400 invalid_request "client_secret is missing."
refresh with client_secret: 200
  a new refresh token: false
  a new id token: true
  header alg "RS256", claims: iss azp aud sub email email_verified at_hash iat exp
  iss "https://accounts.google.com", exp - iat 3600 s, hd absent, nonce absent
  every check: refused: no_company
revoke: 200
refresh after the revoke: 400 invalid_grant "Token has been expired or revoked." after 0 s
```

An earlier run had another domain on the list than the account's. Everything passed up to the company, and the sign-in and its renewal were both `refused: company`. So a real Workspace account from a company that is not listed is refused.

| Open question | Answer from the run |
| --- | --- |
| Does the exchange work without `client_secret`? | **No.** 400 `invalid_request`, "client_secret is missing." The code is not used up by it |
| Does a renewal work without it? | **No**, the same answer |
| Does a renewal return a new ID token? | **Yes**, with `hd`, without `nonce`, and with no new refresh token. The person's name came with it in some runs and not in others, so nothing may rest on it |
| Which `iss`? | `https://accounts.google.com` each time. The document also allows it without `https://` |
| How long is an ID token good? | 3,600 seconds |
| Does a Workspace account get in while the app is in Testing? | **Yes**, with no test user listed |
| What does a revoked grant answer? | 400 `invalid_grant`, on the first try after the revoke |
| What does the consent page show? | With the page forced (`prompt=consent`): "You'll share this info about you", the name and profile picture, and the email address; the app's name in "Review <app>'s Privacy Policy and Terms of Service", with no links as none were set; Cancel and Continue. The picture kept is of the lower part of the page, and has no warning in it. So Google shows the name of an unverified app in Testing, at least there. Whether the page also came in the earlier runs, which did not force it, was not recorded |
| What does Google ask before production? | "Valid app name, support email, homepage url, and privacy policy url are required for switching the app to external production mode." The Publish app button is off until they are there |

Not tried: an account whose administrator blocks third-party apps, a disabled account, an account on a secondary domain of a Workspace, and publishing the app.

## The checks

Before the token: `state`, the answer's `iss`, and the Mac's clock against the provider's. The sign-in address from discovery must be `https`, as it is handed to the browser. The addresses of Google and Microsoft are refused as "any other provider", because they sign in anyone's account and only their presets know what a company is there.

Then the ID token, in this order, for #1516 to take over. It follows [OpenID Connect Core 3.1.3.7](https://openid.net/specs/openid-connect-core-1_0.html#IDTokenValidation). That lets a client that got the token over TLS from the token endpoint skip the signature; Mesa does not skip it.

```rust
/// Every check, in order; the claims come out only when all passed.
/// The nonce is the one sent at the sign-in. In a renewal's token it may be absent.
pub fn verify(p: &Provider, e: &Endpoints, token: &str, nonce: &str, renewal: bool, now: i64) -> Got<Person> {
    let parts: Vec<&str> = token.split('.').collect();
    let [h, c, s] = parts[..] else { return no("token_shape") };
    let read = |t: &str| unb64(t).and_then(|b| serde_json::from_slice::<Value>(&b).ok()).filter(Value::is_object);
    let (Some(head), Some(sig)) = (read(h), unb64(s)) else { return no("token_shape") };
    // The algorithm is Mesa's choice and never the token's.
    if head["alg"] != "RS256" { return no("alg"); }
    if head.get("crit").is_some() { return no("crit"); }
    let Some(kid) = head["kid"].as_str() else { return no("kid") };
    // Tokens arrive only while online, so keys are read each time and never kept: a rotated key is
    // found at once, and a withdrawn one stops at once.
    let keys = document(&e.jwks)?;
    let named: Vec<&Value> = keys["keys"].as_array().into_iter().flatten().filter(|k| k["kid"] == kid).collect();
    let [key] = named[..] else { return no("unknown_key") };
    let fits = key["kty"] == "RSA" && (key["use"].is_null() || key["use"] == "sig") && (key["alg"].is_null() || key["alg"] == "RS256");
    let (Some(n), Some(x), true) = (key["n"].as_str().and_then(unb64), key["e"].as_str().and_then(unb64), fits) else { return no("key") };
    RsaPublicKeyComponents { n: &n, e: &x }
        .verify(&RSA_PKCS1_2048_8192_SHA256, format!("{h}.{c}").as_bytes(), &sig)
        .map_err(|_| No::Refused("signature".into()))?;

    let Some(claims) = read(c) else { return no("token_shape") };
    let text = |k: &str| claims[k].as_str().filter(|v| !v.is_empty());
    let Some(iss) = text("iss") else { return no("iss") };
    let company = match p.preset {
        Preset::Google => {
            // Google documents both spellings.
            if iss != e.issuer && Some(iss) != e.issuer.strip_prefix("https://") { return no("iss"); }
            match text("hd") { Some(hd) => hd, None => return no("no_company") }
        }
        Preset::Microsoft => {
            let Some(tid) = text("tid") else { return no("no_company") };
            let guid = tid.len() == 36 && tid.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
            if !guid || tid == MICROSOFT_PERSONAL { return no("no_company"); }
            if iss != e.issuer.replace("{tenantid}", tid) { return no("iss"); }
            // The key says which issuer it may sign for: one tenant's, or the template for all.
            let Some(for_iss) = key["issuer"].as_str() else { return no("key_issuer") };
            if for_iss.replace("{tenantid}", tid) != iss { return no("key_issuer"); }
            tid
        }
        Preset::Generic => { if iss != e.issuer { return no("iss"); } iss }
    };
    let aud = match &claims["aud"] { Value::Array(a) if a.len() == 1 => &a[0], a => a };
    if *aud != p.client_id.as_str() { return no("aud"); }
    if claims.get("azp").is_some_and(|z| *z != p.client_id.as_str()) { return no("azp"); }
    let (Some(exp), Some(iat)) = (claims["exp"].as_i64(), claims["iat"].as_i64()) else { return no("times") };
    if exp <= now - SKEW { return no("expired"); }
    if iat > now + SKEW || claims["nbf"].as_i64().is_some_and(|t| t > now + SKEW) { return no("not_yet"); }
    match claims.get("nonce") {
        None if renewal => {}
        Some(n) if *n == nonce => {}
        _ => return no("nonce"),
    }
    let Some(sub) = text("sub") else { return no("sub") };
    // Microsoft's sub differs per client; oid is the person in that tenant.
    let id = if p.preset == Preset::Microsoft { match text("oid") { Some(oid) => oid, None => return no("oid") } } else { sub };
    // One spelling, so that Google's other one is not another person later.
    let iss = if p.preset == Preset::Google { e.issuer.as_str() } else { iss };
    if !p.allowed.iter().any(|a| a == company) { return no("company"); }
    Ok(Person { company: company.into(), id: id.into(), iss: iss.into(), nonce: Some(nonce.into()) })
}
```

A renewal's token goes through the same function, and must then name the same issuer, person and company as the first ([12.2](https://openid.net/specs/openid-connect-core-1_0.html#RefreshTokenResponse)). A `nonce` may be missing there, and must be the first one when it is there.

## Where Google's client secret lives

Google's pages disagree with each other and with the run. The [desktop page](https://developers.google.com/identity/protocols/oauth2/native-app) lists `client_secret` as "Optional", the [reference](https://developers.google.com/identity/openid-connect/reference) as "Required"; the run says required. The [overview](https://developers.google.com/identity/protocols/oauth2) says of an installed app: a client secret "which you embed in the source code of your application. (In this context, the client secret is obviously not treated as a secret.)" The [policies](https://developers.google.com/identity/protocols/oauth2/policies) say: "You must never commit client credentials into publicly available code repositories."

What it is worth to someone who takes it out of the app: they can present themselves to Google as Mesa, which a desktop app can never prevent. They cannot read a person's token, sign in as anyone, or get past the check of `hd`. PKCE protects the code. They could use up or spoil the good name of Mesa's client.

**Proposal, for the owner to decide:**

1. **In the released app only.** The release workflow puts the client id and secret into the build from GitHub Actions secrets. The repository holds neither. A build from source has no Google client of Mesa's and says so. This is what Google's two sentences together allow.
2. **A company's own client** comes from the managed config, id and secret. Everyone on that Mac can read it, which is as safe as Google says a desktop client is.

Not proposed: the Broker of ADR-0014 holding the secret. Every company's sign-in would then pass through a server of Mesa's that sees the tokens, and #1516 says there is none. Not proposed either: the secret in this repository, which Google's policy forbids.

## What the documents say

Read on 2026-12-21. Text in quotation marks is the page's.

### Google

- **Testing is enough for these scopes.** For name, email address and profile alone, "your users do not need to be in the trusted user list, they will not see a warning message, and their authorizations will not expire after 7 days" ([Audience](https://support.google.com/cloud/answer/15549945)). The run agrees on the first.
- **Production needs links, and verification only for the name.** Home page, privacy policy and terms links "are required for all external production apps", on authorized domains, and the home page "must be hosted on a verified domain you own" ([Branding](https://support.google.com/cloud/answer/15549049)). The console asked for the first two. With non-sensitive scopes only, "it is not mandatory for your app to complete the app verification process", but showing a name and logo needs brand verification ([Verification](https://support.google.com/cloud/answer/13463073)). Whether an address on a free host's domain, like Mesa's site today, passes as a domain Mesa owns is untested; a domain of Mesa's own avoids the question.
- **The company is `hd`.** "You must check this claim when restricting access to a resource to only members of certain domains. The absence of this claim indicates that the account does not belong to a Google hosted domain", and one "can't rely on the domain of the email claim" ([OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect)). The `hd` sent with the request is a hint to the account chooser and no check. Which `hd` a person on a secondary domain has is not documented, so an administrator lists what `mesa sign-in status` shows after a first try, not what the email address suggests.
- **What an administrator may have blocked.** The default is that people may sign in to any third-party app. A second setting allows only apps that ask for "basic info needed for Sign in with Google", which Mesa is. A third allows none until the administrator configures the app, by its client id, under Manage App Access ([App access control](https://support.google.com/a/answer/7281227)). Google's error for a block is `admin_policy_enforced`.
- **A client unused for six months is deleted** ([Clients](https://support.google.com/cloud/answer/15549257)), after an email 30 days before. The full secret is shown once, when the client is made.
- **Refresh tokens** end after six months without use, when the person takes the access back, or past 100 for one account and client ([OAuth overview](https://developers.google.com/identity/protocols/oauth2)).
- **Cost: $0.** The run made the project and the client without a billing account.

### Microsoft Entra ID: untested

- **Redirect address: use `localhost`.** The port "is ignored for the purposes of matching a localhost redirect URI", and "This is only true for localhost redirect URIs" ([Redirect URI](https://learn.microsoft.com/en-us/entra/identity-platform/reply-url)). So by the document `127.0.0.1` with any port does not match, although the same page prefers it, and with `http` it can be registered only by editing the app manifest. The path is compared. Mesa would register `http://localhost/callback`, send `http://localhost:<port>/callback`, and still listen on 127.0.0.1 alone. Another program could listen on the same port of `::1` and get the code; PKCE makes that code useless to it.
- **One public client for all tenants**, with no secret: public clients "must not use secrets or certificates when redeeming an authorization code" ([Code flow](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-auth-code-flow)). The `organizations` address leaves personal accounts out.
- **The issuer is a template.** The live discovery document of `organizations` says `https://login.microsoftonline.com/{tenantid}/v2.0`, and each of its five keys had an `issuer` of that form and no `alg` (read without signing in). The key's issuer must be compared too: "The application should use the issuer property returned from the keys endpoint to restrict the scope of keys" ([Access tokens](https://learn.microsoft.com/en-us/entra/identity-platform/access-tokens)). Personal accounts have the `tid` `9188040d-6c67-4c5b-b112-36a304b66dad`, which Mesa refuses even when a config lists it.
- **An unverified publisher can be blocked, whatever the scopes.** A tenant may "Allow limited user consent only for apps from verified publishers and apps that are registered in your tenant" ([User consent](https://learn.microsoft.com/en-us/entra/identity/enterprise-apps/configure-user-consent)), and no exception for sign-in scopes is written there. In such a tenant an administrator approves Mesa once. The rule of November 2020 is another one, only for permissions "that extend beyond the basic sign-in and read user profile" ([Publisher verification](https://learn.microsoft.com/en-us/entra/identity-platform/publisher-verification-overview)). Verification is free but needs an organization with a verified Partner Program account, and an app registered with a work account.
- **Guests.** `tid` is the tenant that the person signs in to. For a guest "you must provide the tenant identifier to correctly sign them into the resource tenant" ([OpenID Connect](https://learn.microsoft.com/en-us/entra/identity-platform/v2-protocols-oidc)). So through the company's own tenant address a guest carries the company's `tid` and is accepted. That a guest who comes through `organizations` carries their home tenant's instead, and is refused, is a reading of that sentence. A company that must keep guests out adds the optional claim `acct` (0 a member, 1 a guest) to a client of its own.
- **The person** is `tid` with `oid`. `sub` differs per client, so a company that later moves to its own client id would see new people. Never the email address or `preferred_username`.
- **What a test costs today.** An app needs a tenant, and "Only paid customers can create a new Workforce tenant" ([New tenant](https://learn.microsoft.com/en-us/entra/fundamentals/create-new-tenant)). Others are sent to an Azure free account: $0, but it asks for a phone number and a credit or debit card. The developer sandbox is for some subscribers and partners only. So no free test without a card was found, and nothing was signed up for.

### Okta: untested

- **Loopback port: take it as fixed.** Its documents do not say that any port matches. Its staff said of the RFC with that rule: "At this time, Okta does not support this RFC" ([forum](https://devforum.okta.com/t/loopback-interface-redirection-ephemeral-ports-wildcard-ports-in-localhost-redirect-uri/22197), October 2022, so it may have changed). The managed config needs an optional port, and the administrator registers `http://127.0.0.1:<port>/callback` exactly. If another program holds that port, the sign-in fails and says so.
- **Both kinds of authorization server give an ID token that the Mac can check.** The organization's own (`https://<org>.okta.com`) is the one to use. A custom one (`/oauth2/<id>`) needs API Access Management, "an optional add-on in production environments" ([Authorization servers](https://developer.okta.com/docs/concepts/auth-servers/)).
- **The app** is a native one with client authentication "None", PKCE and the Refresh Token grant on, and `offline_access` asked for. A refresh gives "a new access token, a new ID token, and the refresh token" ([Refresh tokens](https://developer.okta.com/docs/guides/refresh-tokens/main/)). Rotation can be on, so a new refresh token replaces the kept one.
- **The company is the issuer itself**; no claim for it was found.
- **What a test costs today.** The Integrator Free Plan is $0 for 10 active users, needs "a business email address", and turns off after 90 days without a sign-in ([Org defaults](https://developer.okta.com/docs/reference/org-defaults/)). Whether it asks for a card was not found. Nothing was signed up for.

## When an account is disabled

| Provider | Answer to a renewal | How fast |
| --- | --- | --- |
| Google | `invalid_grant`: "the user account may have been deleted or disabled" (its desktop page). The run saw `invalid_grant` for a revoked grant | A revoke: at once. A disabled account: untested, and not documented |
| Microsoft | An error `AADSTS50057`, "The user account is disabled", exists. That a renewal gets it was not found | Untested, and not documented |
| Okta | Not documented on the pages read | Untested, and not documented |

No provider tells the Mac by itself: Mesa finds out when it asks. So:

- **Renewal: every hour while online**, and before gated work when the last check is over an hour old. An hour is the life of an ID token.
- **Offline grace: 72 hours by default, 1 to 720**, as #1516 has it, counted from the last renewal that passed every check. A disabled person who stays online loses Mesa in about an hour plus the provider's own delay. One who takes the Mac offline has up to the grace time, so a company that cares more for that sets fewer hours.
- **The managed list is read again each time work starts**, so a company taken off it locks at once, without a renewal.
- **Five answers end the sign-in at once and delete its tokens:** `invalid_grant`, `admin_policy_enforced`, no company in the token, a company not on the list, and another person. Anything else (no network, a 429, a 5xx, a client the provider does not know, any other failed check) is no renewal: the sign-in stays and its grace time runs on. So a mistake at Mesa's own client locks nobody at once.

## Found on the way, for #1516

1. **The one HTTP owner listens to `~/.curlrc` and the environment.** `shared/net/http.rs` runs `/usr/bin/curl -K -` without `-q`, in Mesa's own environment. A proxy in `~/.curlrc`, `HTTPS_PROXY` or `CURL_CA_BUNDLE` changed the result of the same request to Google's discovery document, and none did with `-q` first and an empty environment. Together a proxy and a CA file, or `insecure`, let another server answer as the provider. #1516 needs a request in `shared/net/http.rs` that is closed to both. A company behind a proxy then needs a managed key for it.
2. **`MESA_TEST_BASE_URL`** moves every `https` request of `shared/net/http.rs` in a debug build and none in a release build. Sign-in must keep it so.
3. **`sources/connect.rs` has the loopback listener to reuse.** The sign-in's must also compare the `Host` header, which that one does not. Its `state` is a ULID with the port; sign-in uses 32 random bytes each for `state`, `nonce` and the PKCE verifier.
4. **More than one provider needs a defence against mix-up** ([RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.txt)). The answer's `iss` ([RFC 9207](https://www.rfc-editor.org/rfc/rfc9207.txt)) is compared when it is there, and must be there when discovery says so. The prototype does not compare it for Microsoft, whose issuer is a template until the token names the tenant; there the token's own `iss` and key issuer decide. Google's discovery document says so today, and the real sign-ins passed with that check on.

## What this does not stop

**It does not stop a person who controls the Mac.** All of it runs on their Mac, as them. Such a person can:

- run a build of Mesa with the check taken out, as the code is public, or run Claude Code and Codex without Mesa;
- put an earlier copy of the sign-in and its times back in the Keychain, or restart with the clock set just past the last time seen, again and again, and so stretch the offline time;
- take the refresh token out of their own Keychain and renew with it elsewhere;
- as an administrator of the Mac, trust a root certificate of their own and answer as the provider, or change the managed config.

Nor does it stop:

- another program that runs as the same person from reading their Mesa data, which sign-in does not encrypt. The Keychain item is written and read with Apple's tools (ADR-0014), so such a program can likely read it too; that was not tried;
- a person whose account was disabled, while their Mac stays offline, until the grace time is over;
- someone at an unlocked Mac where the person is signed in;
- a program that starts a sign-in of its own with Mesa's client, which cannot be kept private. The person would see a sign-in page they did not ask for;
- a session that already runs when Mesa locks.

It is a rule for people who keep to it, and proof of who signed in on an honest Mac. What must hold against the person themselves is checked elsewhere: at the provider, at the model's account, in the repository's own access. A company-only share is protected by the company key of #1519, not by this.

## Draft of the ADR

For #1516 to number, date and land with the code.

> **A person signs in at their company's own provider, and the Mac checks the token**
>
> **Context.** A company wants to require a sign-in (#1378). Mesa has no accounts and no server for it. docs/spikes/company-sign-in.md proves the flow at Google and lists what is untested.
>
> **Decision.**
>
> - The authorization code flow with PKCE (S256), `state` and `nonce`, in the default browser, back to a listener on 127.0.0.1. One generic OpenID Connect path, with presets for Google and Microsoft.
> - The ID token counts only after: RS256 by Mesa's choice, a signature by a key the provider publishes now, `iss`, `aud`, `azp` when present, `exp`, `iat`, `nonce`, and a company on the managed list. For Microsoft the signing key's issuer too.
> - The company is `hd` at Google, `tid` at Microsoft and the issuer elsewhere. The person is `iss` with `sub`, and at Microsoft `tid` with `oid`. Google and Microsoft are never reached as "any other provider". Never the email address.
> - **Waits for the owner:** Google's client id and secret are in released builds only, put there by the release workflow, and never in the repository. This departs from ADR-0014, where the Broker holds each secret because a desktop app cannot: Google does not treat this one as secret, and the Broker would see every company's tokens. A company may bring its own client in the managed config.
> - Only the Keychain holds the refresh token, the person, and the times of the last check and the latest clock seen. The access token is dropped.
> - Renewal each hour while online. Offline grace 72 hours, 1 to 720 by the managed config. A clock moved back locks until it is right.
> - `invalid_grant`, `admin_policy_enforced`, no company, a company not listed, or another person ends the sign-in at once. Any other failure lets the grace time run.
> - While locked, sessions that run keep running and can be watched, answered and stopped in their own terminal; nothing is started, resumed, forked, queued or sent through Mesa. A managed config that is there and cannot be read locks Mesa. With no managed config nothing changes and nobody is asked to sign in.
> - Requests to the provider ignore `~/.curlrc` and the environment.
>
> **Consequences.** It does not stop a person who controls the Mac. A provider not tested for real says "untested" where it is chosen and in the docs. SAML-only companies are not covered. Mesa must keep a home page and a privacy policy on a domain of its own for Google.
>
> **Not chosen.** The Broker holding the secret (a server that sees every company's tokens); the email address as the company; trusting TLS in place of the signature; a JWT crate.

## What changes in #1516

- The answers above go in: Google needs the secret, and where it lives; the order of the checks; what ends a sign-in; the hourly renewal.
- New criteria: the closed request in `shared/net/http.rs`, the `iss` of the answer, the clock compared with the provider's `Date`, an optional fixed port for Okta, `localhost` for Microsoft, and `oid` with `tid` for the person there.
- `CONTEXT.md` gets entries for the terms the ADR settles, such as Company sign-in and offline grace.
- **Labels.** `mesa sign-in status`, the sign-in screen and the administrator's page say "Microsoft (untested)" and "Other provider (untested)" until a real sign-in is recorded here.
- Before it ships, the owner makes Mesa's real Google client in production, with a home page and a privacy policy. The client of this spike is a test and is deleted.
