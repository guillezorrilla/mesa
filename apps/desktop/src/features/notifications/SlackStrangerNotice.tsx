import { ExternalLink } from '@/components/controls/ExternalLink';
import { NoticeButton } from './NoticeButton';

/** Someone who asked from Slack and may not: their channel, and Allow. */
export function SlackStrangerNotice(props: {
  channel: string;
  allow?: string;
  busy: boolean;
  onAllow: (member: string) => void;
}) {
  const { allow } = props;
  return (
    <div className="flex flex-wrap items-center gap-2 pt-1">
      {allow && (
        <NoticeButton disabled={props.busy} onClick={() => props.onAllow(allow)}>
          Allow
        </NoticeButton>
      )}
      <ExternalLink href={props.channel} className="text-xs hover:underline">
        Open channel
      </ExternalLink>
    </div>
  );
}
