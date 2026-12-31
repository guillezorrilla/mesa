import { GENERAL_PROJECT } from '@mesa/core/browser';
import { useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Conversation, Turn } from './threads';
import type { AskProps, useAsk } from './useAsk';
import { useStartFix } from './useStartFix';

/** Fixes what an answer found, in a session of the project that holds the code. */
export function useFixInCode(
  props: AskProps & {
    ask: ReturnType<typeof useAsk>;
    conversation: Conversation;
    onTurn: (patch: Partial<Turn>) => void;
    onSession: (id: string) => void;
  },
) {
  const { ask, conversation, thread, source } = props;
  const call = useCall();
  const [choosing, choose] = useState(false);
  const [error, setError] = useState<string>();
  const startFix = useStartFix({ ...props, onError: setError });
  const { projects } = ask.project;
  // A new worktree lacks what a source checkout adds, so that project is never taken unasked.
  const origin = source?.checkout ? undefined : source?.project;
  const linked = [conversation.project, thread.project, origin].find(
    (name) =>
      name !== GENERAL_PROJECT && projects.some((each) => each.name === name && each.exists),
  );
  const start = (project: string) =>
    props.submission.act(async () => {
      setError(undefined);
      const checkout = project === conversation.project ? conversation.checkout : undefined;
      const { request, sent, response, error } = ask.message.ask;
      const asked = await call('api.investigate', {
        project,
        checkout,
        ask: {
          kind: 'fix',
          question: 'Fix in the code what this conversation found.',
          // The new session saw none of it, and the last answer alone may only say yes.
          answer: conversation.turns
            .flatMap((turn) => (turn.reply ? [`Asked: ${turn.question}\n\n${turn.reply}`] : []))
            .join('\n\n'),
          request,
          sent,
          response,
          error,
        },
      });
      if (!asked.ok || !asked.data.prompt) {
        setError(asked.ok ? 'The message is empty.' : asked.error.message);
        return undefined;
      }
      return startFix({ ...conversation, project, checkout }, asked.data.prompt);
    });
  return {
    projects,
    choosing,
    acting: props.submission.acting,
    /** The chat's session holds a linked checkout, so the fix is handed back to it. */
    here: !!conversation.checkout && linked === conversation.project,
    error,
    /** Straight away in the project already known, else once one is chosen. */
    fix: () => (linked ? void start(linked) : choose(true)),
    pick: (project: string) => void start(project),
    cancel: () => {
      // What already started cannot be taken back here.
      if (props.submission.acting) return;
      setError(undefined);
      choose(false);
    },
  };
}
