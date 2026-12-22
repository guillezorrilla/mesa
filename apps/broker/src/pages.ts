// The privacy policy and terms the vendors' app listings link to (ADR-0014).

const page = (title: string, body: string) =>
  `<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Mesa: ${title}</title>
<style>body{font:16px/1.5 system-ui,sans-serif;max-width:40rem;margin:2rem auto;padding:0 1rem;color:#222}</style>
</head>
<body>
<h1>Mesa: ${title}</h1>
${body}
</body>
</html>
`;

export const PRIVACY = page(
  'Privacy policy',
  `<p>Mesa is a local macOS app. This service, the Mesa broker, relays the OAuth sign-in between Mesa and a source you connect, such as Atlassian, and the feedback you choose to send, counts anonymous installs, and keeps the sealed sessions you choose to share.</p>
<ul>
<li>The broker sees the authorization code and the tokens it exchanges or refreshes with the source, and passes them straight back to Mesa on your Mac. It stores none of them.</li>
<li>The broker never receives your source content or Mesa's API calls to the source. Mesa calls the source directly.</li>
<li>The broker does not log request or response bodies.</li>
<li>Mesa stores no personal data from your source account: only the tokens, their expiry, and the sites they reach (each site's id, name, and address), in your macOS Keychain.</li>
<li>Mesa reads the connected source and never writes to it. Content you import stays in your own vault on your Mac.</li>
<li>Feedback you send from Mesa goes through the broker to a private GitHub repository only Mesa's maker reads, as an issue: your message, your Mesa version and build, and the screen you sent it from. Nothing else is sent, and the broker keeps no copy.</li>
<li>Once a day Mesa sends the broker an anonymous install ID (a random number made on your Mac, tied to nothing else), its version, and its update channel. The broker keeps that ID with the first and last day it was seen and each version it ran, to count installs and updates. It keeps no IP address, no name, and nothing about your work or how you use Mesa. Turn it off in Settings or with <code>mesa installs off</code>, which also erases what was kept.</li>
<li>When you share a session, Mesa seals a copy on your Mac and the broker keeps it, unable to read it: the key is only in the link. It is kept until it expires, 7 days unless you choose otherwise and 30 at most, or until you remove it. With it are its size, when it was made and expires, and a hash of the token your Mac removes it with. Anyone who has the link can read the share. To limit uploads, the broker counts them under a keyed hash of your network address, deleted the next day. The database's own backups hold both for up to 7 days more. The broker does not log who opens a share.</li>
<li>There are no usage analytics and no accounts. No data is sold or shared.</li>
<li>Disconnecting in Mesa removes the token from your Keychain. You can also revoke Mesa in the source's account settings at any time.</li>
</ul>
<p>Contact: the owner of the Mesa repository on GitHub, <a href="https://github.com/guillezorrilla">guillezorrilla</a>.</p>`,
);

export const TERMS = page(
  'Terms of use',
  `<ul>
<li>Mesa and this broker are provided as is, with no warranty of any kind.</li>
<li>You are responsible for using a connected source within its terms and your organization's policies.</li>
<li>This service can change or stop at any time. If it does, connections need reconnecting.</li>
</ul>
<p>Contact: the owner of the Mesa repository on GitHub, <a href="https://github.com/guillezorrilla">guillezorrilla</a>.</p>`,
);
