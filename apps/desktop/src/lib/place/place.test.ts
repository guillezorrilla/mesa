import { expect, test } from 'vitest';
import { machineBridge } from './machineBridge';
import { wordsOn } from './words';

test('a text about this Mac is about the machine while one is shown, and else untouched', () => {
  const text = "Kept in this Mac's Keychain. Your Mac sleeps, so the Mac's agents stop.";
  expect(wordsOn(text)).toBe(text);
  expect(wordsOn(text, 'tide-box')).toBe(
    "Kept in Mesa's own files on tide-box. tide-box sleeps, so tide-box's agents stop.",
  );
});

test('a call for a machine goes there and nowhere else; only a web page opens on the Mac', async () => {
  const there: string[][] = [];
  const mac: string[][] = [];
  let answered = 0;
  const bridge = machineBridge(
    'tide-box',
    async (args) => {
      there.push(args);
      return { ok: args[1] === 'sessions' };
    },
    async (args) => {
      mac.push(args);
      return { ok: true };
    },
    () => answered++,
  );
  await bridge(['--json', 'sessions']);
  await bridge(['--json', 'send', '--', 'abc', 'hello']);
  expect(there).toHaveLength(2);
  expect(answered).toBe(1);
  const page = ['--json', 'browser', 'external', '--', 'https://lantern.example/'];
  await bridge(page);
  expect(mac).toEqual([page]);
  for (const args of [
    ['--json', 'browser', 'external', '--', 'http://localhost:5173/'],
    ['--json', 'files', 'open', '--', 'lantern-cove', 'notes.md'],
    ['--json', 'vault', 'open'],
  ])
    expect(await bridge(args)).toMatchObject({ ok: false, error: { message: /tide-box/ } });
  expect(there).toHaveLength(2);
  expect(mac).toHaveLength(1);
});
