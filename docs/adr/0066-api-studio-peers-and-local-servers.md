# ADR-0066: API Studio confirms each remote peer and keeps its own servers on loopback

Status: accepted
Date: 2026-12-30 (#1882), amended 2026-12-31: a mock can ask the person's own program, and API Studio saves the credentials a person types, encrypted and for one origin

## Context

The protocol clients of #1893 reached only literal loopback IPs in plain text. #1882 also asks for remote servers, TLS, databases, model APIs, MCP programs, a persistent cookie jar and certificates, a mock server and traffic capture. Each one gives a saved request, which may come from someone else, a way to reach further: another machine, a file, a program on this Mac, or a listening port.

## Decision

- **Confirm the exact destination at each send.** A loopback IP needs nothing. A remote origin, a file path or a command is refused with `confirm_origin` until the send names it exactly, and the person sees that text. The confirmation is not saved with the request, so opening a collection never grants it.
- **A credential typed in an HTTP request's Authorization tab confirms the origin it was typed for.** Send then uses it without a dialog, as in Postman. Another resolved origin never gets a typed secret. It does start from the variables named in place of one, and the person confirms them there once, in the send dialog that names the origin. An environment's default therefore never becomes a credential by itself. A protocol client still asks at each send.
- **A new OAuth 2 token is asked for by the person.** `mesa api token` talks to the two URLs they typed, over verified HTTPS or loopback, and takes the browser's answer on a loopback callback with a state it checks. The command keeps none of it. The app saves the access token and the client's secret as typed credentials. The refresh token stays in memory.
- **Secret values are saved apart from the library.** The owner asked for this on 2026-12-31. What is typed in Authorization, and each variable that holds a credential by its name or its use in a request, goes to `api-secrets.json`, encrypted with a Keychain key of the profile. Once there, a value stays there until the person clears it, whatever still uses it. The library file keeps those variables blank, so exports, shares and an agent's read of it hold none. `mesa api list --secrets`, `save --secrets` and `secrets` are for a person and refuse an agent's shell. That refusal stops an agent that follows its commands, not a program running with the person's own rights.
- **Private values need TLS.** A sign-in or a one-send value goes to another machine only over TLS with the certificate verified against the public roots or one named CA file. No protocol client can turn verification off.
- **The source enforces read-only.** SQLite opens the file read-only and PostgreSQL gets a read-only transaction. Mesa does not try to tell a harmless statement from its text.
- **A stdio MCP server is a program the person starts.** Its command is split into words without a shell, takes no variables, runs with a cleared environment and ends with the send. It has the person's own rights: there is no sandbox, which is why the command is confirmed every time.
- **A mock's handler is one too.** Mesa starts the command typed for this start of the server, in the same way as an MCP server, and passes it each call as a line of JSON. The command is never saved, imported or exported, so a collection cannot bring one. Calls are answered one at a time, with 10 seconds each, and the program ends with the server.
- **The jar is sealed and narrow.** Cookies and certificate paths are encrypted with the profile's key in one file per profile. A cookie returns only to the exact host that set it, even if it names a wider domain. Listings never show a value.
- **Local servers listen on loopback and refuse other Host names**, so a web page cannot reach them by rebinding a name. They live as long as the process that started them. Capture passes to one approved origin for up to an hour. Mesa installs no certificate authority and changes no proxy settings.

## Alternatives

- Hold typed credentials in the window's memory only, as this record first said. Nothing would be on disk, and each one would be typed again after a restart.
- Remember a confirmed origin. Fewer questions, but an edited or imported request could then use the old approval.
- Decrypt HTTPS with a Mesa certificate authority. It would capture more, and leave a root on the Mac that can sign for any site.
- Run JavaScript from the collection in the mock. It would be code from whoever made the collection, inside Mesa, which ADR-0064 rules out.
- A hosted mock. It needs an account, an address and someone else's machine for data that is meant to stay here.

## Consequences

A run of the same remote request asks each time. Other databases, SCRAM, broker discovery and HTTPS interception stay unavailable, and the clients table in [API Studio client coverage](../api-studio-clients.md) says so.
