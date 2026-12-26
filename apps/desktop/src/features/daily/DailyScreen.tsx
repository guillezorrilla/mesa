import { localDay, validLocalDay } from '@mesa/core/browser';
import { CalendarDays, CalendarX, RefreshCw } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { PageHeader } from '@/components/layout/PageHeader';
import { CenteredState } from '@/components/status/CenteredState';
import { useToast } from '@/components/status/Toast';
import { WorkingState } from '@/components/status/WorkingState';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { VaultReader } from '@/features/vault/browse/VaultReader';
import { useVaultLook, type VaultLook } from '@/features/vault/useVaultLook';
import { VaultUnlisted } from '@/features/vault/VaultState';
import { useCall } from '@/lib/calls/useCommand';

function DailyControls(props: {
  date: string;
  onDate: (date: string) => void;
  busy?: boolean;
  rebuild?: () => Promise<void>;
}) {
  return (
    <div className="flex shrink-0 items-center gap-2 border-b px-3 py-2">
      <Input
        id="daily-date"
        type="date"
        aria-label="Date"
        className="h-8 w-40 bg-background dark:bg-background"
        value={props.date}
        onInput={(event) => props.onDate(event.currentTarget.value)}
      />
      <Button
        data-testid="daily-rebuild"
        variant="outline"
        size="sm"
        className="ml-auto"
        disabled={props.busy || !props.rebuild}
        onClick={() => void props.rebuild?.()}
      >
        <RefreshCw aria-hidden /> Rebuild
      </Button>
    </div>
  );
}

/** The reader and rebuild replies belong to this listed vault and selected date. */
function DailyContent(props: {
  date: string;
  onDate: (date: string) => void;
  look: VaultLook;
  onVaultItem: (path: string) => void;
}) {
  const [builds, setBuilds] = useState(0);
  const [busy, setBusy] = useState(false);
  const call = useCall();
  const toast = useToast();
  const active = useRef(true);
  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
    };
  }, []);
  const rebuild = async () => {
    setBusy(true);
    const result = await call('daily.build', { date: props.date });
    if (!active.current) return;
    setBusy(false);
    if (result.ok) setBuilds((n) => n + 1);
    else toast(result.error.message);
  };
  return (
    <>
      <DailyControls date={props.date} onDate={props.onDate} busy={busy} rebuild={rebuild} />
      <div className="grid min-h-0 flex-1 overflow-y-auto p-5">
        <VaultReader
          path={`daily/${props.date}.md`}
          looks={props.look.count + builds}
          onSelect={props.onVaultItem}
          missing={
            <CenteredState
              icon={CalendarDays}
              title="No note for this day yet"
              message="Mesa writes it from the day's sessions and decisions."
              action={
                <Button size="sm" disabled={busy} onClick={() => void rebuild()}>
                  Write the note
                </Button>
              }
            />
          }
        />
      </div>
    </>
  );
}

/** Daily is a reader until the person explicitly rebuilds the selected local calendar day. */
export function DailyScreen({ onVaultItem }: { onVaultItem: (path: string) => void }) {
  const [date, setDate] = useState(() => localDay(new Date()));
  const look = useVaultLook();
  const valid = validLocalDay(date);
  return (
    <section className="min-w-0" aria-label="Daily">
      <PageHeader
        title="Daily"
        description="One note per day from the vault: sessions, decisions, next steps."
      />
      <div className="flex h-[calc(100vh-10rem)] min-h-[30rem] flex-col overflow-hidden rounded-lg border bg-card/40">
        {valid && look?.list.ok ? (
          <DailyContent
            key={JSON.stringify([look.list.data.vault, date])}
            date={date}
            onDate={setDate}
            look={look}
            onVaultItem={onVaultItem}
          />
        ) : (
          <>
            <DailyControls date={date} onDate={setDate} />
            <div className="grid min-h-0 flex-1 overflow-y-auto">
              {!valid ? (
                <CenteredState
                  icon={CalendarX}
                  title="No such day"
                  message="Choose a real local calendar date."
                />
              ) : !look ? (
                <WorkingState>Reading the vault</WorkingState>
              ) : !look.list.ok ? (
                <VaultUnlisted
                  error={look.list.error}
                  status={look.status}
                  onRetry={look.refresh}
                />
              ) : null}
            </div>
          </>
        )}
      </div>
    </section>
  );
}
