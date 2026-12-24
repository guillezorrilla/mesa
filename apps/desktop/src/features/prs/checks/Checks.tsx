import type { PrChecks } from '@mesa/core';
import { GuardrailDialog } from '@/features/sessions/dialogs/GuardrailDialog';
import { CheckList } from './CheckList';
import { ChecksHead } from './ChecksHead';
import { CommentList } from './CommentList';
import { useSendToAgent } from './useSendToAgent';

/** A session's pull request: where it stands, its checks with their logs, and its comments. */
export function Checks(props: {
  session: string;
  read: PrChecks;
  pr: NonNullable<PrChecks['pr']>;
  busy: boolean;
  onRefresh: () => void;
  onOpenFile: (path: string, line?: number) => void;
}) {
  const { read, pr } = props;
  const agent = useSendToAgent(props.session, pr.number);
  const { ask } = agent;
  return (
    <div className="min-h-0 flex-1 overflow-y-auto">
      <ChecksHead pr={pr} provider={read.provider} busy={props.busy} onRefresh={props.onRefresh} />
      <CheckList read={read} agent={agent} />
      <CommentList comments={read.comments} agent={agent} onOpenFile={props.onOpenFile} />
      {ask && (
        <GuardrailDialog
          action="send"
          about={`this goes to ${props.session}`}
          check={ask.check}
          disabled={agent.acting}
          onConfirm={() => void agent.send(ask.what, true)}
          onCancel={agent.cancelAsk}
        />
      )}
    </div>
  );
}
