// @vitest-environment happy-dom
import { expect, test } from 'vitest';
import '@/lib/testing/editor';
import { colourWith } from './colourCode';

test("code gets the editor's colours on its own text, by any name of its language", async () => {
  const colour = colourWith(false);
  const code = "const tide: number = 3;\n\n\tif (tide < 4) return 'low & slack';";
  for (const name of ['ts', 'typescript', 'TypeScript']) {
    const lines = await colour(code, name);
    expect(lines?.map((line) => line.map(({ text }) => text).join('')).join('\n')).toBe(code);
    expect(new Set(lines?.flat().map(({ className }) => className)).size).toBeGreaterThan(1);
  }
  // With no JSON file opened first.
  const json = await colour('{"id": 9007199254740993, "name": {{name}}}', 'json');
  expect(new Set(json?.flat().map(({ className }) => className)).size).toBeGreaterThan(1);
  expect(await colour('graph TD', 'mermaid')).toBeUndefined();
});
