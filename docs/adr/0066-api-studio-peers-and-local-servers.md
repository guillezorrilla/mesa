# ADR-0066: API Studio confirms each remote peer and keeps its own servers on loopback

Status: accepted
Date: 2026-12-30 (#1882)

## Context

The protocol clients of #1893 reached only literal loopback IPs in plain text. #1882 also asks for remote servers, TLS, databases, model APIs, MCP programs, a persistent cookie jar and certificates, a mock server and traffic capture. Each one gives a saved request, which may come from someone else, a way to reach further: another machine, a file, a program on this Mac, or a listening port.

## Decision

- **Confirm the exact destination at each send.** A loopback IP needs nothing. A remote origin, a file path or a command is refused with `confirm_origin` until the send names it exactly, and the person sees that text. The confirmation is not saved with the request, so opening a collection never grants it.
- **Private values need TLS.** A sign-in or a one-send value goes to another machine only over TLS with the certificate verified against the public roots or one named CA file. No protocol client can turn verification off.
- **The source enforces read-only.** SQLite opens the file read-only and PostgreSQL gets a read-only transaction. Mesa does not try to tell a harmless statement from its text.
- **A stdio MCP server is a program the person starts.** Its command is split into words without a shell, takes no variables, runs with a cleared environment and ends with the send. It has the person's own rights: there is no sandbox, which is why the command is confirmed every time.
- **The jar is sealed and narrow.** Cookies and certificate paths are encrypted with the profile's key in one file per profile. A cookie returns only to the exact host that set it, even if it names a wider domain. Listings never show a value.
- **Local servers listen on loopback and refuse other Host names**, so a web page cannot reach them by rebinding a name. They live as long as the process that started them. Capture passes to one approved origin for up to an hour. Mesa installs no certificate authority and changes no proxy settings.

## Alternatives

- Remember a confirmed origin. Fewer questions, but an edited or imported request could then use the old approval.
- Decrypt HTTPS with a Mesa certificate authority. It would capture more, and leave a root on the Mac that can sign for any site.
- A hosted mock. It needs an account, an address and someone else's machine for data that is meant to stay here.

## Consequences

A run of the same remote request asks each time. Other databases, SCRAM, broker discovery and HTTPS interception stay unavailable, and the clients table in [API Studio client coverage](../api-studio-clients.md) says so.
