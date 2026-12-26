import type { Gate, OpenGate } from '@mesa/core';
import { command, commandWith } from '../spec';

/** Decision gate commands (CONTEXT.md, Decision gate): the open ones, and a person resolving one. */
export const gatesCommands = {
  'gates.list': command<{ gates: OpenGate[] }>('gates'),
  // The app runs outside any Mesa window, so the person's resolve goes through.
  // `ownWords` is an answer that is none of its options.
  'gates.resolve': commandWith<{ id: string; option: string; ownWords?: boolean }, Gate>(
    ({ id, option, ownWords }) => [
      'gates',
      'resolve',
      ...(ownWords ? ['--own-words'] : []),
      id,
      '--',
      option,
    ],
  ),
};
