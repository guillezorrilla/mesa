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
    turn: Turn;
    onTurn: (patch: Partial<Turn>) => void;
    onSession: (id: string) => void;
  },
) {
  const { ask, conversation, turn, thread } = props;
  const call = useCall();
  const [choosing, choose] = useState(false);
  const [error, setError] = useState<string>();
  const startFix = useStartFix({ ...props, onError: setError });
  const { projects } = ask.project;
  const linked = [conversation.project, thread.project, props.source?.project].find(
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
          question: `Fix this in the code. It was asked: ${turn.question}`,
          answer: turn.reply,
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
    error,
    /** Straight away in the project already known, else once one is chosen. */
    fix: () => (linked ? void start(linked) : choose(true)),
    pick: (project: string) => void start(project),
    cancel: () => {
      setError(undefined);
      choose(false);
    },
  };
}
