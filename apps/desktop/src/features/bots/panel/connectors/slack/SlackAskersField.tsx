import { Muted } from '@/components/text/Muted';
import type { useChange } from '@/lib/calls/useChange';
import { useCommand } from '@/lib/calls/useCommand';
import { PeopleField } from '../PeopleField';
import type { ConnectedSlack } from './slackWords';

/** Who can ask in Slack, every bot alike. */
export function SlackAskersField(props: {
  slack: ConnectedSlack;
  change: ReturnType<typeof useChange>['change'];
  acting: boolean;
}) {
  const { slack, change, acting } = props;
  const askers = useCommand('slack.askers');
  const people =
    askers.data?.askers ?? slack.askers.map((id): { id: string; name?: string } => ({ id }));
  const set = async (member: string, add: boolean) => {
    const done = await change(add ? 'slack.askers.add' : 'slack.askers.remove', { member });
    await askers.refresh();
    return !!done;
  };
  return (
    <PeopleField
      label="Who can ask in Slack"
      people={people.map(({ id, name }) => ({ key: id, name: name ?? id, id: name && id }))}
      disabled={acting}
      add="Add a member id"
      field={{ label: 'Their Slack member id', placeholder: 'U...' }}
      onAdd={(typed) => set(typed.trim(), true)}
      onRemove={(member) => set(member, false)}
    >
      {!slack.asks && <Muted size="xs">Asks are off: only you can ask.</Muted>}
    </PeopleField>
  );
}
