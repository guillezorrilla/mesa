import type { TreeRow } from '@mesa/core';
import {
  Blocks,
  Database,
  FileDiff,
  FileText,
  MessagesSquare,
  NotebookText,
  PanelsTopLeft,
  Pin,
} from 'lucide-react';
import { useState, useTransition } from 'react';
import { useCall } from '@/lib/calls/useCommand';
import type { Passage } from '../actions/useMessageActions';
import type { TurnFile } from '../messages/turnEdits';

export const destinations = [
  ['Sessions', PanelsTopLeft],
  ['Memory', Database],
  ['MCP tools', Blocks],
  ['Summary', NotebookText],
  ['Side chat', MessagesSquare],
  ['Artifacts', FileText],
  ['Pins', Pin],
  ['All changes', FileDiff],
] as const;
export type Destination = (typeof destinations)[number][0];
export type WorkspaceTools = {
  host: HTMLDivElement | null;
  rows: readonly TreeRow[];
  select?: (id: string) => void;
  open: () => void;
  back: () => void;
  crew: () => void;
};

export function useChatTools(session: string, workspace?: WorkspaceTools) {
  const [active, setActive] = useState<Destination>('Sessions');
  const [changes, selectChanges] = useState<{ turn: string; files: TurnFile[] }>();
  const [settings, showSettings] = useState(false);
  const [quote, setQuote] = useState<Passage>();
  const [question, change] = useState('');
  const [history, save] = useState<{ id: string; text: string }[]>([]);
  const [summary, setSummary] = useState('');
  const [error, fail] = useState<{ action: string; message: string }>();
  const [pending, start] = useTransition();
  const call = useCall();
  const open = workspace
    ? (next: Destination, passage?: Passage) => {
        if (passage) setQuote(passage);
        setActive(next);
        workspace.open();
      }
    : undefined;
  const request = (action: 'aside' | 'summary', text: string) => {
    if (!text.trim() || pending) return;
    const entry = [quote && `Quoted passage:\n${quote.text}`, `Question: ${question}`]
      .filter(Boolean)
      .join('\n');
    const body =
      action === 'aside' ? [...history.map((line) => line.text), entry].join('\n\n') : text;
    fail(undefined);
    start(async () => {
      const result = await call('chat.assist', { session, action, text: body });
      if (!result.ok) {
        fail({ action, message: result.error.message });
        return;
      }
      if (action === 'summary') setSummary(result.data.text);
      else {
        save([
          ...history,
          { id: crypto.randomUUID(), text: entry },
          { id: crypto.randomUUID(), text: `Answer: ${result.data.text}` },
        ]);
        change((last) => (last === question ? '' : last));
        setQuote((last) => (last === quote ? undefined : last));
      }
    });
  };
  return {
    active,
    open,
    changes,
    seeAll: open
      ? (turn: string, files: TurnFile[]) => {
          selectChanges({ turn, files });
          open('All changes');
        }
      : undefined,
    settings,
    showSettings,
    question,
    change,
    quote,
    setQuote,
    history,
    summary,
    pending,
    error,
    request,
    clear: () => {
      save([]);
      setQuote(undefined);
      change('');
      fail(undefined);
    },
  };
}
