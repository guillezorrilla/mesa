// The terms the vendors' app listings link to (ADR-0014). The privacy policy is the site's, site/privacy.html.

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

export const TERMS = page(
  'Terms of use',
  `<ul>
<li>Mesa and this broker are provided as is, with no warranty of any kind.</li>
<li>You are responsible for using a connected source within its terms and your organization's policies.</li>
<li>This service can change or stop at any time. If it does, connections need reconnecting.</li>
</ul>
<p>Contact: the owner of the Mesa repository on GitHub, <a href="https://github.com/guillezorrilla">guillezorrilla</a>.</p>`,
);
