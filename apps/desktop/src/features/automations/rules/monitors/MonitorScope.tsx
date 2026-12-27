import { Muted } from '@/components/text/Muted';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { type Monitor, sources } from './sources';

export function MonitorScope(props: {
  source: Monitor['source'];
  watch: string;
  onWatch: (text: string) => void;
  channel: string;
  onChannel: (channel: string) => void;
  optional?: boolean;
}) {
  const { source, watch, channel } = props;
  return (
    <div className="grid gap-3">
      <div className="space-y-1">
        <Label htmlFor="monitor-watch">What to watch{props.optional && ' (optional)'}</Label>
        <Textarea
          id="monitor-watch"
          maxLength={props.optional ? 500 : 20000}
          value={watch}
          placeholder={sources[source].example}
          onChange={(e) => props.onWatch(e.target.value)}
        />
        <Muted size="xs">{sources[source].hint}</Muted>
      </div>
      <div className="space-y-1">
        <Label htmlFor="monitor-channel">
          {source === 'Slack' ? 'Channel' : 'Read alerts through Slack'} (optional)
        </Label>
        <Input
          id="monitor-channel"
          placeholder="#alerts"
          value={channel}
          onChange={(e) => props.onChannel(e.target.value.trim())}
          pattern="#?[a-zA-Z0-9_.\-]{1,100}"
          title="A channel name or ID, for example #alerts"
        />
        {(source === 'GCP' || channel) && (
          <Muted size="xs">
            {source === 'GCP' &&
              'To avoid daily Google sign-in, send Cloud Monitoring notifications to a Slack channel and enter it here. '}
            The agent needs Slack search access. Direct source details may be unavailable.
          </Muted>
        )}
      </div>
    </div>
  );
}
