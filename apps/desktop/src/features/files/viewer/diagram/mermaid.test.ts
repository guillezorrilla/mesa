import { expect, test } from 'vitest';
import { drawMermaid } from './mermaid';

const svgOf = async (text: string) => {
  const drawn = await drawMermaid(text, false);
  if ('error' in drawn) throw new Error(drawn.error);
  return drawn.svg;
};

test('a diagram is an SVG with a size of its own', async () => {
  expect(await svgOf('flowchart LR\n  Pier --> Lamp')).toMatch(
    /^<svg width="[\d.]+" height="[\d.]+"/,
  );
});

test('text that does not parse gives the error', async () => {
  const drawn = await drawMermaid('flowchart LR\n  Pier --', false);
  expect('error' in drawn && drawn.error).toContain('Pier');
});

const LOOSE = '%%{init: {"securityLevel": "loose", "flowchart": {"htmlLabels": true}}}%%\n';
test.each([
  ['a script in a label', 'flowchart LR\n  A["<script>window.ran = 1</script>Pier"] --> B'],
  ['a handler in a label', 'flowchart LR\n  A["<img src=x onerror=window.ran=1>Pier"] --> B'],
  ['a link that is a script', 'flowchart LR\n  A --> B\n  click A "javascript:window.ran=1"'],
  ['a call to a function', 'flowchart LR\n  A --> B\n  click A call ran()'],
  [
    'a directive that asks for the loose mode',
    `${LOOSE}flowchart LR\n  A["<iframe src='https://example.com'></iframe>Pier"] --> B\n  click A "javascript:window.ran=1"`,
  ],
])('%s leaves nothing that runs', async (_, text) => {
  const svg = await svgOf(text);
  expect(svg).not.toMatch(/<(script|iframe|object|embed)\b/i);
  expect(svg).not.toMatch(/<[^>]*\son\w+\s*=/i);
  expect(svg).not.toMatch(/(href|src)\s*=\s*["']?\s*javascript:/i);
});
