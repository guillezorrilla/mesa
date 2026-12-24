import type { ManagedRow, ShareAudience, SharePreview } from '@mesa/core';
import { counted, formatBytes, sessionTitle } from '@mesa/core/browser';
import {
  FileDiff,
  FolderGit2,
  ListTree,
  LockKeyhole,
  MessageSquare,
  ShieldCheck,
} from 'lucide-react';
import { useState } from 'react';
import { Stat } from '@/components/figures/Stat';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Button } from '@/components/ui/button';
import { Label } from '@/components/ui/label';
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select';
import { Switch } from '@/components/ui/switch';
import type { Company } from '@/features/organization/company';
import { useOpenSettings } from '@/features/settings/useOpenSettings';
import { type CommandError, useCall, useCommand } from '@/lib/calls/useCommand';
import type { ShareChoice } from '@/lib/client/sessions/share';
import { PlaceText } from '@/lib/place/PlaceText';
import { useNow } from '@/lib/time/useNow';
import { AudienceFact } from './AudienceFact';
import { ShareFact } from './ShareFact';
import { ShareTooBig } from './ShareTooBig';
import { day, hasCompanyKey, LAST_TURNS, readers, reasonOf, shareError } from './shareWords';
import { useSharePreview } from './useSharePreview';

const DAYS = [1, 3, 7, 14, 30];

