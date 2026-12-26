import type { SourceRow } from '@mesa/core';
import { describeSource } from '@mesa/core/browser';
import { useState } from 'react';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { warningOf } from '@/components/status/Toast';
import { Button } from '@/components/ui/button';
import { ConnectButton } from '@/features/sources/ConnectButton';
import { SOURCE_MARKS } from '@/features/sources/sourceMarks';
import { useAct } from '@/lib/calls/useAct';
import { useCommand, useRun } from '@/lib/calls/useCommand';
import { SetBy } from '../SetBy';
import { SettingRow } from '../SettingRow';
import { SettingSection } from '../SettingSection';
import { useCompany } from '../useSettings';

/** The profile's Connections: one row per source, to connect, reconnect, or disconnect it. */
export function ConnectionSettingsPanel() {
  const [leaving, setLeaving] = useState<SourceRow>();
  const list = useCommand('sources.list');
  const run = useRun();
  const { acting, act } = useAct();
  const allowed = useCompany()?.value('sources.allowed');
  const refused = (id: string) => Array.isArray(allowed) && !allowed.includes(id);
  const disconnect = (source: SourceRow) =>
    void act(async () => {
      const result = await run('sources.disconnect', { source: source.id });
      await list.refresh();
      return result && warningOf(result);
    });
  return (
    <SettingSection
      id="sources"
      title="Sources"
      description="Sign in to the tools whose pages and issues Mesa imports into a project's vault"
    >
      {(list.data?.sources ?? []).map((source) => (
        <SettingRow
          key={source.id}
          icon={SOURCE_MARKS[source.id].icon}
          title={source.label}
          description={describeSource(source)}
          keywords="connect sign in oauth jira confluence notion clickup linear github"
          control={
            <span className="flex gap-2">
              {refused(source.id) && <SetBy value="Not allowed" />}
              {source.status !== 'connected' && !refused(source.id) && (
                <ConnectButton
                  source={source}
                  variant="secondary"
                  disabled={acting}
                  onDone={list.refresh}
                />
              )}
              {source.connected && (
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={acting}
                  onClick={() => setLeaving(source)}
                >
                  Disconnect
                </Button>
              )}
            </span>
          }
        />
      ))}
      {leaving && (
        <ActionDialog
          testId="disconnect-source"
          title={`Disconnect ${leaving.label}?`}
          description="Mesa forgets the sign-in and can no longer read its pages and issues. What you imported stays."
          submit={{
            label: 'Disconnect',
            testId: 'disconnect-source-sure',
            disabled: acting,
            variant: 'destructive',
          }}
          onSubmit={() => {
            setLeaving(undefined);
            disconnect(leaving);
          }}
          onCancel={() => setLeaving(undefined)}
        />
      )}
    </SettingSection>
  );
}
