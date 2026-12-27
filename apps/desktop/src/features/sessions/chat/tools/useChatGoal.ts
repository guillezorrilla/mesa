import { useEffect, useEffectEvent, useState } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import { useKept } from '@/lib/keptValue';

type Goal = { text: string; delay: number; cycles: number; sent: number };
function read(raw?: string): Goal | undefined {
  if (!raw) return;
  try {
    return JSON.parse(raw);
  } catch {
    return;
  }
}

/** An open chat owns the timer. Restoring a saved goal never authorizes another send. */
export function useChatGoal(session: string, key: string | undefined, idle: boolean) {
  const [saved, save] = useKept(key && `${key}.goal`);
  const [active, activate] = useState<{ goal: Goal; now: boolean; key: string }>();
  const [error, fail] = useState('');
  const [open, setOpen] = useState(false);
  const call = useCall();
  const running = active?.key === key ? active : undefined;
  const goal = running?.goal ?? read(saved);
  const stop = () => {
    activate(undefined);
    save(undefined);
    fail('');
    setOpen(false);
  };
  const start = (goal: Goal, now: boolean) => {
    if (!key) return;
    save(JSON.stringify(goal));
    activate({ goal, now, key });
    fail('');
    setOpen(false);
  };
  const finish = useEffectEvent((attempt: typeof active, error?: string) => {
    if (!attempt || running !== attempt) return;
    if (error) {
      save(JSON.stringify(attempt.goal));
      fail(error);
      activate(undefined);
      return;
    }
    const next = { ...attempt.goal, sent: attempt.goal.sent + 1 };
    save(JSON.stringify(next));
    activate(
      next.cycles && next.sent >= next.cycles ? undefined : { ...attempt, goal: next, now: false },
    );
  });
  const reserve = useEffectEvent((goal: Goal) =>
    save(JSON.stringify({ ...goal, sent: goal.sent + 1 })),
  );
  const [sending, setSending] = useState(false);
  useEffect(() => {
    if (!running || !idle || sending) return;
    const { goal } = running;

    const timer = setTimeout(
      async () => {
        // Reserve this cycle before leaving the view could lose its acknowledgement.
        reserve(goal);
        setSending(true);
        const id = crypto.randomUUID();
        const result = await call('chat.submit', {
          session,
          action: 'remind',
          message: { id, text: goal.text, files: [] },
        });
        setSending(false);
        finish(
          running,
          !result.ok
            ? result.error.message
            : result.data.id !== id
              ? 'Could not confirm delivery. Check the chat.'
              : undefined,
        );
      },
      running.now ? 0 : goal.delay * 1000,
    );
    return () => {
      clearTimeout(timer);
    };
  }, [call, idle, running, session, sending]);
  return {
    goal,
    sending,
    running: Boolean(running),
    open,
    setOpen,
    error,
    stop,
    start,
    pause: () => {
      activate(undefined);
      setOpen(false);
    },
  };
}
