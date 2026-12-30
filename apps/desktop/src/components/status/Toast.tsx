import { ArrowRight, CircleCheck, type LucideIcon, TriangleAlert, X } from 'lucide-react';
import {
  createContext,
  type ReactNode,
  use,
  useCallback,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { IconButton } from '@/components/controls/IconButton';
import { usePlace } from '@/lib/place/usePlace';
import { useWords } from '@/lib/place/words';
import { useLatest } from '@/lib/useLatest';
import { Alert } from '../ui/alert';
import { Button } from '../ui/button';

/**
 * How a toast looks and lasts (ADR-0009 amendment): a confirmation is neutral, shows every time,
 * and goes by itself; an alert (a failure or a warning) is warm, shows once however often it
 * comes, and stays until dismissed.
 */
type Tone = 'confirmation' | 'alert';
/**
 * A link a toast may carry: following it goes somewhere else in the app (an arrow), or with its
 * own `icon` acts (Undo), and dismisses the toast.
 */
export type ToastLink = { label: string; onFollow: () => void; icon?: LucideIcon };
export type Message = { text: string; tone: Tone; link?: ToastLink };

/**
 * A confirmation; with the warning a recorded command's data carries (no receipt, a skill not
 * synced) after it, an alert, which stays, so a gap in the audit trail never goes unseen.
 */
export const said = (message: string, data?: { warning?: string }): Message =>
  data?.warning
    ? { text: `${message}; ${data.warning}`, tone: 'alert' }
    : { text: message, tone: 'confirmation' };

/**
 * No confirmation, only the warning a command's data carries, as an alert: for an action whose
 * result the screen already shows.
 */
export const warningOf = (data?: { warning?: string }): Message | undefined =>
  data?.warning ? { text: data.warning, tone: 'alert' } : undefined;

// ponytail: long enough to read one line; a setting if someone reads slower.
/** How long a confirmation stays. */
export const CONFIRMATION_MS = 4000;

/** On a list that ends in the toasts' corner: room to scroll its end out from under one. */
export const ABOVE_TOAST = 'in-[body:has([data-testid=toast])]:pb-36';

const ToastContext = createContext<(text: string, tone?: Tone, link?: ToastLink) => void>(() => {});
const SettledContext = createContext<(text: string) => void>(() => {});
const InPlaceContext = createContext<(text: string) => () => void>(() => () => {});

/**
 * Shows toasts by their tone; `useToast()` returns the function that adds one, an alert unless
 * told, with a link when given. One inside another leaves its toasts to that one unless `apart`:
 * its children are in a window of their own.
 */
export function ToastProvider({
  children,
  apart = true,
}: {
  children: ReactNode;
  apart?: boolean;
}) {
  // Read as it is called: the functions stay the same, as a read that alerts starts over with them.
  const outer = useLatest({
    apart,
    show: useToast(),
    settled: useSettled(),
    say: use(InPlaceContext),
  });
  const [messages, setMessages] = useState<(Message & { id: number })[]>([]);
  const last = useRef(0);
  /** The failures the screen says in place now, one entry for each place. */
  const inPlace = useRef<string[]>([]);
  const words = useWords();
  // What failed while a machine was away is over once it is back.
  const { live } = usePlace();
  const [lastLive, setLastLive] = useState(live);
  if (live !== lastLive) {
    setLastLive(live);
    if (live) setMessages([]);
  }
  const dismiss = useCallback(
    (id: number) => setMessages((all) => all.filter((m) => m.id !== id)),
    [],
  );
  const show = useCallback(
    (text: string, tone: Tone = 'alert', link?: ToastLink) => {
      if (!outer.current.apart) return outer.current.show(text, tone, link);
      const id = ++last.current;
      if (tone === 'confirmation') {
        setMessages((all) => [...all, { id, text, tone, link }]);
        setTimeout(() => dismiss(id), CONFIRMATION_MS);
        return;
      }
      // Nor is one the screen says in place.
      if (inPlace.current.includes(text)) return;
      // An alert already showing is not repeated: several screens can hit the same failure.
      setMessages((all) =>
        all.some((m) => m.tone === 'alert' && m.text === text)
          ? all
          : [...all, { id, text, tone, link }],
      );
    },
    [dismiss, outer],
  );
  const settled = useCallback(
    (text: string) => {
      outer.current.settled(text);
      setMessages((all) =>
        all.some((m) => m.text === text) ? all.filter((m) => m.text !== text) : all,
      );
    },
    [outer],
  );
  const sayInPlace = useCallback(
    (text: string) => {
      if (!outer.current.apart) return outer.current.say(text);
      inPlace.current.push(text);
      settled(text);
      return () => {
        inPlace.current.splice(inPlace.current.indexOf(text), 1);
      };
    },
    [settled, outer],
  );
  // Back in the app's window, its toasts join the ones there.
  const joinOuter = useEffectEvent(() => {
    for (const { text, tone, link } of messages) outer.current.show(text, tone, link);
    setMessages([]);
  });
  useEffect(() => {
    if (!apart) joinOuter();
  }, [apart]);
  return (
    <ToastContext value={show}>
      <SettledContext value={settled}>
        <InPlaceContext value={sayInPlace}>{children}</InPlaceContext>
      </SettledContext>
      <div
        data-toasts
        aria-live="polite"
        className="pointer-events-auto fixed right-4 bottom-4 z-[60] flex w-[min(28rem,calc(100vw-2rem))] flex-col gap-2"
      >
        {messages.map((m) => (
          <Alert
            key={m.id}
            data-testid="toast"
            role={m.tone === 'alert' ? 'alert' : 'status'}
            data-tone={m.tone}
            className="fade-in slide-in-from-bottom-2 animate-in shadow-lg"
          >
            {m.tone === 'alert' ? (
              <TriangleAlert className="text-state-waiting" />
            ) : (
              <CircleCheck className="text-muted-foreground" />
            )}
            <div className="flex items-start justify-between gap-2">
              {/* min-w-0 and wrapping anywhere: a long path never pushes Dismiss out of view. */}
              <div className="grid min-w-0 gap-1">
                <pre className="whitespace-pre-wrap font-sans text-sm [overflow-wrap:anywhere]">
                  {words(m.text)}
                </pre>
                {m.link && (
                  <Button
                    variant="link"
                    size="xs"
                    data-testid="toast-link"
                    className="h-auto justify-self-start px-0 has-[>svg]:px-0"
                    onClick={() => {
                      m.link?.onFollow();
                      dismiss(m.id);
                    }}
                  >
                    {m.link.icon && <m.link.icon aria-hidden />}
                    {m.link.label}
                    {!m.link.icon && <ArrowRight aria-hidden />}
                  </Button>
                )}
              </div>
              <IconButton
                size="icon"
                className="size-6 shrink-0"
                icon={X}
                label="Dismiss"
                onClick={() => dismiss(m.id)}
              />
            </div>
          </Alert>
        ))}
      </div>
    </ToastContext>
  );
}

export const useToast = () => use(ToastContext);
/** Takes the alert of that text away once what it says is mended. */
export const useSettled = () => use(SettledContext);
/** For what says a failure in place: while it shows, no toast says the same. */
export function useSaidInPlace(text: string) {
  const say = use(InPlaceContext);
  useLayoutEffect(() => say(text), [say, text]);
}
