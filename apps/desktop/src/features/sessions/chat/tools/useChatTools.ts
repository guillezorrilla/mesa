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
import { useState } from 'react';
import type { Passage } from '../actions/useMessageActions';
import type { TurnFile } from '../messages/turnEdits';
import { useChatAssist } from './useChatAssist';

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

export function useChatTools(
  session: string,
  supported: boolean,
  workspace?: WorkspaceTools,
  run?: string,
) {
  const [active, setActive] = useState<Destination>('Sessions');
  const [changes, selectChanges] = useState<{ turn: string; files: TurnFile[] }>();
  const [settings, showSettings] = useState(false);
  const [quote, setQuote] = useState<Passage>();
  const [question, change] = useState('');
  const [history, save] = useState<{ id: string; text: string }[]>([]);
  const [summary, setSummary] = useState<{ run?: string; text: string }>();
  const { error, pending, guard, send, reset } = useChatAssist(session);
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
    send(action, body, (reply) => {
      if (action === 'summary') setSummary({ run, text: reply });
      else {
        save([
          ...history,
          { id: crypto.randomUUID(), text: entry },
          { id: crypto.randomUUID(), text: `Answer: ${reply}` },
        ]);
        change((last) => (last === question ? '' : last));
        setQuote((last) => (last === quote ? undefined : last));
      }
    });
  };
  return {
    active,
    supported,
    guard,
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
    summary: summary?.run === run ? summary?.text : undefined,
    pending,
    error,
    request,
    clear: () => {
      save([]);
      setQuote(undefined);
      change('');
      reset();
    },
  };
}
