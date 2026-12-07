import { join } from 'node:path';
import { expect, test } from 'vitest';
import { claimsDone, turnEvidence } from '../../decisions/done-check.js';
import { decisionLog } from '../../decisions/log.js';
import { assistedAgent, fixedClock, plantTranscript, tempDir } from '../../testing/index.js';
import { claudeTranscriptReader } from './transcripts.js';

// The evidence site at a turn's end (ADR-0019, 2026-12-07): when a reply calls the work done, Mesa
// asks the Decision model whether the turn shows it, and continues the turn once when it is sure not.

const NATIVE_ID = '7d1e5a52-0b8c-4c43-9b7e-2f6a1c3d9e10';
const CWD = '/src/lantern-cove';

/** A turn of the tide import: a prompt, one Bash call with its output, then the reply. */
const TURN = [
  {
    type: 'user',
    cwd: CWD,
    message: { role: 'user', content: 'Make the feed import retry on 503' },
  },
  {
    type: 'assistant',
    message: {
      role: 'assistant',
      content: [
        { type: 'tool_use', id: 'toolu_1', name: 'Bash', input: { command: 'pnpm test tide' } },
      ],
    },
  },
  {
    type: 'user',
    message: {
      role: 'user',
      content: [{ type: 'tool_result', tool_use_id: 'toolu_1', content: 'Tests 4 passed (4)' }],
    },
  },
  { type: 'assistant', message: { role: 'assistant', content: 'Fixed: the import retries.' } },
];

const stop = (extra: object = {}) =>
  JSON.stringify({
    session_id: NATIVE_ID,
    hook_event_name: 'Stop',
    last_assistant_message: 'Fixed: the import now retries on 503.',
    stop_hook_active: false,
    ...extra,
  });

test('a reply that calls work done is told from one that does not', () => {
  expect(claimsDone('Fixed: the import now retries on 503.')).toBe(true);
  expect(claimsDone('All tests pass and it is merged.')).toBe(true);
  expect(claimsDone('Which branch should the import read from?')).toBe(false);
  // A question that names a done word asks; it claims nothing.
  expect(claimsDone('Should I mark the import done?')).toBe(false);
});

test("a turn's evidence is what it ran after the last prompt, with each output's end", () => {
  const home = tempDir();
  const earlier = [
    { type: 'user', cwd: CWD, message: { role: 'user', content: 'Read the feed' } },
    {
      type: 'assistant',
      message: {
        role: 'assistant',
        content: [
          { type: 'tool_use', id: 'toolu_0', name: 'Read', input: { file_path: 'feed.ts' } },
        ],
      },
    },
    {
      type: 'user',
      message: {
        role: 'user',
        content: [{ type: 'tool_result', tool_use_id: 'toolu_0', content: 'old' }],
      },
    },
  ];
  const file = plantTranscript(home, NATIVE_ID, CWD, [...earlier, ...TURN]);
  const evidence = turnEvidence(claudeTranscriptReader.messages(file));
  expect(evidence).toContain('pnpm test tide');
  expect(evidence).toContain('Tests 4 passed (4)');
  expect(evidence).not.toContain('feed.ts');
  expect(
    turnEvidence(
      claudeTranscriptReader.messages(plantTranscript(home, NATIVE_ID, CWD, TURN.slice(0, 1))),
    ),
  ).toBe('');
});

test('a done claim the model is sure the turn does not show continues the turn once, and is logged', async () => {
  const { mesa, world, home } = await assistedAgent('claude', NATIVE_ID);
  plantTranscript(home, NATIVE_ID, CWD, TURN);
  world.lean({ p: 0.02 });
  const event = await mesa.hookEvent('claude', stop(), { continues: true });
  if (!event || !('instruction' in event) || !event.instruction) throw new Error('not continued');
  const output = JSON.parse(event.instruction);
  expect(output.decision).toBe('block');
  expect(output.reason).toContain('does not see evidence in this turn that the work is done');
  expect(output.reason).toContain('advice only, it never acts');
  const log = decisionLog({
    dir: join(home, '.mesa', 'default', 'decision-log'),
    clock: fixedClock(),
    newId: () => 'x',
  });
  expect(log.read().filter((e) => 'site' in e && e.site === 'evidence')).toMatchObject([
    { answer: 'unsupported', changed: true, by: 'jev', status: 'accepted' },
  ]);
  // The continued turn's own Stop is not checked again.
  const again = await mesa.hookEvent('claude', stop({ stop_hook_active: true }), {
    continues: true,
  });
  expect(again && 'instruction' in again && again.instruction).toBeFalsy();
  expect(world.requests).toHaveLength(1);
});

test('a turn that shows its work, a reply with no done claim, a turn that ran nothing, assistance off or no model ends as it was', async () => {
  const { mesa, world, home, person } = await assistedAgent('claude', NATIVE_ID);
  plantTranscript(home, NATIVE_ID, CWD, TURN);
  const shown = await mesa.hookEvent('claude', stop(), { continues: true });
  expect(shown && 'instruction' in shown && shown.instruction).toBeFalsy();
  expect(world.requests).toHaveLength(1);
  const question = stop({ last_assistant_message: 'Which branch should the import read from?' });
  const asked = await mesa.hookEvent('claude', question, { continues: true });
  expect(asked && 'instruction' in asked && asked.instruction).toBeFalsy();
  expect(world.requests).toHaveLength(1);
  world.lean({ p: 0.02 });
  // A turn that ran nothing answers; it reports no work, so nothing is asked.
  plantTranscript(home, NATIVE_ID, CWD, [TURN[0] as object, TURN[3] as object]);
  const answered = await mesa.hookEvent('claude', stop(), { continues: true });
  expect(answered && 'instruction' in answered && answered.instruction).toBeFalsy();
  plantTranscript(home, NATIVE_ID, CWD, TURN);
  mesa.decisions.setOff(true);
  const off = await mesa.hookEvent('claude', stop(), { continues: true });
  expect(off && 'instruction' in off && off.instruction).toBeFalsy();
  mesa.decisions.setOff(false);
  await person.decisions.use('none');
  const none = await mesa.hookEvent('claude', stop(), { continues: true });
  expect(none && 'instruction' in none && none.instruction).toBeFalsy();
  expect(world.requests).toHaveLength(1);
});
