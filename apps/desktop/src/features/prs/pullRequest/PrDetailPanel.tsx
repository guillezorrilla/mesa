import type { PrDetail, PrDraft } from '@mesa/core';
import { commentPlace } from '@mesa/core/browser';
import { useState } from 'react';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { PrCommentsTab } from './PrCommentsTab';
import { PrFilesTab } from './PrFilesTab';

const TABS = ['comments', 'drafts', 'files'] as const;
type DetailTab = (typeof TABS)[number];

/** Drafts when there are any, else my comments when there are any, else the files. */
const firstTab = (pr: PrDetail): DetailTab =>
  pr.drafts.length ? 'drafts' : pr.threads.length ? 'comments' : 'files';

/**
 * The PR's detail under its status: my threads with the author's last reply, my Pending drafts
 * (each can be discarded), and the changed files. Provider text is shown as plain text.
 */
export function PrDetailPanel(props: {
  pr: PrDetail;
  onDiscard: (draft: PrDraft) => void;
  /** Resolves a thread or opens it again; absent where Mesa cannot (Bitbucket). */
  onResolve?: (thread: string, resolved: boolean) => void;
  /** The tab last picked on this PR, kept by the app across visits; else the first that has items. */
  tab?: string;
  onTab?: (tab: DetailTab) => void;
}) {
  const { pr } = props;
  const [chosen, setChosen] = useState<DetailTab | undefined>(() =>
    TABS.find((name) => name === props.tab),
  );
  const tab = chosen ?? firstTab(pr);
  const choose = (name: DetailTab) => {
    setChosen(name);
    props.onTab?.(name);
  };
  const tabs: [DetailTab, string, number][] = [
    ['comments', 'Your comments', pr.threads.length],
    ['drafts', 'Drafts', pr.drafts.length],
    ['files', 'Files', pr.files.length],
  ];
  return (
    <div className="space-y-1">
      <div role="tablist" aria-label="Pull request detail" className="flex gap-6 border-b">
        {tabs.map(([name, label, n]) => (
          <button
            key={name}
            type="button"
            role="tab"
            aria-selected={tab === name}
            className="-mb-px whitespace-nowrap border-b-2 border-transparent pb-2.5 text-muted-foreground text-sm hover:text-foreground aria-selected:border-foreground aria-selected:font-medium aria-selected:text-foreground"
            onClick={() => choose(name)}
          >
            {label}
            <span className="ml-1.5 text-muted-foreground tabular-nums">{n}</span>
          </button>
        ))}
      </div>
      <div role="tabpanel" data-testid={`pr-tab-${tab}`}>
        {tab === 'comments' && <PrCommentsTab threads={pr.threads} onResolve={props.onResolve} />}
        {tab === 'drafts' &&
          (pr.drafts.length ? (
            pr.drafts.map((d) => (
              <Item
                key={d.id}
                where={commentPlace(d)}
                aside={
                  <Button variant="ghost" size="xs" onClick={() => props.onDiscard(d)}>
                    Discard
                  </Button>
                }
              >
                <p className="whitespace-pre-wrap">{d.body}</p>
              </Item>
            ))
          ) : (
            <Muted className="py-4">No pending drafts.</Muted>
          ))}
        {tab === 'files' && <PrFilesTab pr={pr} />}
      </div>
    </div>
  );
}

function Item(props: { where: string; aside: React.ReactNode; children: React.ReactNode }) {
  return (
    <div className="grid grid-cols-[1fr_auto] gap-x-4 border-b py-3 text-sm last:border-b-0">
      <div className="min-w-0">
        <div className="mb-1 truncate font-mono text-muted-foreground text-xs">{props.where}</div>
        {props.children}
      </div>
      <div className="self-start">{props.aside}</div>
    </div>
  );
}
