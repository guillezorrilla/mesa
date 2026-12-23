// @vitest-environment happy-dom
import type { About, CommandReference } from '@mesa/core';
import { act } from 'react';
import { expect, test } from 'vitest';
import {
  click,
  envelope,
  failure,
  fakeBridge,
  fakePlatform,
  fill,
  press,
  renderWithMesa,
  toastTexts,
} from '@/lib/testing';
import { App } from '../App';

test('the Help screen lists every command from mesa help --agent, with its flags and example', async () => {
  const reference: CommandReference[] = [
    {
      name: 'send',
      usage: 'mesa send <session> <prompt> [--force]',
      description: "Type a prompt into a session's agent, then Enter",
      args: [
        { name: 'session', required: true },
        { name: 'prompt', required: true },
      ],
      flags: [
        { name: 'force', type: 'boolean', required: false, description: 'Send to a shell too' },
      ],
      example: 'mesa send a1b2c3d4 "run the tests"',
    },
    {
      name: 'init',
      usage: 'mesa init --vault <string>',
      description: 'Create the profile directory and its config.yaml, and lay out its vault',
      args: [],
      flags: [{ name: 'vault', type: 'string', required: true, description: 'The vault path' }],
      example: 'mesa init --vault ~/vault',
    },
  ];
  const { bridge, calls } = fakeBridge({ help: () => envelope(reference) });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('nav-help')[0]);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (item) => item.textContent?.trim() === 'Command reference',
    ),
  );

  expect(calls).toContainEqual(['--json', 'help', '--agent', '--all']);
  const commands = byTestId('help-command');
  expect(commands.map((c) => c.querySelector('h3')?.textContent)).toEqual([
    'mesa send <session> <prompt> [--force]',
    'mesa init --vault <string>',
  ]);
  expect(commands[0]?.textContent).toContain("Type a prompt into a session's agent, then Enter");
  expect(commands[0]?.textContent).toContain('--force boolean: Send to a shell too');
  expect(commands[1]?.textContent).toContain('--vault string, required: The vault path');
  expect(byTestId('help-example').map((e) => e.textContent)).toEqual([
    'mesa send a1b2c3d4 "run the tests"',
    'mesa init --vault ~/vault',
  ]);
});

const ABOUT: About = {
  version: '0.1.0-beta.6',
  build: '512',
  license: 'MIT',
  links: {
    docs: 'https://docs.test',
    support: 'https://support.test',
    releases: 'https://releases.test',
  },
  attributions: [],
};

test('About Mesa opens from the Help menu and from the macOS app menu', async () => {
  let aboutMenu = () => {};
  const platform = fakePlatform({
    menu: {
      onAbout: async (handler) => {
        aboutMenu = handler;
        return () => {};
      },
    },
  });
  const { bridge } = fakeBridge({ about: () => envelope(ABOUT) });
  const byTestId = await renderWithMesa(<App />, bridge, platform);
  await click(byTestId('nav-help')[0]);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (item) => item.textContent?.trim() === 'About Mesa',
    ),
  );
  expect(byTestId('about-screen')[0]?.textContent).toContain('Version 0.1.0-beta.6 (build 512)');

  await click(byTestId('nav-help')[0]);
  await click(
    [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (item) => item.textContent?.trim() === 'Command reference',
    ),
  );
  expect(byTestId('about-screen')).toEqual([]);
  await act(async () => aboutMenu());
  expect(byTestId('about-screen')).toHaveLength(1);
});

const helpItem = (label: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
    (item) => item.textContent?.trim() === label,
  );

test('Send feedback in the Help menu sends from the screen in view and thanks; a failure keeps the text', async () => {
  let answer: unknown = failure(
    "Couldn't send feedback, check your connection and try again",
    'internal',
  );
  const { bridge, calls } = fakeBridge({
    about: () => envelope(ABOUT),
    feedback: () => answer,
  });
  const byTestId = await renderWithMesa(<App />, bridge);
  await click(byTestId('nav-help')[0]);
  await click(helpItem('Send feedback'));

  const dialog = byTestId('feedback-dialog')[0];
  expect(dialog?.textContent).toContain('Nothing else is sent.');
  expect(byTestId('feedback-attached')[0]?.textContent).toBe(
    'Mesa 0.1.0-beta.6 (build 512), from sessions',
  );
  const send = byTestId('send-feedback')[0] as HTMLButtonElement;
  expect(send.disabled).toBe(true);
  await fill('feedback-message', 'The board loses my place');
  expect(send.disabled).toBe(false);

  await click(send);
  expect(calls).toContainEqual([
    '--json',
    'feedback',
    '--from=sessions',
    '--',
    'The board loses my place',
  ]);
  expect(byTestId('feedback-error')[0]?.textContent).toContain('check your connection');
  expect((document.getElementById('feedback-message') as HTMLTextAreaElement).value).toBe(
    'The board loses my place',
  );

  answer = envelope({ sent: true });
  await press(document.getElementById('feedback-message'), 'Enter', { metaKey: true });
  expect(byTestId('feedback-dialog')).toEqual([]);
  expect(toastTexts(byTestId)).toContain('Thanks, feedback sent');
});
