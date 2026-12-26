import type { Result } from '@mesa/core';
import { type ReactNode, useState } from 'react';
import { ExternalLink } from '@/components/controls/ExternalLink';
import { ActionDialog } from '@/components/layout/ActionDialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useAct } from '@/lib/calls/useAct';
import type { SentProposal } from '@/lib/client/company/library';

/**
 * A change on its way to the company's library: what leaves this Mac (`children`), what it changes and
 * why, and then the pull request it is.
 */
export function ProposalDialog(props: {
  /** `fields` starts the ids of its fields. */
  ids: { dialog: string; send: string; sent: string; fields: string };
  title: string;
  description: string;
  /** What follows once it is merged. */
  after: string;
  /** The question that asks for the reason. */
  why: string;
  /** Its title when none is typed. */
  placeholder: string;
  look: { setError: (error: undefined | string) => void; again: () => Promise<void> | void };
  blocked: boolean;
  /** Sends what was read, or nothing while nothing was. */
  send: (words: { title: string; why: string }) => Promise<Result<SentProposal>> | undefined;
  onSent?: () => void;
  onClose: () => void;
  children: ReactNode;
}) {
  const { ids, look, onClose } = props;
  const { acting, act } = useAct();
  const [title, setTitle] = useState('');
  const [why, setWhy] = useState('');
  const [sent, setSent] = useState<SentProposal>();
  if (sent)
    return (
      // A dialog of its own, so it takes the focus and is read out.
      <ActionDialog
        key="sent"
        testId={ids.sent}
        title={`Pull request ${sent.number} is open`}
        description={props.after}
        finished
        submit={{ label: 'Done', testId: `${ids.sent}-done`, disabled: false }}
        onSubmit={onClose}
        onCancel={onClose}
      >
        <ExternalLink href={sent.url}>{sent.url}</ExternalLink>
      </ActionDialog>
    );
  const send = () =>
    act(async () => {
      const sending = props.send({ title, why });
      if (!sending) return undefined;
      look.setError(undefined);
      const reply = await sending;
      if (reply.ok) {
        setSent(reply.data);
        props.onSent?.();
      } else {
        look.setError(reply.error.message);
        // What was read may have changed since: it is shown again before it can be sent.
        await look.again();
      }
      return undefined;
    });
  return (
    <ActionDialog
      testId={ids.dialog}
      title={props.title}
      description={props.description}
      size="medium"
      note="Whoever can open the library can read it, for good."
      submit={{
        label: acting ? 'Sending...' : 'Open the pull request',
        testId: ids.send,
        disabled: acting || !why.trim() || props.blocked,
      }}
      onSubmit={() => void send()}
      onCancel={onClose}
    >
      {props.children}
      <div className="grid gap-1.5">
        <Label htmlFor={`${ids.fields}-title`}>What it changes, in one line</Label>
        <Input
          id={`${ids.fields}-title`}
          maxLength={100}
          placeholder={props.placeholder}
          value={title}
          onChange={({ target }) => setTitle(target.value)}
        />
      </div>
      <div className="grid gap-1.5">
        <Label htmlFor={`${ids.fields}-why`}>{props.why}</Label>
        <Textarea
          id={`${ids.fields}-why`}
          rows={3}
          value={why}
          onChange={({ target }) => setWhy(target.value)}
        />
      </div>
    </ActionDialog>
  );
}
