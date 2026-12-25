import type { PrDetail, PrDraft } from '@mesa/core';
import { commentPlace } from '@mesa/core/browser';
import { useState } from 'react';
import { TabLine } from '@/components/controls/TabLine';
import { Muted } from '@/components/text/Muted';
import { Button } from '@/components/ui/button';
import { PrCommentsTab } from './PrCommentsTab';
import { PrFilesTab } from './PrFilesTab';

const TABS = ['comments', 'drafts', 'files'] as const;
type DetailTab = (typeof TABS)[number];

/** Drafts when there are any, else my comments when there are any, else the files. */
const firstTab = (pr: PrDetail): DetailTab =>
  pr.drafts.length ? 'drafts' : pr.threads.some((t) => t.mine) ? 'comments' : 'files';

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
  const mine = pr.threads.filter((t) => t.mine);
  const [chosen, setChosen] = useState<DetailTab | undefined>(() =>
    TABS.find((name) => name === props.tab),
  );
  const tab = chosen ?? firstTab(pr);
  const choose = (name: DetailTab) => {
    setChosen(name);
    props.onTab?.(name);
  };
  const counted = (label: string, n: number) => (
    <>
      {label}
      <span className="ml-1.5 text-muted-foreground tabular-nums">{n}</span>
    </>
  );
  const tabs = [
    ['comments', counted('Your comments', mine.length)],
    ['drafts', counted('Drafts', pr.drafts.length)],
    ['files', counted('Files', pr.files.length)],
  ] as const;
  return (
    <div className="space-y-1">
      <TabLine
        label="Pull request detail"
        tabs={tabs}
        value={tab}
        onChange={choose}
        className="border-b"
      />
      <div role="tabpanel" data-testid={`pr-tab-${tab}`}>
        {tab === 'comments' && <PrCommentsTab threads={mine} onResolve={props.onResolve} />}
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