/** Before a session is shared: what leaves this Mac, for how long, and to which store. */
export function NewShareDialog(props: {
  row: ManagedRow;
  company?: Company;
  onShared: () => Promise<void>;
  onClose: () => void;
}) {
  const now = useNow();
  const { row, company } = props;
  const call = useCall();
  const openSettings = useOpenSettings();
  const store = useCommand('share.store');
  const [last, setLast] = useState<number>();
  const [diff, setDiff] = useState(true);
  const [picked, setPicked] = useState<'mesa' | 'own'>();
  const [asked, setAsked] = useState<ShareAudience>();
  const [days, setDays] = useState(7);
  const [sharing, setSharing] = useState(false);
  const [refused, setRefused] = useState<CommandError>();
  const choice: ShareChoice = { session: row.id, last, diff, store: picked, audience: asked, days };
  const { preview, error, counting } = useSharePreview(choice);
  // What the diff has while it is in, still told once it is switched off.
  const [withDiff, setWithDiff] = useState<SharePreview>();
  if (preview && diff && preview !== withDiff) setWithDiff(preview);
  const known = preview ?? withDiff;
  const tooLarge = (error?.details as { allTurns?: number } | undefined)?.allTurns;
  const turns = known?.allTurns ?? tooLarge;
  // A project can keep its shares to the person's own bucket, whatever was picked.
  const own = preview?.own ?? (picked ?? store.data?.store) === 'own';
  const hasOwn = Boolean(store.data?.bucket && store.data.key);
  const audience = asked ?? preview?.audience ?? (hasCompanyKey(company) ? 'company' : 'link');
  const max = own ? (store.data?.maxDays ?? 7) : 30;
  const end = day(new Date(now + days * 86_400_000).toISOString());
  const failed = refused ?? error;
  const tooBig = !counting && reasonOf(failed) === 'too_large' ? failed : undefined;
  const noStore = reasonOf(failed) === 'no_own_store';
  const unknown = counting ? 'Checking...' : 'Not counted';
  const share = async () => {
    setSharing(true);
    setRefused(undefined);
    const made = await call('share.create', choice);
    if (made.ok) await props.onShared();
    else setRefused(made.error);
    setSharing(false);
  };
  const show = (page: 'sharing' | 'organization') => {
    props.onClose();
    openSettings?.(page);
  };
  /** Another choice: what refused the last one no longer stands. */
  const choose = (change: () => void) => {
    setRefused(undefined);
    change();
  };
  return (
    <ActionDialog
      testId="share-dialog"
      title="Share session"
      description={
        preview
          ? `A read-only copy of "${preview.title}". ${readers(audience, company)} can read it until ${end}.`
          : `A read-only copy of "${sessionTitle(row)}". Nothing is shared yet.`
      }
      size="wide"
      note={
        counting ? (
          <span role="status">Checking what will be shared...</span>
        ) : (
          preview && (
            <>
              <LockKeyhole aria-hidden className="size-3.5" />
              <PlaceText>{formatBytes(preview.bytes)}, encrypted on this Mac</PlaceText>
            </>
          )
        )
      }
      submit={{
        label: sharing ? 'Sharing...' : 'Share',
        testId: 'share-submit',
        disabled: sharing || counting || !preview,
      }}
      onSubmit={() => void share()}
      onCancel={() => !sharing && props.onClose()}
    >
      {tooBig && (
        <ShareTooBig
          error={tooBig}
          turns={last ?? turns}
          diff={diff}
          onLast={(n) => choose(() => setLast(n))}
          onNoDiff={() => choose(() => setDiff(false))}
        />
      )}
      <ul className="divide-y rounded-lg border" data-testid="share-leaves">
        {company && hasCompanyKey(company) && (
          <AudienceFact
            company={company}
            audience={audience}
            ownServer={preview?.ownServer ?? false}
            disabled={sharing}
            onPick={(who) => choose(() => setAsked(who))}
            onShow={() => show('organization')}
          />
        )}
        <ShareFact
          icon={MessageSquare}
          title="Conversation"
          detail={last ? 'The newest prompts and replies' : 'Every prompt and reply'}
          control={
            <NativeSelect
              aria-label="Turns to share"
              size="sm"
              value={String(last ?? '')}
              disabled={sharing || !turns}
              onChange={(event) => {
                const value = Number(event.target.value) || undefined;
                choose(() => setLast(value));
              }}
            >
              <NativeSelectOption value="">
                {turns ? `All ${counted(turns, 'turn')}` : 'All turns'}
              </NativeSelectOption>
              {LAST_TURNS.filter((n) => n < (turns ?? 0)).map((n) => (
                <NativeSelectOption key={n} value={String(n)}>
                  {n === 1 ? 'Last turn' : `Last ${n} turns`}
                </NativeSelectOption>
              ))}
            </NativeSelect>
          }
        />
        <ShareFact
          icon={ListTree}
          title="Steps"
          detail={
            known
              ? known.steps === 1
                ? '1 command, read or edit, without its output'
                : `${known.steps} commands, reads and edits, without their output`
              : unknown
          }
        />
        <ShareFact
          icon={FileDiff}
          title="Diff"
          detail={
            withDiff?.withoutDiff ? (
              'This session has no diff to read'
            ) : withDiff ? (
              <>
                {counted(withDiff.files, 'file')} <Stat {...withDiff} />
              </>
            ) : (
              unknown
            )
          }
          control={
            <Switch
              aria-label="Share the diff"
              data-testid="share-diff"
              checked={diff}
              disabled={sharing}
              onCheckedChange={(on) => choose(() => setDiff(on))}
            />
          }
        />
        {known?.repository && (
          <ShareFact
            icon={FolderGit2}
            title="Repository"
            detail={
              <>
                <span className="break-all font-mono">{known.repository}</span>, its address alone,
                so the reader's Mesa finds the project
              </>
            }
          />
        )}
        <ShareFact
          icon={ShieldCheck}
          tone="good"
          title="Left out"
          detail={`${
            known?.replaced ? `${counted(known.replaced, 'secret')} found, your` : 'Your'
          } vault notes and your home folder name`}
        />
      </ul>
      <div className="grid grid-cols-2 gap-4">
        <div className="grid gap-2">
          <Label htmlFor="share-store">Store</Label>
          <NativeSelect
            id="share-store"
            data-testid="share-store"
            value={own ? 'own' : 'mesa'}
            disabled={sharing || !store.data}
            onChange={(event) => {
              const next = event.target.value as 'mesa' | 'own';
              choose(() => {
                setPicked(next);
                if (next === 'own') setDays((now) => Math.min(now, store.data?.maxDays ?? 7));
              });
            }}
          >
            <NativeSelectOption value="mesa">
              {company?.value('broker.url') ? `${company.title}'s server` : "Mesa's store"}
            </NativeSelectOption>
            <NativeSelectOption value="own" disabled={!hasOwn}>
              {hasOwn ? 'Your own bucket' : 'Your own bucket (not set up)'}
            </NativeSelectOption>
          </NativeSelect>
        </div>
        <div className="grid gap-2">
          <Label htmlFor="share-days">Expires</Label>
          <NativeSelect
            id="share-days"
            data-testid="share-days"
            value={String(days)}
            disabled={sharing}
            onChange={(event) => {
              const next = Number(event.target.value);
              choose(() => setDays(next));
            }}
          >
            {DAYS.filter((n) => n <= max).map((n) => (
              <NativeSelectOption key={n} value={String(n)}>
                In {counted(n, 'day')}
              </NativeSelectOption>
            ))}
          </NativeSelect>
        </div>
      </div>
      {own && (
        <p className="text-xs text-muted-foreground">
          You pay your provider for each download. The file stays in your bucket until you stop
          sharing.
        </p>
      )}
      {failed && !tooBig && !(counting && !refused) && (
        <div role="alert" data-testid="share-error" className="grid justify-items-start gap-2">
          <p className="text-sm text-destructive">{shareError(failed)}</p>
          {noStore && openSettings && (
            <Button type="button" size="sm" variant="outline" onClick={() => show('sharing')}>
              Open Settings &gt; Sharing
            </Button>
          )}
        </div>
      )}
    </ActionDialog>
  );
}
