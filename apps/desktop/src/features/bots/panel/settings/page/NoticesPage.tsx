import type { BotNotice } from '@mesa/core';
import { Muted } from '@/components/text/Muted';
import { Switch } from '@/components/ui/switch';
import { SettingLine } from '../../../edit/SettingLine';
import type { PageProps } from '../settingsWork';
import { NOTICES } from './noticeKinds';

/** Whether the bot makes banners, sounds and phone pushes, and for what. */
export function NoticesPage({ draft }: PageProps) {
  const { words, edit } = draft;
  const on = words.muted !== 'true';
  const sent = words.notices.split(',');
  const change = (kind: BotNotice, send: boolean) => {
    const next = NOTICES.flatMap(([each]) =>
      (each === kind ? send : sent.includes(each)) ? [each] : [],
    );
    edit({ notices: next.join(',') || 'none' });
  };
  return (
    <>
      <SettingLine
        label="Send notifications"
        htmlFor="bot-notifications"
        hint="Banners, sounds and phone pushes. With them off, what is new still shows as unread."
        control={
          <Switch
            id="bot-notifications"
            checked={on}
            onCheckedChange={(next) => edit({ muted: String(!next) })}
          />
        }
      />
      {NOTICES.map(([kind, label, hint]) => (
        <SettingLine
          key={kind}
          label={label}
          htmlFor={`bot-notices-${kind}`}
          hint={hint}
          control={
            <Switch
              id={`bot-notices-${kind}`}
              checked={on && sent.includes(kind)}
              disabled={!on}
              onCheckedChange={(send) => change(kind, send)}
            />
          }
        />
      ))}
      {!(on && sent.includes('needs-you')) && (
        <p role="status" className="text-pretty text-state-waiting text-xs">
          You will not hear when it asks you something. Its questions wait in Needs you until you
          look.
        </p>
      )}
      <Muted size="xs">
        A kind that is off for the whole app, in Mesa's own notification settings, stays off here.
      </Muted>
    </>
  );
}
